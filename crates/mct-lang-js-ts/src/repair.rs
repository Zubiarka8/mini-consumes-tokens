//! Masks valid syntax the pinned grammars cannot read.
//!
//! `tree-sitter-typescript` 0.23.2 and `tree-sitter-javascript` 0.25.0 reject
//! a whole file for a few valid constructs: an import type inside another
//! type (`import('x').T[]`), `export type *`, `<const T>`, a member named
//! `abstract`, a bare `&` in JSX text and the others listed in [`mask`]. A
//! file with a syntax error is parsed once more with those spots replaced by
//! the same number of bytes the grammar accepts. Only the tree comes from
//! the mask: offsets are equal, so every name, type and line is read from
//! the source itself.
//!
//! A mask must not turn an error into valid code (`1 &| 2` into `1 || 2`), so
//! one counts only where its construct is legal: [`Mask::landed`] reads that
//! from the masked tree. Elsewhere the source is put back and the grammar
//! decides. A file that still has an error stays rejected.

use tree_sitter::{Language, Node, Parser, Tree};

/// Names that are also TypeScript type keywords, which the grammar rejects as
/// a member or a tuple label in some positions.
const KEYWORD_NAMES: [&[u8]; 9] = [
    b"abstract",
    b"symbol",
    b"string",
    b"number",
    b"boolean",
    b"object",
    b"any",
    b"unknown",
    b"never",
];

pub(crate) fn parse(language: &Language, source: &[u8]) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    parser.parse(source, None)
}

/// The mask of `source` and its tree, when `tree` has an error and the
/// masked text has none.
pub(crate) fn repaired(language: &Language, source: &str, tree: &Tree) -> Option<(Vec<u8>, Tree)> {
    let source = source.as_bytes();
    let (mut out, masks) = mask(language, source, tree.root_node());
    if masks.is_empty() {
        return None;
    }
    let mut tree = parse(language, &out).filter(|t| !t.root_node().has_error())?;
    let (landed, lost): (Vec<Mask>, Vec<Mask>) = masks
        .into_iter()
        .partition(|m| m.landed(tree.root_node(), &out));
    if !lost.is_empty() {
        for m in lost {
            out[m.from..m.to].copy_from_slice(&source[m.from..m.to]);
        }
        tree = parse(language, &out).filter(|t| !t.root_node().has_error())?;
        // What was put back can change how the rest is read.
        if !landed.iter().all(|m| m.landed(tree.root_node(), &out)) {
            return None;
        }
    }
    Some((out, tree))
}

/// `source` with every construct below masked, and the masks.
fn mask(language: &Language, source: &[u8], root: Node) -> (Vec<u8>, Vec<Mask>) {
    let mut out = source.to_vec();
    let mut masks = Vec::new();
    let mut at = 0;
    while at < source.len() {
        if source[at] == b'&' {
            // JSX text: `Look & feel`, `make && test`. `|` is text there, and
            // where `&` is an operator `|` is one too, so the tree still
            // tells the two apart.
            let end = at + run(&source[at..], |b| b == b'&');
            if byte(source, end) != b'=' && !is_entity(&source[end..]) {
                out[at..end].fill(b'|');
                masks.push(Mask {
                    from: at,
                    to: end,
                    construct: Construct::Text,
                });
            }
            at = end;
            continue;
        }
        let len = run(&source[at..], is_name);
        if len == 0 {
            at += 1;
            continue;
        }
        let end = at + len;
        if let Some((to, construct)) = word(language, source, &out, at, end) {
            if !in_literal(root, at) {
                construct.fill(&mut out[at..to]);
                masks.push(Mask {
                    from: at,
                    to,
                    construct,
                });
            }
        }
        at = end;
    }
    (out, masks)
}

struct Mask {
    from: usize,
    to: usize,
    construct: Construct,
}

#[derive(Clone, Copy)]
enum Construct {
    /// `&` in JSX text.
    Text,
    /// `import('x')` in a type.
    ImportType,
    /// `type` in `export type *`.
    ExportType,
    /// `with { … }` after a module specifier.
    Attributes,
    /// `const`, `in` or `out` before a type parameter.
    TypeParameterModifier,
    /// `accessor` before a class field.
    Accessor,
    /// A type keyword naming an operand.
    Operand,
    /// A type keyword naming a member, a label or a parameter.
    Name,
}

impl Construct {
    /// Overwrites `range`: with a name, with `|` or with spaces.
    fn fill(self, range: &mut [u8]) {
        for (i, b) in range.iter_mut().enumerate() {
            *b = match self {
                Construct::Text => b'|',
                Construct::ImportType | Construct::Operand | Construct::Name if i == 0 => b'i',
                Construct::ImportType | Construct::Operand | Construct::Name => b'_',
                _ if matches!(*b, b'\n' | b'\r') => *b,
                _ => b' ',
            };
        }
    }
}

impl Mask {
    /// Whether the tree `root` of the masked text `out` has this mask where
    /// its construct is legal.
    fn landed(&self, root: Node, out: &[u8]) -> bool {
        let node = |at: usize| root.descendant_for_byte_range(at, at + 1);
        let parent_kind = |at: usize| node(at)?.parent().map(|p| p.kind());
        // A blank mask is judged by what follows it.
        let next = skip_space(out, self.to);
        match self.construct {
            Construct::Text => in_literal(root, self.from),
            Construct::ImportType => node(self.from).is_some_and(is_type_qualifier),
            Construct::ExportType => {
                let mut up = node(next);
                while let Some(n) = up.filter(|n| n.kind() != "export_statement") {
                    up = n.parent();
                }
                up.is_some()
            }
            Construct::Attributes => {
                let before = out[..self.from].trim_ascii_end().len();
                let mut specifier = before.checked_sub(1).and_then(node);
                while let Some(n) = specifier.filter(|n| n.kind() != "string") {
                    specifier = n.parent();
                }
                specifier
                    .and_then(|n| n.parent())
                    .is_some_and(|p| matches!(p.kind(), "export_statement" | "import_statement"))
            }
            Construct::TypeParameterModifier => parent_kind(next) == Some("type_parameter"),
            Construct::Accessor => matches!(
                parent_kind(next),
                Some("public_field_definition" | "field_definition")
            ),
            Construct::Operand => matches!(
                parent_kind(self.from),
                Some("member_expression" | "binary_expression")
            ),
            Construct::Name => node(self.from).is_some_and(|n| n.kind() != "type_identifier"),
        }
    }
}

/// Whether `name` starts a qualified type name (`name.T`) or the operand of a
/// type's `typeof`.
fn is_type_qualifier(name: Node) -> bool {
    let mut up = name.parent();
    while let Some(n) = up {
        match n.kind() {
            "nested_type_identifier" | "type_query" => return true,
            "nested_identifier" | "member_expression" => up = n.parent(),
            _ => return false,
        }
    }
    false
}

/// Whether `object`, the braces of import attributes, is well formed.
fn is_object(language: &Language, object: &[u8]) -> bool {
    let expression = [b"(", object, b")"].concat();
    parse(language, &expression).is_some_and(|t| !t.root_node().has_error())
}

/// What to mask for the word at `at..end`: the end of the masked range and
/// the construct. `out` holds the words before it already masked.
fn word(
    language: &Language,
    source: &[u8],
    out: &[u8],
    at: usize,
    end: usize,
) -> Option<(usize, Construct)> {
    let before = out[..at].trim_ascii_end();
    let previous = before.last().copied().unwrap_or(b'\n');
    let next = skip_space(source, end);
    let next_byte = byte(source, next);
    // A modifier is one only on the line of what it modifies.
    let spaced = next > end && !source[end..next].contains(&b'\n');
    match &source[at..end] {
        // `import('x').T[]`, `typeof import('x')`; `import('x').then(…)` is
        // an expression the grammar reads.
        b"import" if next_byte == b'(' && previous != b'.' => {
            let close = import_end(language, source, next)?;
            let (members, after) = member_chain(source, close);
            let in_type = last_word(before) == b"typeof" || (members && after != b'(');
            // `import('x')a` would become one name.
            (in_type && !is_name(byte(source, close))).then_some((close, Construct::ImportType))
        }
        // `export type * from './x'`.
        b"type" if next_byte == b'*' && last_word(before) == b"export" => {
            Some((end, Construct::ExportType))
        }
        // `export { a } from './a' with { type: 'json' }`.
        b"with" | b"assert" if next_byte == b'{' && matches!(previous, b'"' | b'\'') => {
            let len = source[next..].iter().position(|&b| b == b'}')?;
            let close = next + len + 1;
            is_object(language, &source[next..close]).then_some((close, Construct::Attributes))
        }
        // `<const T>`, `<in out T>`, `</** note */ out T>`.
        b"const" | b"in" | b"out"
            if spaced
                && is_name(next_byte)
                && (matches!(previous, b'<' | b',')
                    || (before.ends_with(b"*/") && &source[at..end] == b"out")) =>
        {
            Some((end, Construct::TypeParameterModifier))
        }
        // `accessor x = 1` in a class.
        b"accessor" if spaced && (is_name(next_byte) || next_byte == b'#') => {
            let starts_member = matches!(previous, b'{' | b'}' | b';')
                || out[before.len()..at].contains(&b'\n')
                || matches!(
                    last_word(before),
                    b"static" | b"public" | b"private" | b"protected" | b"override" | b"abstract"
                );
            starts_member.then_some((end, Construct::Accessor))
        }
        // `i < unique.length`: read as the start of type arguments.
        b"unique" | b"infer" | b"keyof" | b"abstract"
            if previous == b'<' && matches!(byte(source, end), b'.' | b';' | b')' | b',') =>
        {
            Some((end, Construct::Operand))
        }
        // `abstract: string` in an interface, `[symbol: string]`.
        name if KEYWORD_NAMES.contains(&name) => {
            let starts_member = matches!(previous, b'{' | b'[' | b',' | b';')
                || out[before.len()..at].contains(&b'\n');
            let colon = if next_byte == b'?' {
                byte(source, skip_space(source, next + 1))
            } else {
                next_byte
            };
            (starts_member && colon == b':').then_some((end, Construct::Name))
        }
        _ => None,
    }
}

/// The end of `('spec')` or `('spec', { with: … })` opening at `open`, on
/// one line: a masked name cannot hold a line break.
fn import_end(language: &Language, source: &[u8], open: usize) -> Option<usize> {
    let quote_at = skip_space(source, open + 1);
    let quote = byte(source, quote_at);
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    let spec = quote_at + 1;
    let after = spec + source[spec..].iter().position(|&b| b == quote)? + 1;
    let close = after + source[after..].iter().position(|&b| b == b')')? + 1;
    let options = source[after..close - 1].trim_ascii();
    let valid = match options.strip_prefix(b",") {
        Some(object) => is_object(language, object.strip_suffix(b",").unwrap_or(object)),
        None => options.is_empty(),
    };
    (valid && !source[open..close].contains(&b'\n')).then_some(close)
}

/// Whether `.a.b` follows `at`, and the first byte after it.
fn member_chain(source: &[u8], mut at: usize) -> (bool, u8) {
    let mut members = false;
    loop {
        let dot = skip_space(source, at);
        if byte(source, dot) != b'.' {
            return (members, byte(source, dot));
        }
        let name = skip_space(source, dot + 1);
        let len = run(&source[name..], is_name);
        if len == 0 {
            return (members, b'.');
        }
        members = true;
        at = name + len;
    }
}

/// Whether the byte at `at` is inside a comment, a string or a regex.
fn in_literal(root: Node, at: usize) -> bool {
    root.descendant_for_byte_range(at, at + 1).is_some_and(|n| {
        matches!(
            n.kind(),
            "comment"
                | "string"
                | "string_fragment"
                | "template_string"
                | "regex_pattern"
                | "jsx_text"
        )
    })
}

/// `&amp;` or `&#39;`, given what follows the `&`.
fn is_entity(rest: &[u8]) -> bool {
    let len = run(rest, |b| b.is_ascii_alphanumeric() || b == b'#');
    len > 0 && byte(rest, len) == b';'
}

fn is_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') || !b.is_ascii()
}

fn run(bytes: &[u8], accept: fn(u8) -> bool) -> usize {
    bytes.iter().take_while(|&&b| accept(b)).count()
}

fn skip_space(source: &[u8], at: usize) -> usize {
    at + run(source.get(at..).unwrap_or_default(), |b| {
        b.is_ascii_whitespace()
    })
}

fn byte(source: &[u8], at: usize) -> u8 {
    source.get(at).copied().unwrap_or_default()
}

fn last_word(before: &[u8]) -> &[u8] {
    let len = before.iter().rev().take_while(|&&b| is_name(b)).count();
    &before[before.len() - len..]
}
