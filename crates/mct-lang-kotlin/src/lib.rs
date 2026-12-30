//! `LanguageParser` implementation for Kotlin, via `tree-sitter-kotlin-ng`.
//!
//! Node kinds below were confirmed against the real compiled grammar (a
//! throwaway `to_sexp`/full-child dump, same method documented in
//! `checklist.md` for PHP/Bash/PowerShell), not assumed from grammar docs.
//! `class_declaration` covers both `class` and `interface` — the grammar
//! distinguishes them only by an anonymous `interface` token, never a named
//! field, so `is_interface` below checks the raw child list. `object`
//! declarations get their own `object_declaration` node; this parser reuses
//! `SymbolKind::Class` for them (Kotlin's singleton class), the same kind of
//! documented reuse as PHP's `SymbolKind::Trait`. None of
//! `call_expression`/`navigation_expression`/`property_declaration`/
//! `class_parameter`'s children are field-tagged in this grammar, so they're
//! read positionally/by-kind rather than via `child_by_field_name`.
//!
//! Known limits: operator calls (`a + b`) are no `Calls` relation; inside a function body nothing is a member, so the
//! functions of a local class or an `object : T { … }` expression are
//! top-level `Function`s.

use std::borrow::Cow;

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{find_child, first_error, location, Supertype};
use tree_sitter::{InputEdit, Node, ParseOptions, ParseState, Parser, Point, Tree};

/// Parse work budget, in tree-sitter progress-callback calls (one per 100
/// parser operations): this floor plus one call per this many input bytes.
const MIN_PARSE_PROGRESS_CHECKS: usize = 1_000;
const BYTES_PER_PARSE_PROGRESS_CHECK: usize = 4;

pub struct KotlinParser;

/// Parses `source` under a work budget proportional to its length, reusing
/// `old` (already edited to match `source`) when given; `None` when the
/// budget runs out.
fn parse_within_budget(parser: &mut Parser, source: &[u8], old: Option<&Tree>) -> Option<Tree> {
    let budget = MIN_PARSE_PROGRESS_CHECKS + source.len() / BYTES_PER_PARSE_PROGRESS_CHECK;
    let mut checks = 0usize;
    let mut over_budget = |_: &ParseState| {
        checks += 1;
        checks > budget
    };
    parser.parse_with_options(
        &mut |offset, _| source.get(offset..).unwrap_or_default(),
        old,
        Some(ParseOptions::new().progress_callback(&mut over_budget)),
    )
}

/// Most reparses [`reparse_with_terminated_lines`] makes. Error recovery can
/// drop the rest of the file after a missing terminator, so each pass only
/// sees the `}` tokens up to the next one; a file of many one-line bodies
/// needs a pass for each that recovery swallows.
const MAX_TERMINATOR_PASSES: usize = 16;

/// A clean tree for `source` read with each one-line body terminated (see
/// [`terminate_closing_lines`]), or `None` when none is clean. Each pass
/// keeps the earlier `;` and adds those the new tree's `}` tokens call for,
/// and stops when it adds none. The text the tree was read from comes with it.
fn reparse_with_terminated_lines(
    parser: &mut Parser,
    tree: &Tree,
    source: &[u8],
) -> Option<(Tree, Vec<u8>)> {
    let mut current = tree.clone();
    let mut patched = source.to_vec();
    for _ in 0..MAX_TERMINATOR_PASSES {
        let edits = terminate_closing_lines(current.root_node(), &mut patched);
        if edits.is_empty() {
            return None;
        }
        for edit in &edits {
            current.edit(edit);
        }
        current = parse_within_budget(parser, &patched, Some(&current))?;
        if !current.root_node().has_error() {
            return Some((current, patched));
        }
    }
    None
}

/// A clean tree for a `source` the grammar rejects, with the text it was read
/// from: one-line bodies terminated, or the syntax of [`compat`] rewritten,
/// or both. Neither moves a byte.
fn reparse_rejected(
    parser: &mut Parser,
    tree: &Tree,
    source: &str,
    delegates: &mut Vec<Delegate>,
) -> Option<(Tree, Vec<u8>)> {
    let delegated = reparse_delegated_bodies(parser, tree, source.as_bytes(), delegates);
    if delegated.is_some() {
        return delegated;
    }
    reparse_with_terminated_lines(parser, tree, source.as_bytes()).or_else(|| {
        let patched = compat::readable(source)?.into_bytes();
        let tree = parse_within_budget(parser, &patched, None)?;
        if tree.root_node().has_error() {
            return reparse_with_terminated_lines(parser, &tree, &patched);
        }
        Some((tree, patched))
    })
}

/// Most reparses [`reparse_delegated_bodies`] makes: one per level of nested
/// delegating classes, as each pass uncovers the bodies inside the last.
const MAX_DELEGATION_PASSES: usize = 8;

/// A delegate expression [`reparse_delegated_bodies`] blanked: the call it
/// was misread as, whose trailing lambda is the class body.
struct Delegate {
    /// Where its `delegation_specifier` starts, in both trees.
    specifier: usize,
    call: std::ops::Range<usize>,
    /// The tree the call is in.
    tree: Tree,
}

impl Delegate {
    /// The call, whose `annotated_lambda` child is the class body.
    fn call(&self) -> Option<Node<'_>> {
        self.tree
            .root_node()
            .descendant_for_byte_range(self.call.start, self.call.end)
            .filter(|node| node.kind() == "call_expression")
    }
}

/// Where each word `by` of `source` starts, in comments and strings too.
fn by_words(source: &[u8]) -> Vec<usize> {
    let in_name = |byte: Option<&u8>| {
        byte.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || !b.is_ascii())
    };
    source
        .windows(2)
        .enumerate()
        .filter(|(_, word)| word == b"by")
        .map(|(at, _)| at)
        .filter(|&at| {
            let before = at.checked_sub(1).and_then(|i| source.get(i));
            !in_name(before) && !in_name(source.get(at + 2))
        })
        .collect()
}

/// A reparse of `source` in which each class body misread as a lambda is a
/// body: the grammar reads `class A(s: S) : Row by s { … }` as a call of `s`
/// with a trailing lambda, which loses every member. The `by s` before it is
/// blanked, and kept in `delegates` for the walker to read. `None` when
/// nothing is misread or the reparse is not clean.
fn reparse_delegated_bodies(
    parser: &mut Parser,
    tree: &Tree,
    source: &[u8],
    delegates: &mut Vec<Delegate>,
) -> Option<(Tree, Vec<u8>)> {
    let words = by_words(source);
    if words.is_empty() {
        return None;
    }
    let mut blanked = Vec::new();
    let mut patched = source.to_vec();
    let mut clean = None;
    let mut current = tree.clone();
    for _ in 0..MAX_DELEGATION_PASSES {
        let mut found = false;
        let mut cursor = current.walk();
        let mut descend = true;
        let mut words = words.iter().peekable();
        loop {
            let node = cursor.node();
            // Only a node around a `by` can hold a delegation.
            while descend && words.next_if(|at| **at < node.start_byte()).is_some() {}
            descend = descend && words.peek().is_some_and(|at| **at < node.end_byte());
            if descend && node.kind() == "explicit_delegation" {
                if let Some((range, call)) = misread_body_delegate(node) {
                    found = true;
                    blanked.push(Delegate {
                        specifier: node.start_byte(),
                        call,
                        tree: current.clone(),
                    });
                    for byte in patched.get_mut(range).into_iter().flatten() {
                        if !matches!(byte, b'\n' | b'\r') {
                            *byte = b' ';
                        }
                    }
                }
            }
            if descend && cursor.goto_first_child() {
                continue;
            }
            if cursor.goto_next_sibling() {
                descend = true;
                continue;
            }
            if !cursor.goto_parent() {
                break;
            }
            descend = false;
        }
        drop(cursor);
        if !found {
            break;
        }
        current = parse_within_budget(parser, &patched, None)?;
        if current.root_node().has_error() {
            let (tree, text) = reparse_with_terminated_lines(parser, &current, &patched)?;
            (current, patched) = (tree, text);
        }
        clean = Some(current.clone());
    }
    let clean = clean?;
    delegates.append(&mut blanked);
    Some((clean, patched))
}

/// The bytes of `by s ` in an `explicit_delegation` whose expression ends
/// with a lambda, when the class has no other body, and those of the call.
fn misread_body_delegate(
    delegation: Node,
) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let by = find_child(delegation, "by")?;
    let call = find_child(delegation, "call_expression")?;
    let lambda = find_child(call, "annotated_lambda")?;
    let specifiers = delegation.parent()?.parent()?;
    let has_body = specifiers
        .parent()
        .is_some_and(|class| find_child(class, "class_body").is_some());
    let is_last = specifiers.kind() != "delegation_specifiers"
        || specifiers.end_byte() == delegation.end_byte();
    (is_last && !has_body).then(|| (by.start_byte()..lambda.start_byte(), call.byte_range()))
}

/// Soft modifiers the pinned grammar reads as an identifier after a
/// file-level annotation: `@X annotation class D` becomes the annotated
/// infix call `annotation class D`, and `@X enum class E { A }` the call
/// `enum class E` with a trailing lambda. Neither is an error.
const MISREAD_SOFT_MODIFIERS: [&str; 2] = ["annotation", "enum"];

/// A reparse of `source` in which the annotations before each misread
/// declaration are blanked, so `annotation class D` parses as the class
/// it is. Blanks keep every byte offset and line break; the walker reads
/// names from the original source, and the declaration starts at its
/// modifier. `None` when nothing is misread or the reparse is not clean.
fn reparse_annotated_soft_modifiers(
    parser: &mut Parser,
    tree: &Tree,
    source: &[u8],
) -> Option<Tree> {
    let root = tree.root_node();
    let mut cursor = root.walk();
    let prefixes: Vec<(usize, usize)> = root
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "annotated_expression")
        .filter_map(|node| {
            let declaration = misread_declaration(node, source)?;
            Some((node.start_byte(), declaration.start_byte()))
        })
        .collect();
    if prefixes.is_empty() {
        return None;
    }
    let mut patched = source.to_vec();
    for (start, end) in prefixes {
        for byte in patched.get_mut(start..end).into_iter().flatten() {
            if !matches!(byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    }
    let reparsed = parse_within_budget(parser, &patched, None)?;
    (!reparsed.root_node().has_error()).then_some(reparsed)
}

/// The infix expression `annotation class D` (or `enum class E { … }`)
/// an `annotated_expression` wraps, through nested annotations.
fn misread_declaration<'t>(annotated: Node<'t>, source: &[u8]) -> Option<Node<'t>> {
    let mut node = annotated;
    while node.kind() == "annotated_expression" {
        let mut cursor = node.walk();
        let inner = node
            .named_children(&mut cursor)
            .find(|child| child.kind() != "annotation")?;
        node = inner;
    }
    let word = |child: Option<Node>| {
        child
            .filter(|c| c.kind() == "identifier")
            .and_then(|c| c.utf8_text(source).ok())
    };
    let misread = node.kind() == "infix_expression"
        && word(node.named_child(0)).is_some_and(|w| MISREAD_SOFT_MODIFIERS.contains(&w))
        && word(node.named_child(1)) == Some("class");
    misread.then_some(node)
}

/// Puts a `;` in `source` in place of the space or tab before each closing
/// `}` token that ends a member or statement on its line, and returns one
/// edit per byte changed, for an incremental reparse. Kotlin reads a body closed on the line its last member ends on
/// (`interface Shape { fun area(): Double }`) as if that `;` were there, but
/// the pinned grammar's automatic-semicolon scanner does not, and reports a
/// missing terminator. The `;` changes nothing in Kotlin and keeps every
/// byte offset, so the caller keeps the reparse only when it is clean.
/// Only `}` tokens of the tree count, never one in a string or comment, and
/// never a template's `${ … }`, where a `;` is not allowed.
fn terminate_closing_lines(root: Node, source: &mut [u8]) -> Vec<InputEdit> {
    let mut edits = Vec::new();
    let mut cursor = root.walk();
    let mut descend = true;
    loop {
        let node = cursor.node();
        if descend && node.kind() == "}" && !node.is_named() && !node.is_missing() {
            let inside_template = node.parent().is_some_and(|p| p.kind() == "interpolation");
            let at = node.start_byte();
            let before = source.get(..at).unwrap_or_default();
            let blanks = before
                .iter()
                .rev()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
            let ends_member = before
                .len()
                .checked_sub(blanks + 1)
                .and_then(|i| before.get(i))
                .is_some_and(|b| !matches!(b, b'{' | b';' | b',' | b'\n' | b'\r'));
            if !inside_template && blanks > 0 && ends_member {
                if let Some(byte) = source.get_mut(at - 1) {
                    *byte = b';';
                    // The blank is on the `}`'s own row, one column left.
                    let end = node.start_position();
                    let start = Point::new(end.row, end.column.saturating_sub(1));
                    edits.push(InputEdit {
                        start_byte: at - 1,
                        old_end_byte: at,
                        new_end_byte: at,
                        start_position: start,
                        old_end_position: end,
                        new_end_position: end,
                    });
                }
            }
        }
        if descend && cursor.goto_first_child() {
            continue;
        }
        if cursor.goto_next_sibling() {
            descend = true;
            continue;
        }
        if !cursor.goto_parent() {
            break;
        }
        descend = false;
    }
    edits
}

impl LanguageParser for KotlinParser {
    fn language_id(&self) -> &'static str {
        "kotlin"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["kt", "kts"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_kotlin_ng::LANGUAGE` is a statically linked
        // grammar compiled into this binary; `set_language` only fails on an
        // ABI mismatch between the grammar and this `tree-sitter` version,
        // which Cargo.lock pins at build time — it never depends on the
        // content of an indexed repo.
        parser
            .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
            .expect("tree-sitter-kotlin-ng grammar is statically valid");

        // tree-sitter's error recovery on some malformed Kotlin grows without
        // useful bound (a 205-byte fuzz input took over 1 GB and a minute),
        // so the parse gets a work budget proportional to the input. The
        // progress callback runs once per 100 parser operations; real Kotlin
        // (kotlinx.coroutines, okhttp, this repo's corpus: 1,710 files)
        // needs at most 0.02 calls per byte, far under this budget. Returning
        // `true` cancels the parse, which then yields no tree.
        // The pinned grammar's external annotation scanner loops over
        // non-whitespace without checking EOF. Its loop also bypasses the
        // progress callback. A final LF gives it a terminator, including for
        // malformed annotations; keep the original source for all locations
        // and extracted text. Files already ending in LF need no allocation.
        let parse_source = if file.contents.ends_with('\n') {
            Cow::Borrowed(file.contents.as_str())
        } else {
            Cow::Owned(format!("{}\n", file.contents))
        };
        let source = parse_source.as_bytes();
        let mut tree =
            parse_within_budget(&mut parser, source, None).ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree (parse work budget exceeded)"
                    .to_string(),
            })?;

        let mut read = Cow::Borrowed(source);
        let mut delegates = Vec::new();
        if tree.root_node().has_error() {
            match reparse_rejected(&mut parser, &tree, &parse_source, &mut delegates) {
                Some((clean, patched)) => {
                    tree = clean;
                    read = Cow::Owned(patched);
                }
                None => {
                    let root = tree.root_node();
                    let error_node = first_error(root).unwrap_or(root);
                    return Err(ParseError::Syntax {
                        path: file.relative_path.clone(),
                        line: error_node.start_position().row as u32 + 1,
                        message: "syntax error".to_string(),
                    });
                }
            }
        }
        if let Some((clean, patched)) =
            reparse_delegated_bodies(&mut parser, &tree, &read, &mut delegates)
        {
            tree = clean;
            read = Cow::Owned(patched);
        }
        if let Some(patched) = reparse_annotated_soft_modifiers(&mut parser, &tree, &read) {
            tree = patched;
        }
        let root = tree.root_node();

        let module_name = module_name_for(&file.relative_path);
        let mut walker = Walker::new(&file.contents, &file.relative_path);
        let mut literals = literals::collect(root, &file.contents);
        for call in delegates.iter().filter_map(Delegate::call) {
            let mut cursor = call.walk();
            for part in call.named_children(&mut cursor) {
                if part.kind() != "annotated_lambda" {
                    literals.extend(literals::collect(part, &file.contents));
                }
            }
        }
        if !delegates.is_empty() {
            literals.sort_by_key(|literal| literal.line);
        }
        walker.delegates = delegates;
        let module_id = walker.push_symbol(
            module_name,
            SymbolKind::Module,
            module_location(&file.contents),
            None,
        );

        // `package foo.bar` — one Module-kind symbol per occurrence, not
        // deduplicated across files, same convention as Go's package clause
        // and C#'s namespace_declaration.
        if let Some(package_header) = find_child(root, "package_header") {
            if let Some(qid) = package_header.named_child(0) {
                // Spans the file, like Go's package clause: everything in it
                // belongs to the package.
                walker.push_symbol(
                    text(qid, &file.contents).to_string(),
                    SymbolKind::Module,
                    module_location(&file.contents),
                    None,
                );
            }
        }

        walker.visit_children(root, module_id, None, 0);
        let mut parsed = walker.finish();
        parsed.literals = literals;
        mct_core::add_qualified_aliases(&mut parsed, "");
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    mct_tree_sitter::module_name(relative_path, &[".kts", ".kt"])
}

/// Span the original file, excluding any synthetic LF supplied to the
/// scanner. Empty input still has a file-level module at line one.
fn module_location(source: &str) -> Location {
    Location {
        line: 1,
        column: 1,
        byte_len: source.len() as u32,
        end_line: Some(source.lines().count().max(1) as u32),
    }
}

/// An `object` declaring `@JvmStatic fun main(args: Array<String>)` (or
/// `vararg args: String`, or no parameter), or a class whose companion
/// object declares one, compiles to a JVM class with a static `main`: the
/// class the `java` launcher can start. Nothing in the source calls it, so
/// it is a possible entry point, never a proven one. A top-level `fun main`
/// needs no hint: it is already no dead-code candidate.
fn main_hint(node: Node, id: SymbolId, source: &str) -> Option<mct_core::EntryPointHint> {
    let body = find_child(node, "class_body")?;
    let has_main = if node.kind() == "object_declaration" {
        declares_jvm_main(body, source)
    } else {
        let mut cursor = body.walk();
        let found = body.named_children(&mut cursor).any(|member| {
            member.kind() == "companion_object"
                && find_child(member, "class_body").is_some_and(|b| declares_jvm_main(b, source))
        });
        found
    };
    has_main.then(|| mct_core::EntryPointHint {
        symbol: id,
        framework: "jvm".to_string(),
        rule: "jvm-static-main".to_string(),
        evidence: "@JvmStatic fun main of this object or its companion".to_string(),
        requires: None,
    })
}

fn declares_jvm_main(body: Node, source: &str) -> bool {
    let mut cursor = body.walk();
    let found = body.named_children(&mut cursor).any(|member| {
        member.kind() == "function_declaration"
            && member
                .child_by_field_name("name")
                .is_some_and(|name| text(name, source) == "main")
            && is_jvm_static(member, source)
            && takes_main_arguments(member, source)
    });
    found
}

fn is_jvm_static(function: Node, source: &str) -> bool {
    let Some(modifiers) = find_child(function, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    let found = modifiers.named_children(&mut cursor).any(|m| {
        m.kind() == "annotation"
            && matches!(
                text(m, source).trim_start_matches('@'),
                "JvmStatic" | "kotlin.jvm.JvmStatic"
            )
    });
    found
}

/// No parameter, `args: Array<String>` or `vararg args: String`.
fn takes_main_arguments(function: Node, source: &str) -> bool {
    let Some(parameters) = find_child(function, "function_value_parameters") else {
        return false;
    };
    let vararg = find_child(parameters, "parameter_modifiers")
        .is_some_and(|m| text(m, source).split_whitespace().any(|w| w == "vararg"));
    let mut cursor = parameters.walk();
    let params: Vec<Node> = parameters
        .named_children(&mut cursor)
        .filter(|p| p.kind() == "parameter")
        .collect();
    let [param] = params.as_slice() else {
        return params.is_empty();
    };
    let mut inner = param.walk();
    let ty = param
        .named_children(&mut inner)
        .find(|c| c.kind() == "user_type")
        .map(|t| text(t, source).split_whitespace().collect::<String>());
    match ty.as_deref() {
        Some("String") => vararg,
        Some("Array<String>") => !vararg,
        _ => false,
    }
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// `class_declaration` covers `class`/`data class`/`interface` alike; the
/// grammar's only signal is the anonymous `interface` token (no field, no
/// dedicated node kind), so it's found by scanning all children (not just
/// named ones — the token itself is unnamed).
/// The functions of `kotlin.Any` a subclass can override.
const ANY_METHODS: [&str; 3] = ["equals", "hashCode", "toString"];

/// The direct supertypes a class, object or object expression names in
/// its delegation specifiers: `Base()` (a constructor call: the
/// superclass), `Shape` or `Shape by impl`. One that names no superclass
/// also has the root, external: `Any`, or `Enum` for an enum class.
fn direct_supertypes(node: Node, source: &str) -> Vec<Supertype> {
    let mut named = Vec::new();
    let mut has_superclass = false;
    if let Some(delegations) = find_child(node, "delegation_specifiers") {
        let mut cursor = delegations.walk();
        for spec in delegations.named_children(&mut cursor) {
            let mut parts = spec.walk();
            let target = spec
                .named_children(&mut parts)
                .find(|part| part.kind() != "annotation");
            let Some(target) = target else {
                continue;
            };
            let user_type = match target.kind() {
                "constructor_invocation" => {
                    has_superclass = true;
                    target.named_child(0)
                }
                "explicit_delegation" => target.named_child(0),
                "user_type" => Some(target),
                _ => None,
            };
            if let Some(type_id) = user_type
                .filter(|t| t.kind() == "user_type")
                .and_then(last_identifier_child)
            {
                named.push(Supertype {
                    name: text(type_id, source).to_string(),
                    external: false,
                });
            }
        }
    }
    if !has_superclass {
        let root = if find_child(node, "enum_class_body").is_some() {
            "Enum"
        } else {
            "Any"
        };
        named.push(Supertype {
            name: root.to_string(),
            external: true,
        });
    }
    named
}

/// Whether `declaration`'s modifiers include `override`.
fn has_override_modifier(declaration: Node, source: &str) -> bool {
    let Some(modifiers) = find_child(declaration, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    let found = modifiers
        .children(&mut cursor)
        .any(|m| m.kind() == "member_modifier" && text(m, source) == "override");
    found
}

/// The last identifier of the type an `annotation` names, past a use-site
/// target (`field:`) and through a constructor call (`Inject(order = 1)`).
fn annotation_class_name(annotation: Node) -> Option<Node> {
    let mut cursor = annotation.walk();
    let named: Vec<Node> = annotation.named_children(&mut cursor).collect();
    let user_type = named.into_iter().find_map(|part| match part.kind() {
        "user_type" => Some(part),
        "constructor_invocation" => part.named_child(0).filter(|t| t.kind() == "user_type"),
        _ => None,
    })?;
    let mut cursor = user_type.walk();
    let last = user_type
        .named_children(&mut cursor)
        .filter(|part| part.kind() == "identifier")
        .last();
    last
}

fn is_interface(class_declaration: Node) -> bool {
    let mut cursor = class_declaration.walk();
    let children: Vec<Node> = class_declaration.children(&mut cursor).collect();
    children.into_iter().any(|c| c.kind() == "interface")
}

/// Whether `class_declaration` is an `enum class`: an `enum` class
/// modifier, or an enum body (`enum class E { A }` misread after an
/// annotation keeps only the body).
fn is_enum(class_declaration: Node) -> bool {
    if find_child(class_declaration, "enum_class_body").is_some() {
        return true;
    }
    find_child(class_declaration, "modifiers").is_some_and(|modifiers| {
        let mut cursor = modifiers.walk();
        let found = modifiers.named_children(&mut cursor).any(|m| {
            m.kind() == "class_modifier" && m.child(0).is_some_and(|k| k.kind() == "enum")
        });
        found
    })
}

/// The last `identifier` child of a `navigation_expression`
/// (`receiver.member` → `member`), i.e. the callee name for a
/// `receiver.method(...)` call — same "outermost field wins" precedent as
/// Java's `method_invocation`/Go's `selector_expression`.
fn last_identifier_child(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    let idents: Vec<Node> = node
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "identifier")
        .collect();
    idents.last().copied()
}

/// The name being invoked by a `call_expression`: its first child is the
/// callee expression (no field name in this grammar), either a bare
/// `identifier` (`foo()`) or a `navigation_expression` (`a.b.foo()`, where
/// the last identifier segment is the call name).
fn callee_identifier(callee: Node) -> Option<Node> {
    match callee.kind() {
        "identifier" => Some(callee),
        "navigation_expression" => last_identifier_child(callee),
        _ => None,
    }
}

/// `node` without its prefix operators: the grammar reads `!f(x)` as a call
/// of `!f`, and `!a.f(x)` as one on `!a`. A postfix `a!!` stays.
fn unprefixed(mut node: Node) -> Node {
    while node.kind() == "unary_expression" {
        match node.child_by_field_name("argument") {
            Some(argument) if argument.start_byte() > node.start_byte() => node = argument,
            _ => break,
        }
    }
    node
}

/// The callee of `f<T>(x)` or `f<T> { … }`, which the grammar reads as the
/// comparisons `(f < T) > (x)` when there is one plain type and one argument.
/// Kotlin always reads that text as a call.
fn misread_generic_callee(comparison: Node) -> Option<Node> {
    let operand = |node: Node<'_>, operator: &str| {
        node.kind() == "binary_expression"
            && node
                .children(&mut node.walk())
                .any(|c| !c.is_named() && c.kind() == operator)
    };
    let left = comparison.child_by_field_name("left")?;
    if !operand(comparison, ">") || !operand(left, "<") {
        return None;
    }
    // `f<T>(x).g()` and `f<T>(x) ?: y` start with the argument.
    let mut argument = comparison.child_by_field_name("right")?;
    while !matches!(
        argument.kind(),
        "parenthesized_expression" | "lambda_literal"
    ) {
        argument = argument.child(0)?;
    }
    // `a + f<T>(x)` ends with the callee.
    let mut callee = left.child_by_field_name("left")?;
    loop {
        callee = unprefixed(callee);
        match callee.kind() {
            "identifier" | "navigation_expression" => return Some(callee),
            "binary_expression" | "infix_expression" => {
                callee = callee.named_child(callee.named_child_count().checked_sub(1)?)?;
            }
            _ => return None,
        }
    }
}

/// A `function_declaration`'s extension receiver type (`fun String.shout()`
/// → `"String"`), if any: the grammar puts a bare `user_type` positionally
/// before the `name` field only for extension functions — generics
/// (`type_parameters`) and modifiers use different node kinds, so this can't
/// collide with them.
fn extension_receiver(function_declaration: Node, source: &str) -> Option<String> {
    let name = function_declaration.child_by_field_name("name")?;
    let mut cursor = function_declaration.walk();
    for child in function_declaration.children(&mut cursor) {
        if child.start_byte() >= name.start_byte() {
            break;
        }
        if child.kind() == "user_type" {
            return Some(receiver_type_name(child, source));
        }
    }
    None
}

/// The type an extension's receiver names, as other symbols name it:
/// `Collection<Order>` → `Collection`.
fn receiver_type_name(user_type: Node, source: &str) -> String {
    let name = text(user_type, source);
    name.split('<').next().unwrap_or(name).trim().to_string()
}

/// The parameter name inside a primary-constructor `class_parameter`
/// (`val name: String`, `private val items: ...`): the first plain
/// `identifier` child — modifiers/`val`/`var` are distinct node kinds, so
/// this can't pick up the wrong token.
fn class_parameter_name(class_parameter: Node) -> Option<Node> {
    let mut cursor = class_parameter.walk();
    let children: Vec<Node> = class_parameter.children(&mut cursor).collect();
    children.into_iter().find(|c| c.kind() == "identifier")
}

/// Whether a `class_parameter` is promoted to a property (`val`/`var`
/// before the name) versus a plain constructor-only parameter.
fn is_promoted_property(class_parameter: Node) -> bool {
    let mut cursor = class_parameter.walk();
    let children: Vec<Node> = class_parameter.children(&mut cursor).collect();
    children
        .into_iter()
        .any(|c| c.kind() == "val" || c.kind() == "var")
}

mod compat;
mod details;
mod http_routes;
mod literals;
mod locals;
mod receivers;
mod tokens;

pub use tokens::KotlinTokenSource;

/// Where a name [`Walker::push_name_use`] records is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NamePlace {
    Value,
    /// `Outer` in the type `Outer.Inner`: a type, or a package.
    TypeQualifier,
    Type,
}

#[derive(Default)]
struct Walker<'a> {
    source: &'a str,
    path: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    next_id: SymbolId,
    /// Declared types of the enclosing functions' locals (see `receivers`).
    locals: receivers::Types,
    /// Top-level functions this file imports, by the name a call uses (the
    /// alias, or the function's own): `(function, package segment)`.
    function_imports: std::collections::HashMap<String, (String, String)>,
    /// Bare calls of an imported name: `(relation, bound name)`, decided in
    /// `finish` once every declaration of the file is known.
    import_calls: Vec<(usize, String)>,
    /// What each enclosing class or object body declares, innermost last.
    classes: Vec<receivers::ClassScope>,
    /// The class `this` is, an index into `classes`; `None` inside a
    /// lambda, whose `this` may be its receiver (`apply { … }`).
    this_class: Option<usize>,
    /// Inside a member extension (`fun File.toPath()` in a class), whose
    /// `this` is its receiver.
    in_extension: bool,
    /// Type parameters (`<T>`) of the enclosing declarations.
    type_parameters: Vec<&'a str>,
    /// Inside a delegation specifier or an annotation, whose types have
    /// relations of their own.
    in_supertype: bool,
    /// Delegate expressions blanked from the tree being walked.
    delegates: Vec<Delegate>,
    /// Declaration details of the symbols recorded so far (ADR-034).
    details: Vec<mct_core::SymbolDetail>,
    /// Direct supertypes of each enclosing class, object or enum entry
    /// body, innermost last: what an `override fun` there can override (D8).
    supertypes: Vec<Vec<Supertype>>,
    /// Classes and objects holding a JVM `main` (see `main_hint`).
    entry_points: Vec<mct_core::EntryPointHint>,
    /// HTTP endpoints this file declares (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
    spring: bool,
    retrofit: bool,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
            spring: http_routes::mentions_spring(source),
            retrofit: http_routes::mentions_retrofit(source),
            ..Self::default()
        }
    }

    fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
    ) -> SymbolId {
        mct_tree_sitter::push_symbol(
            &mut self.symbols,
            &mut self.next_id,
            name,
            kind,
            location,
            parent,
        )
    }

    /// D8: an `override val`/`var` (`declaration` is a
    /// `property_declaration` or a constructor `class_parameter`) overrides
    /// a same-named property of a direct supertype.
    fn push_property_overrides(&mut self, id: SymbolId, declaration: Node, name_node: Node) {
        if !has_override_modifier(declaration, self.source) {
            return;
        }
        let supertypes = self.supertypes.last().cloned().unwrap_or_default();
        mct_tree_sitter::push_property_overrides(
            &mut self.relations,
            &mut self.relation_targets,
            id,
            text(name_node, self.source),
            location(name_node),
            &supertypes,
        );
    }

    fn push_relation(
        &mut self,
        from: SymbolId,
        kind: RelationKind,
        to_name: String,
        loc: Location,
    ) {
        mct_tree_sitter::push_relation(&mut self.relations, from, kind, to_name, loc);
    }

    /// A `references` relation from `from` to the annotation class each
    /// annotation on `declaration` names: `Audited` for `@Audited`,
    /// `@shop.meta.Audited` or `@field:Audited(…)`. An annotation is a
    /// class, so a same-named function is never the target.
    fn push_annotations(&mut self, declaration: Node, from: SymbolId) {
        let Some(modifiers) = find_child(declaration, "modifiers") else {
            return;
        };
        let mut cursor = modifiers.walk();
        let names: Vec<Node> = modifiers
            .named_children(&mut cursor)
            .filter(|m| m.kind() == "annotation")
            .filter_map(annotation_class_name)
            .collect();
        for name in names {
            self.push_type_relation(
                from,
                RelationKind::References,
                Some(SymbolKind::Class),
                name,
            );
        }
    }

    /// `user_type` names a type in a declaration or an expression: a
    /// `references` relation from `owner` to its last segment
    /// (`a.b.Money` → `Money`). A type parameter, a supertype and an
    /// annotation add nothing here: those are relations of their own.
    fn push_type_use(&mut self, user_type: Node, owner: SymbolId) {
        let mut cursor = user_type.walk();
        let segments: Vec<Node> = user_type
            .named_children(&mut cursor)
            .filter(|c| c.kind() == "identifier")
            .collect();
        // `Outer.Inner` also uses `Outer`, which declares `Inner`.
        let mut qualifier = None;
        for segment in segments.iter().rev().skip(1).rev() {
            let place = NamePlace::TypeQualifier;
            qualifier = self.push_name_use(*segment, place, qualifier.as_deref(), owner);
        }
        if self.in_supertype {
            return;
        }
        let Some(name_node) = last_identifier_child(user_type) else {
            return;
        };
        self.push_name_use(name_node, NamePlace::Type, qualifier.as_deref(), owner);
    }

    /// `name_node` names a type, an `object`, an enum entry or a constant,
    /// declared in `qualifier` when given: a `references` relation from
    /// `owner`. By Kotlin's convention only a capitalized name is one,
    /// except where the grammar only takes a type.
    /// Returns the name, when it can qualify the next one.
    fn push_name_use(
        &mut self,
        name_node: Node,
        place: NamePlace,
        qualifier: Option<&str>,
        owner: SymbolId,
    ) -> Option<String> {
        let written = text(name_node, self.source);
        if !(place == NamePlace::Type || written.starts_with(char::is_uppercase)) {
            return None;
        }
        if CORE_TYPES.contains(&written)
            || self.type_parameters.contains(&written)
            || (place == NamePlace::Value
                && qualifier.is_none()
                && self.locals.contains_key(written))
        {
            return None;
        }
        let name = written.to_string();
        if let Some(qualifier) = qualifier {
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                qualifier: Some(qualifier.to_string()),
                ..Default::default()
            });
        }
        self.push_relation(
            owner,
            RelationKind::References,
            name.clone(),
            location(name_node),
        );
        Some(name)
    }

    /// `Factory.make()`, `Color.RED`: the receiver is a use of the name it
    /// is, and the member, when it is not what a call calls, of its own.
    fn push_navigation_uses(&mut self, node: Node, owner: SymbolId, called: impl Fn() -> bool) {
        let Some(receiver) = node.named_child(0).map(unprefixed) else {
            return;
        };
        let qualifier = match receiver.kind() {
            "identifier" => self.push_name_use(receiver, NamePlace::Value, None, owner),
            // Its own visit records it.
            "navigation_expression" => last_identifier_child(receiver)
                .map(|n| text(n, self.source))
                .filter(|n| n.starts_with(char::is_uppercase))
                .map(str::to_string),
            _ => None,
        };
        let member = last_identifier_child(node).filter(|m| *m != receiver);
        if let (Some(qualifier), Some(member)) = (qualifier, member) {
            if text(member, self.source).starts_with(char::is_uppercase) && !called() {
                self.push_name_use(member, NamePlace::Value, Some(&qualifier), owner);
            }
        }
    }

    /// What the delegate expression blanked from the specifier at `start`
    /// calls and names, without the class body it was read with.
    fn visit_delegate(&mut self, start: usize, owner: SymbolId, depth: u32) {
        let Some(at) = self.delegates.iter().position(|d| d.specifier == start) else {
            return;
        };
        let delegate = self.delegates.swap_remove(at);
        let Some(call) = delegate.call() else {
            return;
        };
        let Some(callee) = call.child(0).map(unprefixed) else {
            return;
        };
        if find_child(call, "value_arguments").is_some() {
            // The body is no argument.
            let arguments = receivers::argument_count(call).saturating_sub(1);
            self.push_call(callee, arguments, owner);
        } else if callee.kind() == "identifier" {
            self.push_name_use(callee, NamePlace::Value, None, owner);
        }
        let mut cursor = call.walk();
        for part in call.named_children(&mut cursor) {
            if part == callee && callee.kind() == "navigation_expression" {
                let called = find_child(call, "value_arguments").is_some();
                self.push_navigation_uses(callee, owner, || called);
                self.visit_children(callee, owner, None, depth + 1);
            } else if part.kind() != "annotated_lambda" {
                self.visit(part, owner, None, depth + 1);
            }
        }
    }

    /// `relation` to the type named by `type_id` (a supertype or an
    /// annotation class), restricted to symbols of `target_kind` when the
    /// syntax fixes it.
    fn push_type_relation(
        &mut self,
        from: SymbolId,
        relation: RelationKind,
        target_kind: Option<SymbolKind>,
        type_id: Node,
    ) {
        if target_kind.is_some() {
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                kind: target_kind,
                ..Default::default()
            });
        }
        self.push_relation(
            from,
            relation,
            text(type_id, self.source).to_string(),
            location(type_id),
        );
    }

    /// A `calls` relation from `class` for each `constructor(…) : super(…)`
    /// in its body: to the superclass, when the header names exactly one
    /// supertype without `()` (`class B : Base`), or to `kotlin.Any`,
    /// external, when it names none but delegated interfaces. Several such
    /// supertypes give none: the parser can't tell which is the class. A
    /// `this(…)` delegation calls the class itself, so it gives none either.
    fn push_super_delegation_calls(&mut self, class_node: Node, class: SymbolId) {
        let Some(body) = find_child(class_node, "class_body") else {
            return;
        };
        let mut bare = Vec::new();
        let mut has_constructor_call = false;
        if let Some(delegations) = find_child(class_node, "delegation_specifiers") {
            let mut cursor = delegations.walk();
            for spec in delegations.named_children(&mut cursor) {
                match spec.named_child(0).map(|t| (t.kind(), t)) {
                    Some(("user_type", t)) => bare.extend(last_identifier_child(t)),
                    Some(("constructor_invocation", _)) => has_constructor_call = true,
                    _ => {}
                }
            }
        }
        if has_constructor_call || bare.len() > 1 {
            return;
        }
        let mut cursor = body.walk();
        let keywords: Vec<Node> = body
            .named_children(&mut cursor)
            .filter(|member| member.kind() == "secondary_constructor")
            .filter_map(|ctor| find_child(ctor, "constructor_delegation_call"))
            .filter_map(|call| call.child(0).filter(|k| k.kind() == "super"))
            .collect();
        let (target, kind, external) = match bare.first() {
            Some(superclass) => (
                text(*superclass, self.source).to_string(),
                Some(SymbolKind::Class),
                false,
            ),
            None => ("Any".to_string(), None, true),
        };
        // At the keyword, so two constructors' calls stay distinct.
        for keyword in keywords {
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                kind,
                external,
                ..Default::default()
            });
            self.push_relation(
                class,
                RelationKind::Calls,
                target.clone(),
                location(keyword),
            );
        }
    }

    fn visit_children(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        if node.child_count() == 0 {
            return;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child, owner, type_name, depth + 1);
        }
    }

    /// `owner` is the innermost enclosing function/method (calls attach to
    /// it) or the file-level module for top-level statements; `type_name` is
    /// the innermost enclosing class/interface/object, used as `parent` for
    /// members declared directly inside it.
    fn visit(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        // Kept on the way down: asking a node for its parent searches the
        // tree from the root.
        let outer_parameters = self.type_parameters.len();
        let outer_supertype = self.in_supertype;
        match node.kind() {
            "delegation_specifier" | "annotation" => self.in_supertype = true,
            "class_body" | "function_body" => self.in_supertype = false,
            "class_declaration" | "function_declaration" => {
                self.in_supertype = false;
                self.push_type_parameters(node);
            }
            "property_declaration" => self.push_type_parameters(node),
            _ => {}
        }
        self.visit_node(node, owner, type_name, depth);
        self.type_parameters.truncate(outer_parameters);
        self.in_supertype = outer_supertype;
    }

    fn push_type_parameters(&mut self, declaration: Node) {
        let Some(parameters) = find_child(declaration, "type_parameters") else {
            return;
        };
        let mut cursor = parameters.walk();
        for parameter in parameters.named_children(&mut cursor) {
            if parameter.kind() == "type_parameter" {
                let name = find_child(parameter, "identifier").or_else(|| parameter.named_child(0));
                self.type_parameters
                    .extend(name.map(|n| text(n, self.source)));
            }
        }
    }

    fn visit_node(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        match node.kind() {
            "class_declaration" | "object_declaration" => {
                let kind = if node.kind() == "class_declaration" && is_interface(node) {
                    SymbolKind::Interface
                } else if node.kind() == "class_declaration" && is_enum(node) {
                    SymbolKind::Enum
                } else {
                    // `object_declaration` reuses Class — see module doc.
                    SymbolKind::Class
                };
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name.clone(),
                    kind,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                if let Some(hint) = main_hint(node, id, self.source) {
                    self.entry_points.push(hint);
                }
                self.push_annotations(node, id);

                if let Some(delegations) = find_child(node, "delegation_specifiers") {
                    let mut cursor = delegations.walk();
                    for spec in delegations.named_children(&mut cursor) {
                        if spec.kind() != "delegation_specifier" {
                            continue;
                        }
                        if let Some(target) = spec.named_child(0) {
                            match target.kind() {
                                // `Shape(4)` — a constructor call, so `Shape` is the
                                // superclass: a class, never a function `Shape`.
                                // `p.Shape<T>(4)` names `Shape`, its last segment.
                                "constructor_invocation" => {
                                    if let Some(type_id) = target
                                        .named_child(0)
                                        .filter(|t| t.kind() == "user_type")
                                        .and_then(last_identifier_child)
                                    {
                                        self.push_type_relation(
                                            id,
                                            RelationKind::Extends,
                                            Some(SymbolKind::Class),
                                            type_id,
                                        );
                                        // …and calls its constructor, from
                                        // the class: a constructor is no
                                        // symbol.
                                        self.push_type_relation(
                                            id,
                                            RelationKind::Calls,
                                            Some(SymbolKind::Class),
                                            type_id,
                                        );
                                    }
                                }
                                // A bare type name, no call. An interface's
                                // supertypes are interfaces it extends; a
                                // class's is usually one it implements, but
                                // can be its superclass when only secondary
                                // constructors call `super(…)`, so its kind
                                // stays open.
                                // `Shape by impl` implements `Shape`, which can
                                // only be an interface.
                                "explicit_delegation" => {
                                    if let Some(type_id) = target
                                        .named_child(0)
                                        .filter(|t| t.kind() == "user_type")
                                        .and_then(last_identifier_child)
                                    {
                                        self.push_type_relation(
                                            id,
                                            RelationKind::Implements,
                                            Some(SymbolKind::Interface),
                                            type_id,
                                        );
                                    }
                                }
                                "user_type" => {
                                    if let Some(type_id) = last_identifier_child(target) {
                                        let (relation, target_kind) =
                                            if kind == SymbolKind::Interface {
                                                (RelationKind::Extends, Some(SymbolKind::Interface))
                                            } else {
                                                (RelationKind::Implements, None)
                                            };
                                        self.push_type_relation(id, relation, target_kind, type_id);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }

                self.push_super_delegation_calls(node, id);
                self.supertypes.push(direct_supertypes(node, self.source));
                self.classes
                    .push(receivers::class_scope(&name, node, self.source));
                let outer_this = self.this_class.replace(self.classes.len() - 1);
                let outer_locals = std::mem::take(&mut self.locals);
                let outer_extension = std::mem::take(&mut self.in_extension);
                // What runs as the class is built (parameter defaults,
                // property initializers, `init` blocks, secondary
                // constructors) is the class's: a constructor is no symbol.
                if let Some(primary_ctor) = find_child(node, "primary_constructor") {
                    self.visit_children(primary_ctor, id, Some(&name), depth + 1);
                }
                // So are superclass arguments and delegates.
                if let Some(delegations) = find_child(node, "delegation_specifiers") {
                    self.visit_children(delegations, id, None, depth + 1);
                }
                if let Some(body) =
                    find_child(node, "class_body").or_else(|| find_child(node, "enum_class_body"))
                {
                    self.visit_children(body, id, Some(&name), depth + 1);
                }
                self.locals = outer_locals;
                self.in_extension = outer_extension;
                self.this_class = outer_this;
                self.classes.pop();
                self.supertypes.pop();
            }
            // `object : Runnable { … }`: an anonymous class whose direct
            // supertypes are its delegation specifiers.
            "object_literal" => {
                self.supertypes.push(direct_supertypes(node, self.source));
                self.push_object_supertypes(node, owner);
                let outer_this = self.this_class.take();
                self.visit_children(node, owner, type_name, depth + 1);
                self.this_class = outer_this;
                self.supertypes.pop();
            }
            // `NEW { override fun next() = … }`: a field of the enum; its
            // body overrides members of the enum, so they keep its name.
            "enum_entry" => {
                let entry =
                    find_child(node, "identifier").map(|n| text(n, self.source).to_string());
                if let Some(entry) = &entry {
                    self.push_symbol(
                        entry.clone(),
                        SymbolKind::Field,
                        location(node),
                        type_name.map(str::to_string),
                    );
                }
                // The entry's body is its own subclass of the enum: its
                // functions have the entry as their parent and the enum as
                // their supertype, so their override of the enum's function
                // has one candidate, never themselves.
                let enum_type = type_name.map(|name| Supertype {
                    name: name.to_string(),
                    external: false,
                });
                self.supertypes.push(enum_type.into_iter().collect());
                self.visit_children(node, owner, entry.as_deref().or(type_name), depth + 1);
                self.supertypes.pop();
            }
            "class_parameter" => {
                if is_promoted_property(node) {
                    if let Some(name_node) = class_parameter_name(node) {
                        let id = self.push_symbol(
                            text(name_node, self.source).to_string(),
                            SymbolKind::Field,
                            location(node),
                            type_name.map(str::to_string),
                        );
                        self.details
                            .push(details::property_detail(node, id, self.source));
                        self.push_annotations(node, id);
                        self.push_property_overrides(id, node, name_node);
                    }
                }
                // Default-value expressions (`= mutableListOf()`) may still
                // contain calls worth indexing, promoted property or not.
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "function_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let receiver = extension_receiver(node, self.source);
                let outer_extension = self.in_extension;
                self.in_extension |= receiver.is_some();
                let parent = receiver.or_else(|| type_name.map(str::to_string));
                // A member or an extension is a method of its type; a
                // top-level or local `fun` is a function.
                let kind = if parent.is_some() {
                    SymbolKind::Method
                } else {
                    SymbolKind::Function
                };
                // A local `fun` belongs to the function or method it is
                // declared in.
                let parent = parent.or_else(|| {
                    self.symbols
                        .iter()
                        .find(|s| s.id == owner)
                        .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
                        .map(|s| s.name.clone())
                });
                let id = self.push_symbol(name, kind, location(node), parent);
                self.details
                    .push(details::function_detail(node, id, self.source));
                let params: Vec<Node> = find_child(node, "function_value_parameters")
                    .into_iter()
                    .collect();
                mct_tree_sitter::push_parameters(
                    &mut self.symbols,
                    &mut self.next_id,
                    &self.details,
                    &params,
                    self.source,
                    id,
                );
                if let Some(body) = locals::body(node) {
                    mct_tree_sitter::push_locals(
                        &mut self.symbols,
                        &mut self.next_id,
                        body,
                        self.source,
                        &locals::GRAMMAR,
                        id,
                        &Default::default(),
                    );
                }
                self.push_annotations(node, id);
                if self.spring {
                    self.join_points
                        .extend(http_routes::declarations(node, self.source, id));
                }
                if self.retrofit {
                    self.join_points
                        .extend(http_routes::retrofit_use(node, self.source, id));
                }
                if has_override_modifier(node, self.source) {
                    if let Some(name_node) = node.child_by_field_name("name") {
                        let supertypes = self.supertypes.last().cloned().unwrap_or_default();
                        mct_tree_sitter::push_overrides(
                            &mut self.relations,
                            &mut self.relation_targets,
                            id,
                            text(name_node, self.source),
                            location(name_node),
                            &supertypes,
                            &ANY_METHODS,
                        );
                    }
                }
                let mut locals = self.locals.clone();
                let mut cursor = node.walk();
                for part in node.named_children(&mut cursor) {
                    receivers::locals(part, self.source, &mut locals, depth + 1);
                }
                let outer_locals = std::mem::replace(&mut self.locals, locals);
                // The receiver and return types of the function name types.
                let mut cursor = node.walk();
                let signature: Vec<Node> = node
                    .named_children(&mut cursor)
                    .filter(|part| {
                        matches!(
                            part.kind(),
                            "user_type" | "nullable_type" | "function_type" | "parenthesized_type"
                        )
                    })
                    .collect();
                for ty in signature {
                    self.visit(ty, id, None, depth + 1);
                }
                // Inside the body no declaration is a member of the
                // enclosing type: a local `val` is no field, a local `fun`
                // no method.
                if let Some(params) = find_child(node, "function_value_parameters") {
                    self.visit_children(params, id, None, depth + 1);
                }
                if let Some(body) = find_child(node, "function_body") {
                    self.visit_children(body, id, None, depth + 1);
                }
                self.locals = outer_locals;
                self.in_extension = outer_extension;
            }
            // A type named in a declaration or an expression: `val c:
            // Config?`, `List<Row>`, `o is Marker`, `o as Flag`.
            "user_type" => {
                self.push_type_use(node, owner);
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "lambda_literal" | "anonymous_function" => {
                let outer_this = self.this_class.take();
                self.visit_children(node, owner, type_name, depth + 1);
                self.this_class = outer_this;
            }
            "property_declaration" if type_name.is_none() && named_lambda(node).is_some() => {
                self.visit_named_lambda(node, owner, depth);
            }
            "property_declaration" => {
                if type_name.is_some() {
                    if let Some(var_decl) = find_child(node, "variable_declaration") {
                        if let Some(name_node) = var_decl.named_child(0) {
                            let id = self.push_symbol(
                                text(name_node, self.source).to_string(),
                                SymbolKind::Field,
                                location(node),
                                type_name.map(str::to_string),
                            );
                            self.details
                                .push(details::property_detail(node, id, self.source));
                            self.push_annotations(node, id);
                            self.push_property_overrides(id, node, name_node);
                        }
                    }
                } else if node.parent().is_some_and(|p| p.kind() == "source_file") {
                    self.push_file_properties(node);
                }
                // Always recurse: initializer expressions (`val x = Foo()`)
                // may contain calls even for locals we don't index as Field.
                let outer_extension = self.in_extension;
                self.in_extension |= find_child(node, "user_type").is_some();
                self.visit_children(node, owner, type_name, depth + 1);
                self.in_extension = outer_extension;
            }
            // `typealias Ids = List<Long>`: the grammar puts the alias's
            // name in the `type` field.
            "type_alias" => {
                if let Some(name_node) = node.child_by_field_name("type") {
                    let id = self.push_symbol(
                        text(name_node, self.source).to_string(),
                        SymbolKind::TypeAlias,
                        location(node),
                        type_name.map(str::to_string),
                    );
                    self.details
                        .push(details::type_detail(node, id, self.source));
                    self.push_annotations(node, id);
                }
            }
            "import" => {
                let mut cursor = node.walk();
                let named: Vec<Node> = node.named_children(&mut cursor).collect();
                if let Some(path) = named.first() {
                    self.push_type_import(owner, text(*path, self.source), location(node));
                    let alias = named.get(1).map(|a| text(*a, self.source));
                    self.note_function_import(text(*path, self.source), alias);
                }
                let imported = if named.len() >= 2 {
                    // `import a.b.Foo as Bar` — the alias is what call sites use.
                    Some(named[1])
                } else {
                    named.first().and_then(|qid| {
                        let mut c = qid.walk();
                        let idents: Vec<Node> = qid
                            .named_children(&mut c)
                            .filter(|n| n.kind() == "identifier")
                            .collect();
                        idents.last().copied()
                    })
                };
                if let Some(name_node) = imported {
                    self.push_relation(
                        owner,
                        RelationKind::Imports,
                        text(name_node, self.source).to_string(),
                        location(node),
                    );
                }
            }
            "call_expression" => {
                if let Some(callee) = node.child(0) {
                    self.push_call(unprefixed(callee), receivers::argument_count(node), owner);
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "binary_expression" => {
                if let Some(callee) = misread_generic_callee(node) {
                    self.push_call(callee, 1, owner);
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            // `::parse`, `Box::size`: the function is named, not called.
            "callable_reference" => {
                self.push_callable_reference(node, owner);
                self.visit_children(node, owner, type_name, depth + 1);
            }
            // `Box::size` parses as a navigation with a `::` operator.
            "navigation_expression"
                if node
                    .children(&mut node.walk())
                    .any(|c| !c.is_named() && c.kind() == "::") =>
            {
                self.push_callable_reference(node, owner);
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "navigation_expression" => {
                self.push_navigation_uses(node, owner, || is_callee(node));
                self.visit_children(node, owner, type_name, depth + 1);
            }
            // `a until b` calls `until`, a member or an extension of `a`.
            "infix_expression" => {
                if let Some(function) = node.named_child(1).filter(|f| f.kind() == "identifier") {
                    self.relation_targets.push(RelationTarget {
                        relation: self.relations.len(),
                        member: true,
                        ..Default::default()
                    });
                    self.push_relation(
                        owner,
                        RelationKind::Calls,
                        text(function, self.source).to_string(),
                        location(function),
                    );
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "identifier" => {
                if text(node, self.source).starts_with(char::is_uppercase) && is_value(node) {
                    self.push_name_use(node, NamePlace::Value, None, owner);
                }
            }
            "delegation_specifier" => {
                self.visit_children(node, owner, type_name, depth + 1);
                self.visit_delegate(node.start_byte(), owner, depth + 1);
            }
            _ => self.visit_children(node, owner, type_name, depth + 1),
        }
    }

    /// `object : Base(1), Shape { … }` has no symbol of its own: `owner`
    /// uses its supertypes and calls the superclass's constructor.
    fn push_object_supertypes(&mut self, object: Node, owner: SymbolId) {
        let Some(delegations) = find_child(object, "delegation_specifiers") else {
            return;
        };
        let mut cursor = delegations.walk();
        let targets: Vec<Node> = delegations
            .named_children(&mut cursor)
            .filter_map(|spec| spec.named_child(0))
            .collect();
        for target in targets {
            let constructed = target.kind() == "constructor_invocation";
            let user_type = if target.kind() == "user_type" {
                Some(target)
            } else {
                target.named_child(0).filter(|t| t.kind() == "user_type")
            };
            let Some(name) = user_type.and_then(last_identifier_child) else {
                continue;
            };
            self.push_name_use(name, NamePlace::Type, None, owner);
            if constructed {
                let class = Some(SymbolKind::Class);
                self.push_type_relation(owner, RelationKind::Calls, class, name);
            }
        }
    }

    /// A `calls` relation from `owner` to what `callee`, a name or
    /// `receiver.name`, names.
    fn push_call(&mut self, callee: Node, arguments: usize, owner: SymbolId) {
        if let Some(name_node) = callee_identifier(callee) {
            if let Some(receiver) = Some(callee)
                .filter(|c| c.kind() == "navigation_expression")
                .and_then(|c| c.named_child(0))
                .map(unprefixed)
            {
                self.push_receiver(receiver, text(name_node, self.source));
            }
            // A bare call of an imported function names the function,
            // not the alias it is imported under.
            let written = text(name_node, self.source);
            let bare = callee.kind() == "identifier";
            // A member wins over an import.
            let own = bare && self.is_own_method(written, arguments);
            let imported = (bare && !own)
                .then(|| self.function_imports.get(written))
                .flatten()
                .map(|(function, _)| function.clone());
            let imports_name = imported.is_some();
            // location(name_node), not location(node): a chained call
            // (`a.f(x).f(y)`) would otherwise collide two distinct
            // calls into one indistinguishable row.
            let relation = self.relations.len();
            self.push_relation(
                owner,
                RelationKind::Calls,
                imported.unwrap_or_else(|| written.to_string()),
                location(name_node),
            );
            if imports_name && self.relations.len() > relation {
                self.import_calls.push((relation, written.to_string()));
            } else if own {
                self.relation_targets.push(RelationTarget {
                    relation,
                    qualifier: self.this_class_name(),
                    path: Some(self.path.to_string()),
                    ..Default::default()
                });
            }
        }
    }

    fn this_class_name(&self) -> Option<String> {
        let class = self.this_class.and_then(|i| self.classes.get(i));
        class.map(|c| c.name.clone())
    }

    /// Whether a bare `name()` here calls a method the enclosing class
    /// declares with that many parameters: a member wins over any function
    /// but a local one.
    fn is_own_method(&self, name: &str, arguments: usize) -> bool {
        let class = self.this_class.and_then(|i| self.classes.get(i));
        !self.in_extension
            && class.is_some_and(|c| {
                !c.name.is_empty()
                    && c.arities.iter().any(|(method, fewest, most)| {
                        method == name && (*fewest..=*most).contains(&arguments)
                    })
            })
            && !self.locals.contains_key(name)
            && !self
                .symbols
                .iter()
                .any(|s| s.kind == SymbolKind::Function && s.parent.is_some() && s.name == name)
    }

    /// A callable reference is a `References` relation to the function it
    /// names. A `Type::name` reference is qualified by `Type`; a bound
    /// `value::name` has no known type, so it is a member name only.
    /// `Type::class` names no function.
    fn push_callable_reference(&mut self, node: Node, owner: SymbolId) {
        let mut cursor = node.walk();
        let parts: Vec<Node> = node.named_children(&mut cursor).collect();
        let Some((name_node, receiver)) = parts.split_last() else {
            return;
        };
        if !matches!(name_node.kind(), "identifier" | "simple_identifier") {
            return;
        }
        let name = text(*name_node, self.source).to_string();
        if name == "class" {
            // `Box::class` is a use of `Box`, not of a function.
            if let [receiver] = receiver {
                let class = text(*receiver, self.source).trim();
                if class.starts_with(|c: char| c.is_ascii_uppercase())
                    && class.chars().all(|c| c.is_alphanumeric() || c == '_')
                {
                    self.push_relation(
                        owner,
                        RelationKind::References,
                        class.to_string(),
                        location(*receiver),
                    );
                }
            }
            return;
        }
        let qualifier = receiver
            .first()
            .map(|r| text(*r, self.source).trim().to_string())
            .filter(|r| r.starts_with(|c: char| c.is_ascii_uppercase()));
        let has_receiver = !receiver.is_empty();
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::References, name, location(*name_node));
        if self.relations.len() > relation && has_receiver {
            self.relation_targets.push(RelationTarget {
                relation,
                qualifier,
                member: true,
                ..Default::default()
            });
        }
    }

    /// A file-level `val`/`var`: a `constant` when it is `const`, else a
    /// `variable`, with no parent; each name of `val (a, b) = …` is one.
    /// An extension property (`val Money.isPositive`) is a `field` of its
    /// receiver type, as an extension function is a method of it.
    /// `val f = { x: Int -> … }` or `val f = fun(…) { … }` outside a class
    /// body: the `Function` `f`, top-level like a top-level `fun`, or owned
    /// by the enclosing function in a body; the lambda's calls are its own.
    fn visit_named_lambda(&mut self, node: Node, owner: SymbolId, depth: u32) {
        let Some((name_node, lambda)) = named_lambda(node) else {
            return;
        };
        let top_level = node.parent().is_some_and(|p| p.kind() == "source_file");
        let parent = if top_level {
            None
        } else {
            self.symbols
                .iter()
                .find(|s| s.id == owner && s.kind != SymbolKind::Module)
                .map(|s| s.name.clone())
        };
        let id = self.push_symbol(
            text(name_node, self.source).to_string(),
            SymbolKind::Function,
            location(node),
            parent,
        );
        self.details
            .push(details::lambda_detail(node, lambda, id, self.source));
        // A lambda's parameters precede its body: the first leaf with a
        // parameter's name is that parameter.
        mct_tree_sitter::push_parameters(
            &mut self.symbols,
            &mut self.next_id,
            &self.details,
            &[lambda],
            self.source,
            id,
        );
        mct_tree_sitter::push_locals(
            &mut self.symbols,
            &mut self.next_id,
            lambda,
            self.source,
            &locals::GRAMMAR,
            id,
            &Default::default(),
        );
        self.push_annotations(node, id);
        let parts: Vec<Node> = node.children(&mut node.walk()).collect();
        for part in parts {
            if part.id() == lambda.id() {
                self.visit(part, id, None, depth + 1);
            } else {
                self.visit(part, owner, None, depth + 1);
            }
        }
    }

    fn push_file_properties(&mut self, node: Node) {
        let receiver = find_child(node, "user_type").map(|t| receiver_type_name(t, self.source));
        let is_const = find_child(node, "modifiers").is_some_and(|modifiers| {
            modifiers
                .named_children(&mut modifiers.walk())
                .any(|m| m.kind() == "property_modifier" && text(m, self.source) == "const")
        });
        let kind = match (&receiver, is_const) {
            (Some(_), _) => SymbolKind::Field,
            (None, true) => SymbolKind::Constant,
            (None, false) => SymbolKind::Variable,
        };
        let declarations: Vec<Node> = match find_child(node, "multi_variable_declaration") {
            Some(multi) => multi
                .named_children(&mut multi.walk())
                .filter(|d| d.kind() == "variable_declaration")
                .collect(),
            None => find_child(node, "variable_declaration")
                .into_iter()
                .collect(),
        };
        for name_node in declarations.iter().filter_map(|d| d.named_child(0)) {
            let id = self.push_symbol(
                text(name_node, self.source).to_string(),
                kind,
                location(node),
                receiver.clone(),
            );
            self.details
                .push(details::property_detail(node, id, self.source));
            self.push_annotations(node, id);
        }
    }

    /// Evidence for `receiver.method(…)` about to be pushed: the
    /// receiver's declared type; a capitalized name that is no local or
    /// property (an `object`, a companion, a type); or a member call when
    /// the receiver is a local, `it` or an expression of unproven type.
    /// `this.m()` is qualified by the enclosing class only when its body
    /// declares `m` (otherwise `m` may be inherited), and a lowercase name
    /// that is no local or property is left as it was.
    fn push_receiver(&mut self, receiver: Node, method: &str) {
        let this_class = self.this_class.and_then(|i| self.classes.get(i));
        let typed = |ty: Option<String>| {
            let member = ty.is_none();
            (ty, member)
        };
        let (qualifier, member) = match receiver.kind() {
            "this_expression" => match this_class {
                Some(class) if !self.in_extension && class.methods.contains(method) => {
                    (Some(class.name.clone()), false)
                }
                _ => return,
            },
            "super_expression" => return,
            "identifier" => {
                let name = text(receiver, self.source);
                match self
                    .locals
                    .get(name)
                    .or_else(|| this_class.and_then(|c| c.fields.get(name)))
                {
                    Some(ty) => typed(ty.clone()),
                    None if name == "it" => (None, true),
                    None if name.starts_with(char::is_uppercase) => (Some(name.to_string()), false),
                    None => return,
                }
            }
            "navigation_expression" => {
                let on_this = receiver
                    .named_child(0)
                    .is_some_and(|o| o.kind() == "this_expression");
                let field = last_identifier_child(receiver).map(|f| text(f, self.source));
                match (on_this, field, this_class) {
                    (true, Some(field), Some(class)) => {
                        typed(class.fields.get(field).cloned().flatten())
                    }
                    _ => (None, true),
                }
            }
            "call_expression" => typed(receivers::constructed(receiver, self.source)),
            // A literal's type is its syntax: `"x".trim()` is `String.trim`.
            "string_literal" | "multiline_string_literal" => (Some("String".to_string()), false),
            "character_literal" => (Some("Char".to_string()), false),
            // Plain decimal digits that fit an `Int`: a suffix (`5L`), a
            // radix prefix or a larger value is another type.
            "number_literal" => {
                let digits = text(receiver, self.source);
                if digits.len() <= 9 && digits.bytes().all(|b| b.is_ascii_digit()) {
                    (Some("Int".to_string()), false)
                } else {
                    (None, true)
                }
            }
            _ => (None, true),
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            qualifier,
            member,
            ..Default::default()
        });
    }

    /// `import a.render [as draw]`: a top-level function named by its
    /// package segment. The last segment must be lowercase (a function or
    /// property, not a type), the one before it a lowercase package segment,
    /// and the import no wildcard.
    fn note_function_import(&mut self, path: &str, alias: Option<&str>) {
        let segments: Vec<&str> = path
            .split('.')
            .map(|s| s.trim().trim_matches('`'))
            .collect();
        let [.., package, function] = segments.as_slice() else {
            return;
        };
        let lower = |s: &str| s.starts_with(|c: char| c.is_lowercase());
        if !lower(function) || !lower(package) || *function == "*" {
            return;
        }
        let bound = alias
            .unwrap_or(function)
            .trim()
            .trim_matches('`')
            .to_string();
        // Two imports binding one name prove neither.
        if self
            .function_imports
            .insert(bound.clone(), (function.to_string(), package.to_string()))
            .is_some()
        {
            self.function_imports
                .insert(bound, (String::new(), String::new()));
        }
    }

    fn finish(mut self) -> ParsedFile {
        // A bare call of an imported name reaches the function under that
        // package, unless the file declares the name itself.
        for (relation, bound) in std::mem::take(&mut self.import_calls) {
            let declared = self.symbols.iter().any(|s| s.name == bound);
            let Some((function, package)) = self.function_imports.get(&bound) else {
                continue;
            };
            if declared
                || function.is_empty()
                || self.relation_targets.iter().any(|t| t.relation == relation)
            {
                continue;
            }
            self.relation_targets.push(RelationTarget {
                relation,
                module: Some(package.clone()),
                ..Default::default()
            });
        }
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            entry_points: self.entry_points,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// `import a.b.Type [as T]` depends on the file declaring `Type`
    /// (Kotlin convention names it `Type.kt`): an `Imports` relation to that
    /// file's `Module` symbol, scoped to a path under the package segment
    /// `b`. A file that holds the type under another name is still reached
    /// through the plain name relation. Kotlin/JDK packages are external; a
    /// lowercase last segment (a top-level function) or a wildcard names no
    /// type and records nothing here.
    fn push_type_import(&mut self, owner: SymbolId, path: &str, loc: Location) {
        let segments: Vec<&str> = path
            .split('.')
            .map(|s| s.trim().trim_matches('`'))
            .collect();
        let Some(at) = segments
            .iter()
            .position(|s| s.starts_with(|c: char| c.is_ascii_uppercase()))
        else {
            return;
        };
        let external = matches!(segments.first(), Some(&"kotlin" | &"java" | &"javax"));
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, segments[at].to_string(), loc);
        self.relation_targets.push(RelationTarget {
            relation,
            module: at
                .checked_sub(1)
                .map(|i| segments[i].to_string())
                .filter(|m| !m.is_empty()),
            kind: Some(SymbolKind::Module),
            external,
            ..Default::default()
        });
    }
}

/// Whether `node` is the callee of a call, under its prefix operators or
/// in a misread `f<T>(x)`.
fn is_callee(node: Node) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "unary_expression" if unprefixed(parent) == node => {}
            "call_expression" => return parent.child(0) == Some(current),
            "binary_expression" | "infix_expression" => {
                if misread_generic_callee(parent) == Some(node) {
                    return true;
                }
                // Only the last operand can end with the callee, and only
                // the first is followed by `< T >`.
                let ends = parent.end_byte() == node.end_byte();
                let opens = parent.child(0) == Some(current);
                if !ends && !opens {
                    return false;
                }
            }
            _ => return false,
        }
        current = parent;
    }
    false
}

/// Whether an `identifier` is an expression, not the name of what declares,
/// imports, labels or passes it, nor a part its parent's own visit reads.
fn is_value(identifier: Node) -> bool {
    let Some(parent) = identifier.parent() else {
        return false;
    };
    // The receiver of `!Obj.f()`, which the navigation's own visit reads.
    let mut outer = parent;
    while outer.kind() == "unary_expression" && unprefixed(outer) == identifier {
        match outer.parent() {
            Some(next) if next.kind() == "navigation_expression" => return false,
            Some(next) => outer = next,
            None => break,
        }
    }
    match parent.kind() {
        "value_argument" => identifier.next_sibling().is_none_or(|n| n.kind() != "="),
        "call_expression" | "binary_expression" | "unary_expression" => !is_callee(identifier),
        "infix_expression" => parent.named_child(1) != Some(identifier),
        "user_type"
        | "qualified_identifier"
        | "import"
        | "package_header"
        | "navigation_expression"
        | "callable_reference"
        | "function_declaration"
        | "class_declaration"
        | "object_declaration"
        | "companion_object"
        | "enum_entry"
        | "variable_declaration"
        | "parameter"
        | "class_parameter"
        | "type_parameter"
        | "type_constraint"
        | "catch_block"
        | "label"
        | "setter" => false,
        _ => true,
    }
}

/// The core types every file uses (`String`, `Int`…). A repository does not
/// declare them, so a relation to one only adds rows: they are not recorded.
const CORE_TYPES: [&str; 14] = [
    "String", "Int", "Long", "Short", "Byte", "Char", "Boolean", "Double", "Float", "Unit", "Any",
    "Nothing", "Number", "Array",
];

/// The name and value of `val f = { … }` / `val f = fun(…) { … }`: one
/// plain name (no destructuring, no extension receiver, no delegate)
/// initialized with exactly a lambda or an anonymous function.
pub(crate) fn named_lambda(node: Node) -> Option<(Node, Node)> {
    let children: Vec<Node> = node.children(&mut node.walk()).collect();
    if children.iter().any(|c| {
        matches!(
            c.kind(),
            "multi_variable_declaration" | "property_delegate" | "user_type"
        )
    }) {
        return None;
    }
    let name = children
        .iter()
        .find(|c| c.kind() == "variable_declaration")
        .and_then(|d| d.named_child(0))?;
    let equals = children.iter().position(|c| c.kind() == "=")?;
    let value = children[equals + 1..].iter().find(|c| c.is_named())?;
    matches!(value.kind(), "lambda_literal" | "anonymous_function").then_some((name, *value))
}
