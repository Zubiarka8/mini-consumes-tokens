//! Masks valid syntax the pinned grammars cannot read.
//!
//! `tree-sitter-typescript` 0.23.2 and `tree-sitter-javascript` 0.25.0 reject
//! a whole file for a few valid constructs: an import type inside another
//! type (`import('x').T[]`), `export type *`, `<const T>`, a member named
//! `abstract`, a bare `&` in JSX text and the others listed in [`mask`]. A
//! file with a syntax error is parsed once more with those spots replaced by
//! the same number of bytes the grammar accepts. Only the tree comes from
//! the mask: offsets are equal, so every name, type and line is read from
//! the source itself. A file that still has an error stays rejected.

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
    let masked = mask(source.as_bytes(), tree.root_node())?;
    let tree = parse(language, &masked)?;
    (!tree.root_node().has_error()).then_some((masked, tree))
}

/// `source` with every construct below masked, or `None` when it has none.
fn mask(source: &[u8], root: Node) -> Option<Vec<u8>> {
    let mut out = source.to_vec();
    let mut at = 0;
    while at < source.len() {
        if source[at] == b'&' {
            // JSX text: `Look & feel`, `make && test`. `|` is text there, and
            // where `&` is an operator `|` is one too.
            let end = at + run(&source[at..], |b| b == b'&');
            if byte(source, end) != b'=' && !is_entity(&source[end..]) {
                out[at..end].fill(b'|');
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
        if let Some((to, fill)) = word(source, &out, at, end) {
            if !in_literal(root, at) {
                fill_with(&mut out[at..to], fill);
            }
        }
        at = end;
    }
    (out != source).then_some(out)
}

enum Fill {
    Blank,
    Name,
}

/// What to mask for the word at `at..end`: the end of the masked range and
/// what replaces it. `out` holds the words before it already masked.
fn word(source: &[u8], out: &[u8], at: usize, end: usize) -> Option<(usize, Fill)> {
    let before = out[..at].trim_ascii_end();
    let previous = before.last().copied().unwrap_or(b'\n');
    let next = skip_space(source, end);
    let next_byte = byte(source, next);
    let spaced = next > end;
    match &source[at..end] {
        // `import('x').T[]`, `typeof import('x')`; `import('x').then(…)` is
        // an expression the grammar reads.
        b"import" if next_byte == b'(' && previous != b'.' => {
            let close = import_end(source, next)?;
            let (members, after) = member_chain(source, close);
            let in_type = last_word(before) == b"typeof" || (members && after != b'(');
            in_type.then_some((close, Fill::Name))
        }
        // `export type * from './x'`.
        b"type" if next_byte == b'*' && last_word(before) == b"export" => Some((end, Fill::Blank)),
        // `export { a } from './a' with { type: 'json' }`.
        b"with" | b"assert" if next_byte == b'{' && matches!(previous, b'"' | b'\'') => {
            let len = source[next..].iter().position(|&b| b == b'}')?;
            Some((next + len + 1, Fill::Blank))
        }
        // `<const T>`, `<in out T>`, `</** note */ out T>`.
        b"const" | b"in" | b"out"
            if spaced
                && is_name(next_byte)
                && (matches!(previous, b'<' | b',')
                    || (before.ends_with(b"*/") && &source[at..end] == b"out")) =>
        {
            Some((end, Fill::Blank))
        }
        // `accessor x = 1` in a class.
        b"accessor" if spaced && (is_name(next_byte) || next_byte == b'#') => {
            let starts_member = matches!(previous, b'{' | b'}' | b';')
                || out[before.len()..at].contains(&b'\n')
                || matches!(
                    last_word(before),
                    b"static" | b"public" | b"private" | b"protected" | b"override" | b"abstract"
                );
            starts_member.then_some((end, Fill::Blank))
        }
        // `i < unique.length`: read as the start of type arguments.
        b"unique" | b"infer" | b"keyof" | b"abstract"
            if previous == b'<' && matches!(byte(source, end), b'.' | b';' | b')' | b',') =>
        {
            Some((end, Fill::Name))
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
            (starts_member && colon == b':').then_some((end, Fill::Name))
        }
        _ => None,
    }
}

/// The end of `('spec')` or `('spec', { with: … })` opening at `open`, on
/// one line: a masked name cannot hold a line break.
fn import_end(source: &[u8], open: usize) -> Option<usize> {
    let quote_at = skip_space(source, open + 1);
    let quote = byte(source, quote_at);
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    let spec = quote_at + 1;
    let after = spec + source[spec..].iter().position(|&b| b == quote)? + 1;
    let close = after + source[after..].iter().position(|&b| b == b')')? + 1;
    (!source[open..close].contains(&b'\n')).then_some(close)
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

fn fill_with(range: &mut [u8], fill: Fill) {
    for (i, b) in range.iter_mut().enumerate() {
        *b = match fill {
            Fill::Name if i == 0 => b'i',
            Fill::Name => b'_',
            Fill::Blank if matches!(*b, b'\n' | b'\r') => *b,
            Fill::Blank => b' ',
        };
    }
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
