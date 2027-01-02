//! Masks valid syntax the pinned grammar cannot read.
//!
//! `tree-sitter-rust` 0.24.2 rejects a whole file for a few constructs that
//! rustc's parser accepts: `safe fn` and `safe static` in an `extern` block,
//! a destructuring assignment with a rest (`S { q, .. } = w`), a turbofish in a
//! struct pattern (`let G::<u8> { a } = g`) and an attribute on a field of a
//! struct pattern. As in `mct-lang-js-ts`, a file with a syntax error is
//! parsed once more with those spots replaced by as many bytes the grammar
//! accepts. Only the tree comes from the mask: offsets are equal, so every
//! name and line is read from the source itself.
//!
//! A mask counts only where its construct is legal, which [`landed`] reads
//! from the masked tree. Elsewhere the source is put back, and a file that
//! still has an error stays rejected.

use std::ops::Range;

use tree_sitter::{Node, Parser, Tree};

#[derive(Clone, Copy)]
enum Construct {
    /// `safe` before `fn` or `static`, blanked.
    Safe,
    /// The `..` of `S { q, .. } = w`, as a shorthand field.
    Rest,
    /// `::<..>` before a struct pattern's `{`, blanked.
    Turbofish,
    /// `#[..]` inside a struct pattern, blanked.
    Attribute,
}

type Mask = (Range<usize>, Construct);

/// The tree of `source` with those constructs masked, when it has no error.
pub(crate) fn repaired(parser: &mut Parser, source: &str) -> Option<Tree> {
    let source = source.as_bytes();
    let masks = masks(source);
    if masks.is_empty() {
        return None;
    }
    let mut out = source.to_vec();
    for (range, construct) in &masks {
        let fill = if matches!(construct, Construct::Rest) {
            b'z'
        } else {
            b' '
        };
        for byte in out.get_mut(range.clone())? {
            // Line breaks stay, so every row does too.
            if *byte != b'\n' {
                *byte = fill;
            }
        }
    }
    let tree = parser.parse(&out, None)?;
    let (kept, lost): (Vec<Mask>, Vec<Mask>) = masks
        .into_iter()
        .partition(|mask| landed(mask, tree.root_node(), &out));
    if lost.is_empty() {
        return Some(tree).filter(|t| !t.root_node().has_error());
    }
    if kept.is_empty() {
        return None;
    }
    for (range, _) in lost {
        out.get_mut(range.clone())?
            .copy_from_slice(source.get(range)?);
    }
    let tree = parser.parse(&out, None)?;
    // What was put back can change how the rest is read.
    (!tree.root_node().has_error() && kept.iter().all(|mask| landed(mask, tree.root_node(), &out)))
        .then_some(tree)
}

fn masks(source: &[u8]) -> Vec<Mask> {
    let mut out: Vec<Mask> = Vec::new();
    let mut at = 0;
    while at < source.len() {
        let rest = &source[at..];
        let found = if rest.starts_with(b"safe")
            && !at.checked_sub(1).is_some_and(|b| is_name(source[b]))
        {
            let next = skip_space(source, at + 4);
            (next > at + 4
                && [&b"fn"[..], b"static"].iter().any(|word| {
                    source[next..].starts_with(word)
                        && !source.get(next + word.len()).copied().is_some_and(is_name)
                }))
            .then_some((at..at + 4, Construct::Safe))
        } else if rest.starts_with(b"..") {
            (source.get(skip_space(source, at + 2)) == Some(&b'}'))
                .then_some((at..at + 2, Construct::Rest))
        } else if rest.starts_with(b"::<") {
            balanced(source, at + 2, b'<', b'>')
                .filter(|end| source.get(skip_space(source, *end)) == Some(&b'{'))
                .map(|end| (at..end, Construct::Turbofish))
        } else if rest.starts_with(b"#[") {
            balanced(source, at + 1, b'[', b']').map(|end| (at..end, Construct::Attribute))
        } else {
            None
        };
        match found {
            Some(mask) => {
                at = mask.0.end;
                out.push(mask);
            }
            None => at += 1,
        }
    }
    out
}

/// Whether the masked tree has the construct where the mask put it.
fn landed((range, construct): &Mask, root: Node, out: &[u8]) -> bool {
    let next = skip_space(out, range.end);
    let at = if matches!(construct, Construct::Rest) {
        range.start
    } else {
        next
    };
    let Some(node) = root.descendant_for_byte_range(at, at + 1) else {
        return false;
    };
    let ancestor = |levels: usize| {
        let mut up = Some(node);
        for _ in 0..levels {
            up = up.and_then(|n| n.parent());
        }
        up.map(|n| n.kind()).unwrap_or_default()
    };
    match construct {
        // `fn` > its signature > the block's list > `extern { .. }`.
        Construct::Safe => {
            matches!(ancestor(1), "function_signature_item" | "static_item")
                && ancestor(3) == "foreign_mod_item"
        }
        Construct::Rest => {
            ancestor(1) == "shorthand_field_initializer"
                && node.parent().is_some_and(|field| is_assigned(field, out))
        }
        Construct::Turbofish => ancestor(0) == "{" && ancestor(1) == "struct_pattern",
        // The field's name, or the `ref` or `mut` before it.
        Construct::Attribute => (1..=2).any(|up| ancestor(up) == "field_pattern"),
    }
}

/// Whether the struct expression `field` belongs to is assigned to: the left
/// of an `=`, or nested there in a tuple, array, struct or tuple struct.
/// Anywhere else a `..` without a base is an error (E0797).
fn is_assigned(field: Node, out: &[u8]) -> bool {
    let mut node = field;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "assignment_expression" => {
                return parent
                    .child_by_field_name("left")
                    .is_some_and(|left| left.id() == node.id());
            }
            // `W(S { q, .. }) = w` names a tuple struct, never a function.
            "call_expression" => {
                let name = parent
                    .child_by_field_name("function")
                    .and_then(|f| f.utf8_text(out).ok())
                    .and_then(|path| path.rsplit("::").next())
                    .unwrap_or_default();
                if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    return false;
                }
            }
            "field_initializer_list"
            | "field_initializer"
            | "struct_expression"
            | "tuple_expression"
            | "parenthesized_expression"
            | "array_expression"
            | "arguments" => {}
            _ => return false,
        }
        node = parent;
    }
    false
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

fn skip_space(source: &[u8], from: usize) -> usize {
    source[from.min(source.len())..]
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map_or(source.len(), |n| from + n)
}

/// The end of the bracket opened at `from`. Bounded, so that many unclosed
/// brackets do not read the rest of the file once each.
fn balanced(source: &[u8], from: usize, open: u8, close: u8) -> Option<usize> {
    const LONGEST: usize = 1024;
    let mut depth = 0usize;
    for (offset, &byte) in source.get(from..)?.iter().take(LONGEST).enumerate() {
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(from + offset + 1);
            }
        }
    }
    None
}
