//! `LanguageParser` implementation for JavaScript and TypeScript, via
//! `tree-sitter-javascript` and `tree-sitter-typescript`.
//!
//! One crate, three grammars selected per file extension: `tree-sitter-javascript`
//! for `.js`/`.jsx`/`.mjs`/`.cjs` (its grammar already understands JSX — no
//! separate JS-JSX variant exists), `tree-sitter-typescript`'s
//! `LANGUAGE_TYPESCRIPT` for `.ts`/`.mts`/`.cts`, and its `LANGUAGE_TSX` for
//! `.tsx` (a plain `.ts` parser can't disambiguate `<T>` type-assertion
//! syntax from JSX, hence the separate grammar). All three share the same
//! node-kind vocabulary for plain JS/TS constructs (`function_declaration`,
//! `call_expression`, `class_declaration`, ...), which is what lets a single
//! `walker::Walker` handle all three without per-grammar branching — only
//! TS-only node kinds (`interface_declaration`, `type_alias_declaration`,
//! `implements_clause`, ...) are extra arms that simply never fire on plain
//! JS input.
//!
//! Reported as one combined `language_id` ("javascript_typescript") rather
//! than two separate parsers: real projects freely mix `.js` and `.ts` files
//! in one module graph, and splitting coverage reporting by grammar would
//! suggest a distinction the rest of the index (symbol/relation lookup by
//! name, language-agnostic) doesn't actually make.
//!
//! JSX/TSX component opening/self-closing tags produce `Renders` relations
//! from their enclosing function/method/module. Intrinsic DOM tags are
//! excluded; member names retain qualification (`UI.Button`). Embedded
//! hook/event-handler calls remain `Calls`. There is no JSX element or
//! attribute symbol.
//!
//! An Astro component (`.astro`, see [`astro`]) is its frontmatter, parsed
//! as TypeScript at its own lines, plus `Renders` relations from the file's
//! module symbol for each component tag in its template. A Vue component
//! (`.vue`, see [`libraries::vue`]) is its `<script>` blocks, parsed the same
//! way, plus its template's component tags and the script names its
//! template expressions read.
//!
//! Other known limits: a TS `namespace` is a `Module` symbol whose
//! functions stay top-level (no parent), while its variables are its fields. An object literal is not a type, so its methods are `Function`s.
//!
//! CommonJS (`require`/`module.exports`) and ES modules (`import`/`export`)
//! are handled by two independent sets of match arms on the node kind found —
//! both can appear in the same file (a common real-world interop pattern),
//! and neither requires knowing up front which module system a file uses.

use mct_core::{LanguageParser, ParseError, ParsedFile, SourceFile, SymbolKind};
use mct_tree_sitter::{first_error, module_location};
use tree_sitter::Parser;

mod astro;
mod convention_exports;
mod libraries;
mod literals;
mod locals;
mod nextjs;
mod repair;
mod template;
mod tokens;
mod walker;

use walker::Walker;

pub use tokens::JsTsTokenSource;

/// The grammar for a file, by extension: TypeScript for `.ts`/`.mts`/`.cts`,
/// TSX for `.tsx`, JavaScript (with JSX) otherwise.
pub(crate) fn grammar_for(relative_path: &str) -> tree_sitter::Language {
    match relative_path.rsplit('.').next().unwrap_or_default() {
        "ts" | "mts" | "cts" | "astro" | "vue" => {
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
        }
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        _ => tree_sitter_javascript::LANGUAGE.into(),
    }
}

pub struct JsTsParser;

impl LanguageParser for JsTsParser {
    fn language_id(&self) -> &'static str {
        "javascript_typescript"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &[
            "js", "jsx", "mjs", "cjs", "ts", "mts", "cts", "tsx", "astro", "vue",
        ]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        // An Astro file's frontmatter and a Vue file's scripts are the
        // code; everything else is blanked so lines and columns stay the
        // file's own.
        let astro = file.relative_path.ends_with(".astro");
        let vue = file.relative_path.ends_with(".vue");
        let scripts = if vue {
            libraries::vue::scripts(&file.contents)
        } else {
            Vec::new()
        };
        let language = if vue {
            libraries::vue::grammar(&scripts)
        } else {
            grammar_for(&file.relative_path)
        };
        let masked;
        let contents = if astro {
            masked = astro::code_only(&file.contents);
            masked.as_str()
        } else if vue {
            masked = libraries::vue::scripts_only(&file.contents, &scripts);
            masked.as_str()
        } else {
            file.contents.as_str()
        };

        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `language` is chosen above among statically linked
        // JS/TS/TSX grammars compiled into this binary; `set_language` only
        // fails on an ABI mismatch between a grammar and this `tree-sitter`
        // version, which Cargo.lock pins at build time — it never depends on
        // the content of an indexed repo.
        parser
            .set_language(&language)
            .expect("tree-sitter-javascript/typescript grammars are statically valid");

        let mut tree = parser
            .parse(contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

        // The mask only shapes the tree: every text below is the source's.
        if tree.root_node().has_error() {
            if let Some((_, repaired)) = repair::repaired(&language, contents, &tree) {
                tree = repaired;
            }
        }
        let root = tree.root_node();
        if root.has_error() {
            let error_node = first_error(root).unwrap_or(root);
            return Err(ParseError::Syntax {
                path: file.relative_path.clone(),
                line: error_node.start_position().row as u32 + 1,
                message: "syntax error".to_string(),
            });
        }

        let module_name = module_name_for(&file.relative_path);
        let mut walker = Walker::new(contents, &file.relative_path);
        walker.scan_globals(root);
        if vue {
            walker.declare_globals(libraries::vue::COMPILER_MACROS);
        }
        let module_location = if astro || vue {
            template::file_location(&file.contents)
        } else {
            module_location(root)
        };
        let module_id = walker.push_symbol(module_name, SymbolKind::Module, module_location, None);
        walker.visit_children(root, module_id, None, 0);
        if astro {
            for (component, loc) in astro::template_components(&file.contents) {
                walker.push_render(module_id, component, loc);
            }
        }
        if vue {
            for (component, loc) in libraries::vue::template_components(&file.contents) {
                walker.push_render(module_id, component, loc);
            }
            for (name, loc) in libraries::vue::template_names(&file.contents) {
                walker.push_template_use(module_id, name, loc);
            }
        }
        let mut parsed = walker.finish();
        let nextjs = nextjs::hints(&file.relative_path, root, &file.contents, &parsed.symbols);
        parsed.entry_points.extend(nextjs);
        let astro = astro::hints(&file.relative_path, root, &file.contents, &parsed.symbols);
        parsed.entry_points.extend(astro);
        parsed.literals = literals::collect(root, contents);
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    let file_name = relative_path.rsplit('/').next().unwrap_or(relative_path);
    for ext in [
        ".tsx", ".mts", ".cts", ".ts", ".jsx", ".mjs", ".cjs", ".js", ".astro", ".vue",
    ] {
        if let Some(stripped) = file_name.strip_suffix(ext) {
            return stripped.to_string();
        }
    }
    file_name.to_string()
}
