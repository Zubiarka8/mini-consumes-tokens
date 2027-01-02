//! Which bare words are locals. Ruby reads `total` as a local once an
//! assignment, a parameter or a pattern has bound it earlier in the text of
//! the same scope, and as a call to `self.total` otherwise. `def`, `class`,
//! `module` and the file start from nothing; a block or lambda also sees the
//! names around it.

use std::collections::HashSet;

use mct_core::MAX_TRAVERSAL_DEPTH;
use tree_sitter::Node;

/// The scopes open at one point of the walk, innermost last.
pub(crate) struct Scopes<'a>(Vec<Scope<'a>>);

#[derive(Default)]
struct Scope<'a> {
    names: HashSet<&'a str>,
    /// A block or lambda written without parameters: `it` and `_1` are its.
    implicit: bool,
}

impl<'a> Scopes<'a> {
    pub(crate) fn new() -> Self {
        Self(vec![Scope::default()])
    }

    /// Opens a block or lambda; `parameters` when it declares a list, even an
    /// empty one.
    pub(crate) fn enter(&mut self, parameters: bool) {
        self.0.push(Scope {
            implicit: !parameters,
            ..Scope::default()
        });
    }

    pub(crate) fn leave(&mut self) {
        self.0.pop();
    }

    pub(crate) fn bind(&mut self, name: &'a str) {
        if let Some(scope) = self.0.last_mut() {
            scope.names.insert(name);
        }
    }

    pub(crate) fn binds(&self, name: &str) -> bool {
        self.0.iter().any(|scope| scope.names.contains(name)) || self.is_implicit(name)
    }

    /// `it` and `_1` to `_9` belong to the innermost block, if it declares no
    /// parameters; anywhere else they are ordinary names.
    fn is_implicit(&self, name: &str) -> bool {
        self.0.last().is_some_and(|scope| scope.implicit)
            && (name == "it" || matches!(name.as_bytes(), [b'_', b'1'..=b'9']))
    }
}

/// The name nodes an assignment target, a parameter list or a pattern binds:
/// `x`, each name of `a, (b, *c)`, `k:` of `{k:}`, `n` of `Integer => n`.
pub(crate) fn bound_names<'t>(node: Node<'t>, out: &mut Vec<Node<'t>>) {
    collect(node, out, 0);
}

fn collect<'t>(node: Node<'t>, out: &mut Vec<Node<'t>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match node.kind() {
        "identifier" => out.push(node),
        "optional_parameter"
        | "keyword_parameter"
        | "splat_parameter"
        | "hash_splat_parameter"
        | "block_parameter" => out.extend(node.child_by_field_name("name")),
        "keyword_pattern" => match node.child_by_field_name("value") {
            Some(value) => collect(value, out, depth + 1),
            None => out.extend(
                node.child_by_field_name("key")
                    .filter(|key| key.kind() == "hash_key_symbol"),
            ),
        },
        "left_assignment_list"
        | "destructured_left_assignment"
        | "rest_assignment"
        | "exception_variable"
        | "method_parameters"
        | "lambda_parameters"
        | "block_parameters"
        | "destructured_parameter"
        | "array_pattern"
        | "find_pattern"
        | "hash_pattern"
        | "as_pattern"
        | "alternative_pattern"
        | "parenthesized_pattern" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect(child, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// The groups `(?<name>…)` and `(?'name'…)` of a regex literal, delimiters
/// and flags included: `/…/ =~ text` binds them. An escape, a character class
/// and a comment hold no group.
pub(crate) fn named_groups(regex: &str) -> Vec<&str> {
    let flags = regex.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let extended = regex[flags.len()..].contains('x');
    let bytes = regex.as_bytes();
    let (mut names, mut class, mut at) = (Vec::new(), 0u32, 0);
    while at < flags.len() {
        let rest = &bytes[at..];
        match rest[0] {
            b'\\' => at += 1,
            b'[' => class += 1,
            b']' => class = class.saturating_sub(1),
            _ if class > 0 => {}
            b'#' if extended => at += until(rest, b'\n'),
            b'(' if rest.starts_with(b"(?#") => {
                // `\)` does not end the comment.
                while at < flags.len() && bytes[at] != b')' {
                    at += 1 + usize::from(bytes[at] == b'\\');
                }
            }
            b'(' if rest.starts_with(b"(?<") || rest.starts_with(b"(?'") => {
                let close = if rest[2] == b'<' { b'>' } else { b'\'' };
                let name = regex.get(at + 3..at + 3 + until(&rest[3..], close));
                names.extend(name.filter(|name| is_local_name(name)));
            }
            _ => {}
        }
        at += 1;
    }
    names
}

/// How many bytes come before `end`, or all of them.
fn until(bytes: &[u8], end: u8) -> usize {
    bytes.iter().position(|b| *b == end).unwrap_or(bytes.len())
}

/// `(?<Year>…)` is a group, but no local can have its name.
fn is_local_name(name: &str) -> bool {
    name.starts_with(|c: char| c == '_' || (c.is_alphabetic() && !c.is_uppercase()))
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}
