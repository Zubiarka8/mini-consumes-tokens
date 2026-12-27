//! Retries a failed C/C++ parse with the macro idioms the grammars cannot
//! read without a preprocessor. Every edit keeps byte offsets and lines.

use tree_sitter::{Parser, Tree};

/// Returns a clean tree for `source` with its annotation, loop and type-argument macros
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
        // `_UNUSED` covers project prefixes (`REFTABLE_UNUSED`); the position
        // check is what keeps a value of that shape.
        if word.ends_with("_UNUSED")
            || matches!(word, "UNUSED" | "NORETURN" | "__cdecl" | "__stdcall")
        {
            if is_annotation(source, start, end) {
                out[start..end].fill(b' ');
            }
        } else if word == "struct" {
            if let Some(from) = type_argument(source, start, end) {
                // `container_of(p, const struct x, m)`: leaves the type's name.
                for byte in &mut out[from..end] {
                    if is_word(*byte) {
                        *byte = b' ';
                    }
                }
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

/// Where the `[const] struct` of a macro's type argument starts: a `struct x`
/// that is a whole argument after the first.
fn type_argument(source: &str, start: usize, end: usize) -> Option<usize> {
    let mut before = source[..start].trim_end();
    before = before.strip_suffix("const").unwrap_or(before).trim_end();
    let name = source[end..].trim_start();
    let rest = name.trim_start_matches(|c: char| c == '_' || c.is_ascii_alphanumeric());
    (before.ends_with(',') && rest.trim_start().starts_with([',', ')'])).then_some(before.len())
}

/// Whether the macro name at `start..end` sits where an annotation does. The
/// same spelling used as a variable, value or type name must stay, or its
/// symbol and references silently vanish.
fn is_annotation(source: &str, start: usize, end: usize) -> bool {
    let is_word = |c: char| c == '_' || c.is_ascii_alphanumeric();
    let before = source[..start].trim_end();
    let line = &source[before.rfind('\n').map_or(0, |i| i + 1)..start];
    // `#define UNUSED`, `#ifdef NORETURN`: the line names the macro.
    if line.trim_start().starts_with('#') {
        return false;
    }
    let previous = &before[before.trim_end_matches(is_word).len()..];
    if matches!(
        previous,
        "return" | "case" | "goto" | "sizeof" | "struct" | "union" | "enum" | "const" | "volatile"
    ) {
        return false;
    }
    let after = source[end..].trim_start();
    match after.chars().next() {
        // `NORETURN void die`: two words in a row, so the macro is not a value.
        // `IS_UNUSED counter` may be a type and its variable, so the `UNUSED`
        // family needs a word that can only start a declaration.
        Some(c) if is_word(c) => {
            let next = &after[..after.find(|c| !is_word(c)).unwrap_or(after.len())];
            !source[start..end].ends_with("UNUSED")
                || matches!(
                    next,
                    "static" | "extern" | "inline" | "struct" | "union" | "enum"
                )
                || is_type_word(next)
        }
        // `void *data UNUSED)`: after a parameter's name. `int UNUSED)` is a
        // parameter of that name.
        Some(',' | ')' | '[') => {
            source[start..end].ends_with("UNUSED")
                && (before.ends_with(']')
                    || after_function_pointer(before)
                    || !previous.is_empty() && !is_type_word(previous))
        }
        // `static char *name MAYBE_UNUSED;`
        Some(';' | '=') => {
            source[start..end] == *"MAYBE_UNUSED" && !previous.is_empty() && !is_type_word(previous)
        }
        _ => false,
    }
}

/// Whether `before` ends a `(*name)(parameters)` declarator. A cast, the other
/// `)` a value can follow, has no `)` in front of its `(`.
fn after_function_pointer(before: &str) -> bool {
    let mut depth = 0usize;
    for (i, c) in before.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return c == '(' && before[..i].trim_end().ends_with(')');
        }
    }
    false
}

fn is_type_word(word: &str) -> bool {
    matches!(
        word,
        "void"
            | "char"
            | "short"
            | "int"
            | "long"
            | "float"
            | "double"
            | "bool"
            | "signed"
            | "unsigned"
    ) || word.ends_with("_t")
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
