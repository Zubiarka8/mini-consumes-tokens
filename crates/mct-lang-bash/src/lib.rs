//! `LanguageParser` implementation for Bash/POSIX shell scripts, via
//! `tree-sitter-bash`.
//!
//! Node/field names below (`function_definition`, `command`, `command_name`,
//! `variable_assignment`, `declaration_command`, etc.) come from inspecting
//! `tree-sitter-bash` 0.25's actual parse trees (`tree_sitter::Node::to_sexp`),
//! not from grammar docs.
//!
//! Deliberate scope, matching what static AST analysis of a shell script can
//! actually know without executing it:
//! - Every `command` invocation is recorded as a `Calls` relation to its
//!   literal command name, whether that command turns out to be a function
//!   defined elsewhere in the repo (resolved downstream by `mct-index`) or
//!   an external program (`grep`, `curl`, ...) — same "unresolved external
//!   name" precedent every other language plugin in this workspace follows.
//! - `source file` / `. file` become `Imports` when the argument is a
//!   literal path (optionally containing an unexpanded `$VAR` reference,
//!   recorded as written) — a fully computed path (`source "$(find_lib)"`)
//!   has nothing static to record.
//! - Only *top-level* variable assignments become `Variable` symbols,
//!   including ones wrapped in `export`/`readonly`/`local`/`declare`
//!   (`declaration_command`) — a variable assigned inside a function body is
//!   almost always function-local scratch state and would just add noise.
//! - A command invoked through a variable or substitution (`$CMD arg`) has
//!   no static name to record and is silently skipped, same as an
//!   unresolvable callee in `mct-lang-go`/`mct-lang-js-ts`.

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolDetail, SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{first_error, location};
use tree_sitter::{Node, Parser};

mod details;
mod http_routes;
mod literals;
mod locals;
mod tokens;

pub use tokens::BashTokenSource;

pub struct BashParser;

impl LanguageParser for BashParser {
    fn language_id(&self) -> &'static str {
        "bash"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["sh", "bash"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_bash::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_bash::LANGUAGE.into())
            .expect("tree-sitter-bash grammar is statically valid");

        let mut tree = parser
            .parse(&file.contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

        // tree-sitter-bash 0.25 reads `coproc [NAME] { …; }` as one plain
        // command whose `;` and `}` close the enclosing block, with no error
        // node (issue #79). Reparse with `coproc [NAME]` blanked: the body is
        // then a brace group, at the same byte offsets.
        if let Some(contents) = coproc_parse_buffer(tree.root_node(), &file.contents) {
            if let Some(reparsed) = parser.parse(&contents, None) {
                tree = reparsed;
            }
        }

        // Other valid syntax the grammar rejects. Each pass reparses a
        // same-width copy; a later gap can only surface after an earlier one.
        let mut buffer = file.contents.clone();
        for _ in 0..GRAMMAR_GAP_PASSES {
            if !tree.root_node().has_error() {
                break;
            }
            let Some(repaired) = grammar_gap_buffer(tree.root_node(), &buffer) else {
                break;
            };
            buffer = repaired;
            match parser.parse(&buffer, None) {
                Some(reparsed) => tree = reparsed,
                None => break,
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
        let mut walker = Walker::new(&file.contents, &file.relative_path);
        let mut module_location = location(root);
        // The root node of a file ending in a newline ends at column 0 of
        // the (empty) line after the last one; the file's last line is the
        // one before that.
        let end = root.end_position();
        if end.column == 0 && end.row > 0 {
            module_location.end_line = Some(end.row as u32);
        }
        let module_id = walker.push_symbol(
            module_name.clone(),
            SymbolKind::Module,
            module_location,
            None,
        );
        walker.visit_children(root, module_id, &module_name, module_id, 0);
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
    }
}

const GRAMMAR_GAP_PASSES: usize = 4;

/// `source` with the constructs tree-sitter-bash 0.25 rejects rewritten at the
/// same byte offsets, or `None` when nothing matches. The reparsed tree must
/// still pass the normal syntax check.
fn grammar_gap_buffer(root: Node, source: &str) -> Option<String> {
    let mut bytes = source.as_bytes().to_vec();
    mask_alternative_semicolons(&mut bytes);
    mask_assignment_redirects(&mut bytes);
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth >= MAX_TRAVERSAL_DEPTH {
            continue;
        }
        repair_node(node, &mut bytes);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() || child.kind() == "test_command" {
                pending.push((child, depth + 1));
            }
        }
    }
    (bytes != source.as_bytes())
        .then(|| String::from_utf8(bytes).ok())
        .flatten()
}

fn repair_node(node: Node, bytes: &mut [u8]) {
    let start = node.start_byte();
    let mut cursor = node.walk();
    match node.kind() {
        // `${name:$offset:$length}`: the bare names mean the same.
        "expansion" if node.children(&mut cursor).any(|child| child.is_missing()) => {
            let mut i = start;
            while let Some(&byte) = bytes.get(i) {
                if byte == b'}' || byte == b'\n' {
                    break;
                }
                let name = bytes.get(i + 2).is_some_and(u8::is_ascii_alphabetic);
                if byte == b':' && bytes.get(i + 1) == Some(&b'$') && name {
                    bytes[i + 1] = b' ';
                }
                i += 1;
            }
        }
        // `[[ $a = -* && … ]]`: `==` is the same operator and does parse.
        "test_command" if bytes.get(start..start + 2) == Some(b"[[".as_slice()) => {
            let broken = node
                .parent()
                .is_some_and(|parent| parent.has_error() && parent.kind() != "program")
                || node.has_error();
            if broken {
                let mut i = start;
                while let Some(window) = bytes.get_mut(i..i + 3) {
                    if window[0] == b'\n' {
                        break;
                    }
                    if window == b" = " {
                        window.copy_from_slice(b"== ");
                    }
                    i += 1;
                }
            }
        }
        // `( … ) <<< word`: a plain `<` redirect keeps the same shape.
        _ if node.is_error()
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == "redirected_statement") =>
        {
            let has_word = bytes
                .get(start + 3..)
                .and_then(|rest| rest.iter().find(|&&byte| byte != b' ' && byte != b'\t'))
                .is_some_and(|byte| !b"\r\n;&|<>()#".contains(byte));
            if let Some(operator) = bytes.get_mut(start..start + 3) {
                if operator == b"<<<" && has_word {
                    operator.copy_from_slice(b"  <");
                }
            }
        }
        _ => {}
    }
}

/// Blanks the redirect in a line reading `NAME=value 2>target`, optionally
/// followed by `||`, `&&` or `;`: the grammar demands a command after it.
fn mask_assignment_redirects(bytes: &mut [u8]) {
    for line in bytes.split_mut(|&byte| byte == b'\n') {
        let Ok(text) = std::str::from_utf8(line) else {
            continue;
        };
        let mut words = text.split_ascii_whitespace();
        let (Some(assignment), Some(redirect)) = (words.next(), words.next()) else {
            continue;
        };
        let operator = redirect.trim_start_matches(|c: char| c.is_ascii_digit());
        let Some(attached) = [">>", ">&", ">|", ">"]
            .iter()
            .find_map(|prefix| operator.strip_prefix(prefix))
        else {
            continue;
        };
        if !assignment.contains('=') || assignment.contains("$(") {
            continue;
        }
        let target = attached.is_empty().then(|| words.next()).flatten();
        // Without a real target the line is a syntax error and must stay one.
        let last = target.unwrap_or(redirect);
        let word = target.unwrap_or(attached);
        let unterminated = word.strip_suffix(';').unwrap_or(word);
        if !is_plain_word(unterminated) {
            continue;
        }
        if !matches!(words.next(), None | Some("||" | "&&" | ";")) {
            continue;
        }
        let start = redirect.as_ptr() as usize - text.as_ptr() as usize;
        let end = last.as_ptr() as usize - text.as_ptr() as usize + last.len()
            - (word.len() - unterminated.len());
        if let Some(range) = line.get_mut(start..end) {
            range.fill(b' ');
        }
    }
}

/// A word, optionally quoted as a whole, that needs no further parsing.
fn is_plain_word(word: &str) -> bool {
    let inner = ['"', '\'']
        .iter()
        .find_map(|&quote| word.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(word);
    !inner.is_empty()
        && !inner.starts_with('#')
        && inner
            .chars()
            .all(|c| c.is_alphanumeric() || "/._-~$+:=,%@*?#{}".contains(c))
        && inner.matches('{').count() == inner.matches('}').count()
}

/// A `;` is literal inside `${name:+word}`, but the grammar ends the command
/// there. Stops at a command substitution, whose `;` separates commands.
fn mask_alternative_semicolons(bytes: &mut [u8]) {
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i..].starts_with(b":+") {
            i += 1;
            continue;
        }
        let mut braces = 0usize;
        i += 2;
        while let Some(&byte) = bytes.get(i) {
            match byte {
                b'\n' | b'`' => break,
                b'(' if bytes[i - 1] == b'$' => break,
                b'{' => braces += 1,
                b'}' if braces == 0 => break,
                b'}' => braces -= 1,
                b';' => bytes[i] = b'_',
                _ => {}
            }
            i += 1;
        }
    }
}

/// `source` with every misparsed brace coprocess's `coproc [NAME]` prefix
/// replaced by spaces, or `None` when there is none. A misparsed one is a
/// `command` named `coproc` whose first argument, or second after a name,
/// is the word `{`. Only bytes inside that command change, so every node of
/// the reparsed tree keeps its offsets and its text in `source`.
fn coproc_parse_buffer(root: Node, source: &str) -> Option<String> {
    let mut bytes = source.as_bytes().to_vec();
    let mut changed = false;
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth >= MAX_TRAVERSAL_DEPTH {
            continue;
        }
        if node.kind() == "command" {
            if let Some(brace) = coproc_brace(node, source) {
                for byte in &mut bytes[node.start_byte()..brace.start_byte()] {
                    if !byte.is_ascii_whitespace() {
                        *byte = b' ';
                        changed = true;
                    }
                }
            }
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            pending.push((child, depth + 1));
        }
    }
    changed.then(|| String::from_utf8(bytes).ok()).flatten()
}

/// The `{` word that opens a misparsed brace coprocess's body in `command`.
fn coproc_brace<'t>(command: Node<'t>, source: &str) -> Option<Node<'t>> {
    let name = command.child_by_field_name("name")?;
    if text(name, source) != "coproc" {
        return None;
    }
    let mut cursor = command.walk();
    let mut args = command
        .children_by_field_name("argument", &mut cursor)
        .filter(|arg| arg.start_byte() > name.end_byte());
    let first = args.next()?;
    let is_brace = |n: Node| n.kind() == "word" && text(n, source) == "{";
    if is_brace(first) {
        return Some(first);
    }
    let named = first.kind() == "word"
        && text(first, source)
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    args.next().filter(|second| named && is_brace(*second))
}

/// Bash builtins a call can name (`source`/`.` are imports, not calls).
const BUILTINS: &[&str] = &[
    ":",
    "alias",
    "bg",
    "bind",
    "break",
    "builtin",
    "caller",
    "cd",
    "command",
    "compgen",
    "complete",
    "continue",
    "declare",
    "dirs",
    "disown",
    "echo",
    "enable",
    "eval",
    "exec",
    "exit",
    "export",
    "false",
    "fc",
    "fg",
    "getopts",
    "hash",
    "help",
    "history",
    "jobs",
    "kill",
    "let",
    "local",
    "logout",
    "mapfile",
    "popd",
    "printf",
    "pushd",
    "pwd",
    "read",
    "readarray",
    "readonly",
    "return",
    "set",
    "shift",
    "shopt",
    "suspend",
    "test",
    "times",
    "trap",
    "true",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "wait",
];

fn module_name_for(relative_path: &str) -> String {
    mct_tree_sitter::module_name(relative_path, &[".bash", ".sh"])
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

#[derive(Default)]
struct Walker<'a> {
    source: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    details: Vec<SymbolDetail>,
    /// This file's repository-relative path, the base of relative sources.
    path: &'a str,
    next_id: SymbolId,
    /// Relations that call a shell builtin by name, decided in `finish`
    /// once every function the file defines is known.
    builtin_calls: Vec<usize>,
    /// HTTP endpoints this script calls with `curl` (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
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

    fn push_relation(
        &mut self,
        from: SymbolId,
        kind: RelationKind,
        to_name: String,
        loc: Location,
    ) {
        mct_tree_sitter::push_relation(&mut self.relations, from, kind, to_name, loc);
    }

    /// `owner` is the innermost enclosing function (calls/imports attach to
    /// it); `scope_name` is that function's name, or the file's module name
    /// at top level, used as `parent` for symbols declared directly here;
    /// `module_id` is this file's own module symbol id, used to tell
    /// top-level statements apart from ones nested inside a function body.
    fn visit_children(
        &mut self,
        node: Node,
        owner: SymbolId,
        scope_name: &str,
        module_id: SymbolId,
        depth: u32,
    ) {
        mct_tree_sitter::for_each_child(node, |child| {
            self.visit(child, owner, scope_name, module_id, depth + 1);
        });
    }

    fn visit(
        &mut self,
        node: Node,
        owner: SymbolId,
        scope_name: &str,
        module_id: SymbolId,
        depth: u32,
    ) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            // Covers both `function foo() { ... }` and `foo() { ... }` —
            // same node kind either way, `name`/`body` fields don't depend
            // on which form was used.
            "function_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                if name.is_empty() {
                    return;
                }
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Function,
                    location(node),
                    Some(scope_name.to_string()),
                );
                self.details
                    .push(details::function_detail(node, id, self.source));
                if let Some(body) = node.child_by_field_name("body") {
                    mct_tree_sitter::push_locals(
                        &mut self.symbols,
                        &mut self.next_id,
                        body,
                        self.source,
                        &locals::GRAMMAR,
                        id,
                        &Default::default(),
                    );
                    self.visit_children(body, id, &name, module_id, depth + 1);
                }
            }
            // Bare `FOO=bar`, or one wrapped in `declaration_command` for
            // `export`/`readonly`/`local`/`declare`/`typeset` — the wrapper
            // itself isn't matched here, it just falls through to the
            // default arm below and recurses straight into this node.
            "variable_assignment" => {
                if owner == module_id {
                    if let Some(name_node) = node.child_by_field_name("name") {
                        let name = text(name_node, self.source).to_string();
                        let kind = if details::is_readonly_assignment(node, self.source) {
                            SymbolKind::Constant
                        } else {
                            SymbolKind::Variable
                        };
                        let id = self.push_symbol(
                            name,
                            kind,
                            location(node),
                            Some(scope_name.to_string()),
                        );
                        self.details
                            .push(details::variable_detail(node, id, self.source));
                    }
                }
                if let Some(value) = node.child_by_field_name("value") {
                    self.visit(value, owner, scope_name, module_id, depth + 1);
                }
            }
            "command" => {
                if let Some(name_field) = node.child_by_field_name("name") {
                    if let Some(word_node) = literal_word_child(name_field) {
                        let cmd_text = text(word_node, self.source);
                        if cmd_text == "curl" {
                            self.join_points.extend(http_routes::curl_use(
                                node,
                                owner,
                                self.source,
                            ));
                        }
                        if cmd_text == "wget" {
                            self.join_points.extend(http_routes::wget_use(
                                node,
                                owner,
                                self.source,
                            ));
                        }
                        match cmd_text {
                            "source" | "." => {
                                if let Some(path) = first_argument_text(node, self.source) {
                                    self.push_source_target(owner, &path, location(node));
                                    self.push_relation(
                                        owner,
                                        RelationKind::Imports,
                                        path,
                                        location(node),
                                    );
                                }
                            }
                            _ => {
                                if BUILTINS.contains(&cmd_text) {
                                    self.builtin_calls.push(self.relations.len());
                                }
                                self.push_relation(
                                    owner,
                                    RelationKind::Calls,
                                    cmd_text.to_string(),
                                    location(word_node),
                                );
                                // `trap handler SIGNAL` runs `handler` when
                                // the signal arrives.
                                if cmd_text == "trap" {
                                    if let Some(handler) = trap_handler(node, self.source) {
                                        self.push_relation(
                                            owner,
                                            RelationKind::Calls,
                                            handler,
                                            location(node),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                // Arguments can hide a command substitution (`$(...)` or
                // `` `...` ``) containing further commands/calls — recurse
                // into everything so those are still picked up. A prefix
                // assignment (`LC_ALL=C sort`) only sets that one command's
                // environment, so it is not a script-level variable: walk
                // its value, but don't record it as a symbol.
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "variable_assignment" {
                        if let Some(value) = child.child_by_field_name("value") {
                            self.visit(value, owner, scope_name, module_id, depth + 2);
                        }
                    } else {
                        self.visit(child, owner, scope_name, module_id, depth + 1);
                    }
                }
            }
            _ => self.visit_children(node, owner, scope_name, module_id, depth + 1),
        }
    }

    fn finish(mut self) -> ParsedFile {
        // A call of a builtin the file does not redefine as a function can
        // only reach the shell's own, never another script's function.
        for relation in std::mem::take(&mut self.builtin_calls) {
            let name = &self.relations[relation].to_name;
            let redefined = self
                .symbols
                .iter()
                .any(|s| s.kind == SymbolKind::Function && &s.name == name);
            if !redefined {
                self.relation_targets.push(RelationTarget {
                    relation,
                    external: true,
                    ..Default::default()
                });
            }
        }
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// `source dir/x.sh` depends on the file `x.sh`: an `Imports` relation
    /// to its `Module` symbol (see [`source_target`] for what is proven).
    fn push_source_target(&mut self, owner: SymbolId, spec: &str, loc: Location) {
        let Some((name, target)) = source_target(self.path, spec) else {
            return;
        };
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name, loc);
        self.relation_targets
            .push(RelationTarget { relation, ..target });
    }
}

/// A `command`'s `name` field is a `command_name` node wrapping either a
/// literal `word` (a real command/function name) or something dynamic (a
/// variable expansion, string, etc.) — only the former has a static name
/// worth recording.
fn literal_word_child(command_name_node: Node) -> Option<Node> {
    let mut cursor = command_name_node.walk();
    let child = command_name_node.named_children(&mut cursor).next()?;
    if child.kind() == "word" {
        Some(child)
    } else {
        None
    }
}

/// The literal text of a `command`'s first `argument` field, quotes
/// trimmed — used for `source`/`.`'s target path.
/// The function a `trap` names as its handler: its first argument when that
/// is a single plain word (`trap cleanup EXIT`, `trap 'on_err' ERR`). A
/// command string with arguments, `-`, an empty handler, an option
/// (`-p`, `-l`) or an expansion names no function.
fn trap_handler(command_node: Node, source: &str) -> Option<String> {
    let handler = first_argument_text(command_node, source)?;
    let mut chars = handler.chars();
    let starts_like_a_name = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    (starts_like_a_name && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')))
        .then_some(handler)
}

/// Expressions that evaluate to the sourcing script's own directory.
const SCRIPT_DIR_PREFIXES: [&str; 7] = [
    "$(dirname \"$0\")",
    "$(dirname $0)",
    "$(dirname \"${BASH_SOURCE[0]}\")",
    "$(dirname ${BASH_SOURCE[0]})",
    "${BASH_SOURCE[0]%/*}",
    "${BASH_SOURCE%/*}",
    "${0%/*}",
];

/// The relation name and evidence for `source SPEC` written in `from_file`,
/// or `None` when the file name proves nothing (not a `.sh`/`.bash` name, or
/// a computed one).
///
/// - A literal relative path, or one after a script-directory idiom
///   (`$(dirname "$0")/lib.sh`), is pinned to the exact file, read against the
///   sourcing script's directory (a plain relative `source` is really
///   resolved against the working directory and `PATH`; a mismatch leaves it
///   unresolved).
/// - A path through any other variable (`$LIB_DIR/log.sh`) has no proven
///   repository target and remains unresolved.
/// - An absolute or `~` path proves nothing about the repository.
fn source_target(from_file: &str, spec: &str) -> Option<(String, RelationTarget)> {
    let spec = spec.trim();
    let file = spec.rsplit('/').next().unwrap_or(spec);
    let stem = file
        .strip_suffix(".bash")
        .or_else(|| file.strip_suffix(".sh"))?;
    if stem.is_empty() || file.contains(['$', '`', '*', '{', '(', ' ']) {
        return None;
    }
    let module_kind = Some(SymbolKind::Module);
    let script_relative = SCRIPT_DIR_PREFIXES
        .iter()
        .find_map(|prefix| spec.strip_prefix(prefix))
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!(".{rest}"));
    let literal = !spec.contains(['$', '`', '*', '{', '(', '~']) && !spec.starts_with('/');
    let relative = script_relative.or_else(|| {
        literal.then(|| {
            if spec.starts_with("./") || spec.starts_with("../") {
                spec.to_string()
            } else {
                format!("./{spec}")
            }
        })
    });
    let resolved = mct_core::resolve_reference_path(from_file, &relative?)?;
    Some((
        stem.to_string(),
        RelationTarget {
            path: Some(resolved),
            kind: module_kind,
            ..Default::default()
        },
    ))
}

fn first_argument_text(command_node: Node, source: &str) -> Option<String> {
    let arg = command_node.child_by_field_name("argument")?;
    let trimmed = text(arg, source).trim_matches(|c| c == '"' || c == '\'');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
