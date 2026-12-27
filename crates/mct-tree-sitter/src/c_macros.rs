//! Retries a failed C/C++ parse with the two macro idioms the grammars cannot
//! read without a preprocessor. Every edit keeps byte offsets and lines.

use tree_sitter::{Parser, Tree};

/// Returns a clean tree for `source` with its annotation and loop macros
/// masked, or `tree` unchanged when that still does not parse. Callers keep
/// reading names and text from the original `source`.
pub fn recover_c_macros(parser: &mut Parser, source: &str, tree: Tree) -> Tree {
    if !tree.root_node().has_error() {
        return tree;
    }
    match parser.parse(mask(source), None) {
        Some(clean) if !clean.root_node().has_error() => clean,
        _ => tree,
    }
}

fn mask(source: &str) -> Vec<u8> {
    let mut out = source.as_bytes().to_vec();
    let is_word = |b: u8| b == b'_' || b.is_ascii_alphanumeric();
    let mut start = 0;
    while start < out.len() {
        if !is_word(out[start]) {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < out.len() && is_word(out[end]) {
            end += 1;
        }
        let word = &source[start..end];
        if word.ends_with("UNUSED") || matches!(word, "NORETURN" | "__cdecl" | "__stdcall") {
            // `#define UNUSED ...` names the macro; it must stay.
            if !source[..start].trim_end().ends_with("define") {
                out[start..end].fill(b' ');
            }
        } else if word.contains("for_each") || word.contains("foreach") {
            // `for_each_x(a, b)` and its body read as two statements once a
            // blank between them is a `;`. Only a loop opening an indented
            // line is one; a definition or an `#define` is not.
            let line = &source[..start];
            let indent = &line[line.rfind('\n').map_or(0, |i| i + 1)..];
            if !indent.is_empty() && indent.trim().is_empty() {
                if let Some(blank) = blank_before_body(&out, end) {
                    out[blank] = b';';
                }
            }
        }
        start = end;
    }
    out
}

/// A blank after the `)` closing the call opened at `from`, when a block or
/// an indented statement follows it.
fn blank_before_body(bytes: &[u8], mut from: usize) -> Option<usize> {
    if bytes.get(from) == Some(&b' ') {
        from += 1;
    }
    if bytes.get(from) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    for (i, &b) in bytes.iter().enumerate().skip(from) {
        match b {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return match bytes.get(i + 1..i + 3)? {
                b" {" => Some(i + 1),
                [b'\n', b' ' | b'\t'] => Some(i + 2),
                _ => None,
            };
        }
    }
    None
}
