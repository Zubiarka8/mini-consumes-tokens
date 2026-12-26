//! Valid syntax tree-sitter-bash 0.25 rejects, rewritten at the same byte
//! offsets and reparsed.
//!
//! A rewrite is found by its text, in a tree that still has errors, so it can
//! land outside the construct it is for (`echo :+; if`, a quoted `${a:+`) and
//! turn a script bash rejects into one that parses. Each rewrite is therefore
//! checked against the clean tree and undone unless that tree shows the
//! construct there.
//!
//! The grammar also accepts some broken scripts (`ls; fi`). A gap in the same
//! file used to hide that, so a repaired tree must pass `has_stray_syntax` too;
//! files that need no repair are left as the grammar reads them.

use std::ops::Range;

use mct_core::MAX_TRAVERSAL_DEPTH;
use tree_sitter::{Node, Parser, Tree};

/// Bounds the reparses, both to repair and to undo.
const PASSES: usize = 4;

struct Repair {
    /// The rewritten bytes.
    range: Range<usize>,
    gap: Gap,
}

enum Gap {
    /// `;` inside `${name:+word}`.
    AlternativeSemicolon,
    /// `$` of an operand in `${name:$offset:$length}`.
    SubstringOperand,
    /// `= ` in `[[ $a = -* && … ]]`.
    TestEquals,
    /// `<<<` after a compound command.
    HereString,
    /// The redirect in `NAME=value >target`; the assignment ends here.
    AssignmentRedirect { assignment_end: usize },
}

/// The tree of `source` with its grammar gaps repaired. It still has an error
/// when a gap is unknown or `source` is really broken.
pub(crate) fn repair(parser: &mut Parser, tree: Tree, source: &str) -> Tree {
    let mut bytes = source.as_bytes().to_vec();
    let mut repairs = Vec::new();
    let mut repaired = tree.clone();
    // A later gap can only surface after an earlier one is repaired.
    for _ in 0..PASSES {
        if !repaired.root_node().has_error() {
            break;
        }
        let found = repairs.len();
        find_repairs(repaired.root_node(), &mut bytes, &mut repairs);
        if repairs.len() == found {
            break;
        }
        match parser.parse(&bytes, None) {
            Some(reparsed) => repaired = reparsed,
            None => return tree,
        }
    }
    for _ in 0..PASSES {
        let root = repaired.root_node();
        if root.has_error() {
            return repaired;
        }
        let found = repairs.len();
        repairs.retain(|repair| {
            let kept = is_confirmed(root, repair);
            if !kept {
                let range = repair.range.clone();
                bytes[range.clone()].copy_from_slice(&source.as_bytes()[range]);
            }
            kept
        });
        if repairs.len() == found {
            return if has_stray_syntax(root, &bytes) {
                tree
            } else {
                repaired
            };
        }
        match parser.parse(&bytes, None) {
            Some(reparsed) => repaired = reparsed,
            None => return tree,
        }
    }
    tree
}

/// Whether the clean tree under `root` shows the construct `repair` is for.
fn is_confirmed(root: Node, repair: &Repair) -> bool {
    let Range { start, end } = repair.range;
    let node_at = |start, end| root.descendant_for_byte_range(start, end);
    match repair.gap {
        Gap::AlternativeSemicolon | Gap::SubstringOperand => {
            let mut node = node_at(start, end);
            while let Some(current) = node {
                match current.kind() {
                    "expansion" => return true,
                    // Commands in here are separated by a real `;`.
                    "command_substitution" | "process_substitution" => return false,
                    _ => node = current.parent(),
                }
            }
            false
        }
        Gap::TestEquals => node_at(start, end)
            .filter(|operator| operator.kind() == "==")
            .and_then(|operator| operator.parent())
            .is_some_and(|comparison| {
                comparison.kind() == "binary_expression" && !is_chained(comparison)
            }),
        Gap::HereString => {
            let redirect = node_at(end - 1, end).and_then(|operator| operator.parent());
            redirect.is_some_and(|redirect| {
                let mut cursor = redirect.walk();
                // The grammar lets `<` take several words, bash only one.
                let words = redirect
                    .children_by_field_name("destination", &mut cursor)
                    .count();
                redirect.kind() == "file_redirect"
                    && words == 1
                    && redirect
                        .parent()
                        .and_then(|statement| statement.child_by_field_name("body"))
                        .is_some_and(|body| body.kind() != "command")
            })
        }
        Gap::AssignmentRedirect { assignment_end } => {
            let mut node = node_at(assignment_end - 1, assignment_end);
            while let Some(current) = node.filter(|node| node.end_byte() == assignment_end) {
                if current.kind() == "variable_assignment" {
                    return true;
                }
                node = current.parent();
            }
            false
        }
    }
}

/// Words bash reserves where a command starts, so none can name one there.
const RESERVED_WORDS: &[&[u8]] = &[
    b"then",
    b"elif",
    b"else",
    b"fi",
    b"do",
    b"done",
    b"esac",
    b"}",
    b"]]",
    b"if",
    b"while",
    b"until",
    b"for",
    b"case",
    b"select",
    b"function",
    b"{",
];

/// Commands that take redirects after them but no more words.
const COMPOUND_COMMANDS: &[&str] = &[
    "subshell",
    "compound_statement",
    "test_command",
    "if_statement",
    "while_statement",
    "for_statement",
    "c_style_for_statement",
    "case_statement",
];

/// Whether the clean tree under `root` holds syntax bash rejects but the
/// grammar accepts.
pub(crate) fn has_stray_syntax(root: Node, source: &[u8]) -> bool {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if is_stray(node, source) {
            return true;
        }
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor));
    }
    false
}

fn is_stray(node: Node, source: &[u8]) -> bool {
    let mut cursor = node.walk();
    match node.kind() {
        "command" => {
            // After an assignment or a redirect the word is an ordinary name.
            let reserved = node
                .child(0)
                .is_some_and(|name| name.kind() == "command_name" && is_reserved(name, source));
            // `echo (a)`
            reserved
                || node
                    .children(&mut cursor)
                    .any(|child| child.kind() == "subshell")
        }
        ";;" => node
            .parent()
            .is_none_or(|parent| parent.kind() != "case_item"),
        // `]]#` and `fi\ ` are longer words, which close nothing.
        "]]" | "fi" | "done" | "esac" => !ends_word(node.end_byte(), source),
        // `{ }`
        "compound_statement" => {
            !ends_word(node.end_byte(), source)
                || node
                    .named_children(&mut cursor)
                    .all(|child| child.kind() == "comment")
        }
        "file_redirect" | "herestring_redirect" => {
            let after_compound = node
                .parent()
                .and_then(|statement| statement.child_by_field_name("body"))
                .is_some_and(|body| COMPOUND_COMMANDS.contains(&body.kind()));
            let parts: Vec<_> = node.children(&mut cursor).collect();
            parts.windows(2).any(|pair| {
                let line_break = has_line_break(pair[0].end_byte()..pair[1].start_byte(), source);
                if pair[0].is_named() && pair[0].kind() != "file_descriptor" {
                    // `(a) >f b`; the grammar also takes the next line's words.
                    after_compound && !line_break
                } else {
                    // `<<<` with its word on the next line
                    line_break
                }
            })
        }
        _ => false,
    }
}

/// Whether bash reads a reserved word at the start of the command name `name`.
fn is_reserved(name: Node, source: &[u8]) -> bool {
    let start = name.start_byte();
    let text = source.get(name.byte_range()).unwrap_or_default();
    let word = text
        .split(u8::is_ascii_whitespace)
        .next()
        .unwrap_or_default();
    // `\ fi` is one word that starts with a space.
    let escaped = source
        .get(..start)
        .is_some_and(|before| before.ends_with(b"\\ ") || before.ends_with(b"\\\t"));
    RESERVED_WORDS.contains(&word) && !escaped && ends_word(start + word.len(), source)
}

/// Whether a word that stops at `end` is complete there.
fn ends_word(end: usize, source: &[u8]) -> bool {
    let mut rest = source.get(end..).unwrap_or_default();
    while let Some(next_line) = rest.strip_prefix(b"\\\n") {
        rest = next_line;
    }
    rest.first()
        .is_none_or(|byte| b" \t\r\n;&|()<>`".contains(byte))
}

/// Whether the blanks in `range` hold a line break that is not escaped.
fn has_line_break(range: Range<usize>, source: &[u8]) -> bool {
    let gap = source.get(range).unwrap_or_default();
    gap.iter()
        .enumerate()
        .any(|(at, &byte)| byte == b'\n' && (at == 0 || gap[at - 1] != b'\\'))
}

/// `a == b == c` parses, but bash has no comparison of a comparison.
fn is_chained(comparison: Node) -> bool {
    let compares = |node: Node| {
        node.kind() == "binary_expression"
            && node
                .child_by_field_name("operator")
                .is_none_or(|operator| !matches!(operator.kind(), "&&" | "||"))
    };
    let mut cursor = comparison.walk();
    let nested = comparison.named_children(&mut cursor).any(compares);
    nested || comparison.parent().is_some_and(compares)
}

fn find_repairs(root: Node, bytes: &mut [u8], repairs: &mut Vec<Repair>) {
    mask_alternative_semicolons(bytes, repairs);
    mask_assignment_redirects(bytes, repairs);
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth >= MAX_TRAVERSAL_DEPTH {
            continue;
        }
        repair_node(node, bytes, repairs);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() || child.kind() == "test_command" {
                pending.push((child, depth + 1));
            }
        }
    }
}

fn repair_node(node: Node, bytes: &mut [u8], repairs: &mut Vec<Repair>) {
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
                    repairs.push(Repair {
                        range: i + 1..i + 2,
                        gap: Gap::SubstringOperand,
                    });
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
                    if window[0] == b'\n' || window == b" ]]" {
                        break;
                    }
                    if window == b" = " {
                        // The space before stays: `$a==` would be one word.
                        window.copy_from_slice(b" ==");
                        repairs.push(Repair {
                            range: i + 1..i + 3,
                            gap: Gap::TestEquals,
                        });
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
                    repairs.push(Repair {
                        range: start..start + 3,
                        gap: Gap::HereString,
                    });
                }
            }
        }
        _ => {}
    }
}

/// Blanks the redirect in a line reading `NAME=value 2>target`, optionally
/// followed by `||`, `&&` or `;`: the grammar demands a command after it.
fn mask_assignment_redirects(bytes: &mut [u8], repairs: &mut Vec<Repair>) {
    let mut next_line = 0;
    for line in bytes.split_mut(|&byte| byte == b'\n') {
        let line_start = next_line;
        next_line += line.len() + 1;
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
        let offset = |word: &str| word.as_ptr() as usize - text.as_ptr() as usize;
        let assignment_end = line_start + offset(assignment) + assignment.len();
        let start = offset(redirect);
        let end = offset(last) + last.len() - (word.len() - unterminated.len());
        if let Some(range) = line.get_mut(start..end) {
            range.fill(b' ');
            repairs.push(Repair {
                range: line_start + start..line_start + end,
                gap: Gap::AssignmentRedirect { assignment_end },
            });
        }
    }
}

/// A word, optionally quoted as a whole, that needs no further parsing.
fn is_plain_word(word: &str) -> bool {
    let inner = ['"', '\'']
        .iter()
        .find_map(|&quote| word.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(word);
    // Every `{` closed after it opens, so no `${` is left unterminated.
    let open_braces = inner.chars().try_fold(0usize, |open, c| match c {
        '{' => Some(open + 1),
        '}' => open.checked_sub(1),
        _ => Some(open),
    });
    !inner.is_empty()
        && !inner.starts_with('#')
        && inner
            .chars()
            .all(|c| c.is_alphanumeric() || "/._-~$+:=,%@*?#{}".contains(c))
        && open_braces == Some(0)
}

/// A `;` is literal inside `${name:+word}`, but the grammar ends the command
/// there. Stops at a command substitution, whose `;` separates commands, and
/// changes nothing when the expansion does not close on its line.
fn mask_alternative_semicolons(bytes: &mut [u8], repairs: &mut Vec<Repair>) {
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i..].starts_with(b":+") {
            i += 1;
            continue;
        }
        let mut braces = 0usize;
        let mut semicolons = Vec::new();
        i += 2;
        while let Some(&byte) = bytes.get(i) {
            match byte {
                b'\n' => {
                    semicolons.clear();
                    break;
                }
                b'`' => break,
                b'(' if bytes[i - 1] == b'$' => break,
                b'{' => braces += 1,
                b'}' if braces == 0 => break,
                b'}' => braces -= 1,
                b';' => semicolons.push(i),
                _ => {}
            }
            i += 1;
        }
        if i == bytes.len() {
            semicolons.clear();
        }
        for at in semicolons {
            bytes[at] = b'_';
            repairs.push(Repair {
                range: at..at + 1,
                gap: Gap::AlternativeSemicolon,
            });
        }
    }
}
