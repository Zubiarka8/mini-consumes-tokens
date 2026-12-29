//! Parsing with `new(expr)` (Go 1.26), which tree-sitter-go 0.25 rejects:
//! its grammar gives `new` a type as first argument.

use tree_sitter::{Parser, Tree};

/// Longest argument list that is tried on its own.
const MAX_ARGUMENTS: usize = 16 * 1024;

/// Parses `source`. When the grammar rejects it, every `new(…)` that only
/// parses with an expression argument is read as an ordinary call, by
/// renaming its `new` in the parsed copy to an identifier of the same length:
/// the tree's byte offsets stay those of `source`, which still says `new`.
pub(crate) fn parse(parser: &mut Parser, source: &str) -> Option<Tree> {
    let tree = parser.parse(source, None)?;
    if !tree.root_node().has_error() {
        return Some(tree);
    }
    let mut patched = source.as_bytes().to_vec();
    let mut changed = false;
    // Bounds the work on a hostile file of nested or unclosed `new(`.
    let mut budget = source.len().saturating_mul(4).saturating_add(4096);
    // Last first: the inner `new` of `new(f(new(1)))` is settled before the
    // outer one is tried with it.
    for (start, _) in source.rmatch_indices("new") {
        let before = source[..start].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        if budget == 0 {
            break;
        }
        let limit = budget.min(MAX_ARGUMENTS);
        let end = call_end(&patched, start + 3, limit);
        // A list with no end in sight cost the whole scan.
        budget = budget.saturating_sub(end.map_or(limit, |end| end - start));
        let Some(end) = end.filter(|&end| patched[end - 1] == b')') else {
            continue;
        };
        if parses(parser, b"new", &patched[start + 3..end]) {
            continue;
        }
        if parses(parser, b"neW", &patched[start + 3..end]) {
            patched[start..start + 3].copy_from_slice(b"neW");
            changed = true;
        }
    }
    if changed {
        parser.parse(&patched, None)
    } else {
        Some(tree)
    }
}

/// Whether `callee` followed by `arguments` is an expression of its own.
fn parses(parser: &mut Parser, callee: &[u8], arguments: &[u8]) -> bool {
    let snippet = [b"package p\nvar _ = ", callee, arguments, b"\n"].concat();
    parser
        .parse(&snippet, None)
        .is_some_and(|tree| !tree.root_node().has_error())
}

/// The end of the parenthesized list that starts at `from` (blanks allowed),
/// skipping literals and comments; `None` when it has none within `limit`.
/// When no list starts there, the position after the blanks.
fn call_end(source: &[u8], from: usize, limit: usize) -> Option<usize> {
    let open = from
        + source[from..]
            .iter()
            .position(|b| !matches!(b, b' ' | b'\t'))?;
    if source[open] != b'(' {
        return Some(open);
    }
    let mut depth = 0usize;
    let mut i = open;
    let stop = source.len().min(open.saturating_add(limit));
    while i < stop {
        match source[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            quote @ (b'"' | b'\'' | b'`') => {
                i += 1;
                while i < stop && source[i] != quote {
                    i += if source[i] == b'\\' && quote != b'`' {
                        2
                    } else {
                        1
                    };
                }
            }
            b'/' if source.get(i + 1) == Some(&b'/') => {
                while i < stop && source[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if source.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i < stop && !source[i..].starts_with(b"*/") {
                    i += 1;
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}
