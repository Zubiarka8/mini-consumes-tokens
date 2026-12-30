//! String literals for exact-text search, shared by the grammars whose
//! strings split into fixed fragments, escape sequences and interpolation
//! holes. Each run of fixed text between two holes is one literal, through
//! the shared prose filter ([`mct_core::LiteralCollector`]). A string that
//! stands alone as a statement (a docstring, a `"use strict"` directive) is
//! documentation, not a value, and is skipped.

use mct_core::{LiteralCollector, StringLiteral};
use tree_sitter::Node;

/// How a grammar spells its string literals.
pub struct LiteralGrammar<'a> {
    /// Node kinds that are one string literal.
    pub strings: &'a [&'a str],
    /// Child kinds holding fixed text (escapes inside it are resolved).
    pub fragments: &'a [&'a str],
    /// Child kinds holding one escape sequence.
    pub escapes: &'a [&'a str],
    /// Child kinds interpolating a value: each ends a literal.
    pub holes: &'a [&'a str],
    /// Kinds joining strings into one value (`"a" "b"`), climbed through
    /// when looking for a statement.
    pub concatenations: &'a [&'a str],
    /// Statement kinds where a lone string is documentation.
    pub statements: &'a [&'a str],
    /// String kinds with no fragment children (C#'s `@"…"`, a shell's
    /// `'…'`): the text between the first and the last occurrence of the
    /// closing quote is one fragment.
    pub opaque: &'a [&'a str],
    /// A `$` fragment directly followed by a fragment starting with a name
    /// is a `$name` template, a hole: kotlin-ng lexes `"a $x b"` as the
    /// fragments `a `, `$`, `x b` instead of an interpolation node.
    pub dollar_names: bool,
}

/// How the text of one string reads.
#[derive(Clone, Copy, Default)]
pub struct StringStyle {
    /// Backslashes are kept as written (`r"…"`).
    pub raw: bool,
    /// `{{` and `}}` read as one brace (a Python f-string).
    pub doubled_braces: bool,
    /// `""` reads as one quote (a C# verbatim string).
    pub doubled_quotes: bool,
    /// Only `\"`, `\\`, `` \` ``, `\$` and a backslash-newline are escapes;
    /// any other backslash stays (a shell's `"…"`).
    pub shell_escapes: bool,
    /// CSS escapes use up to six hexadecimal digits or quote the next character.
    pub css_escapes: bool,
    /// The first and last fragments carry the string's own `#"` and `"#`
    /// delimiters (a Swift raw string, `#"…"#` or `#"""…"""#`).
    pub hash_delimited: bool,
    /// Markup text (HTML, XML): a backslash is text, and a character
    /// reference (`&amp;`, `&#39;`, `&#x27;`) reads as its character.
    pub markup: bool,
}

/// Every literal of the file under `root`, in source order. `style` reads
/// one string node's prefix, or gives `None` for a string that is no
/// message (a JSX `className` list).
pub fn collect_literals(
    root: Node,
    source: &str,
    grammar: &LiteralGrammar,
    style: impl Fn(Node) -> Option<StringStyle>,
) -> Vec<StringLiteral> {
    let mut literals = LiteralCollector::default();
    let mut cursor = root.walk();
    // Iterative pre-order walk: no recursion depth to bound.
    loop {
        let node = cursor.node();
        if grammar.strings.contains(&node.kind()) && !is_statement(node, grammar) {
            if let Some(style) = style(node) {
                push_fragments(node, source, grammar, style, &mut literals);
            }
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return literals.finish();
            }
        }
    }
}

fn is_statement(string: Node, grammar: &LiteralGrammar) -> bool {
    let mut parent = string.parent();
    while let Some(p) = parent.filter(|p| grammar.concatenations.contains(&p.kind())) {
        parent = p.parent();
    }
    parent.is_some_and(|p| grammar.statements.contains(&p.kind()) && p.named_child_count() == 1)
}

fn push_fragments(
    string: Node,
    source: &str,
    grammar: &LiteralGrammar,
    style: StringStyle,
    literals: &mut LiteralCollector,
) {
    if grammar.opaque.contains(&string.kind()) {
        let raw_text = string.utf8_text(source.as_bytes()).unwrap_or_default();
        let quote = raw_text.chars().last().unwrap_or('"');
        let body = match (raw_text.find(quote), raw_text.rfind(quote)) {
            (Some(open), Some(close)) if open < close => raw_text.get(open + 1..close),
            _ => None,
        };
        if let Some(body) = body {
            let visible = body.trim_start();
            let before = body.get(..body.len() - visible.len()).unwrap_or_default();
            let line = string.start_position().row as u32 + 1 + before.matches('\n').count() as u32;
            literals.push(&unescape(body, style), line);
        }
        return;
    }
    let mut text = String::new();
    let mut line = None;
    let mut dollar = false;
    let mut previous_end = None;
    let hash_quotes = if style.hash_delimited {
        let body = string
            .utf8_text(source.as_bytes())
            .unwrap_or_default()
            .trim_start_matches('#');
        if body
            .strip_prefix("\"\"\"")
            .is_some_and(|body| body.starts_with(['\n', '\r']))
        {
            "\"\"\""
        } else {
            "\""
        }
    } else {
        ""
    };
    let mut cursor = string.walk();
    for child in string.children(&mut cursor) {
        let kind = child.kind();
        // Markup grammars leave the whitespace between a text run and a
        // character reference out of both nodes.
        let spaced = style.markup && previous_end.is_some_and(|end| end < child.start_byte());
        previous_end = Some(child.end_byte());
        let mut raw_text = child.utf8_text(source.as_bytes()).unwrap_or_default();
        let is_fragment = grammar.fragments.contains(&kind);
        if style.hash_delimited && is_fragment {
            raw_text = strip_hash_delimiters(child, string, raw_text, hash_quotes);
        }
        if std::mem::take(&mut dollar) {
            let name_len = if is_fragment {
                name_prefix_len(raw_text)
            } else {
                0
            };
            if name_len > 0 {
                flush(&mut text, &mut line, literals);
                raw_text = raw_text.get(name_len..).unwrap_or_default();
            } else {
                text.push('$');
            }
        }
        if grammar.dollar_names && is_fragment && raw_text == "$" {
            dollar = true;
        } else if grammar.holes.contains(&kind) {
            flush(&mut text, &mut line, literals);
        } else if is_fragment || grammar.escapes.contains(&kind) {
            if line.is_none() {
                let visible = raw_text.trim_start();
                if !visible.is_empty() {
                    let before = raw_text
                        .get(..raw_text.len() - visible.len())
                        .unwrap_or_default();
                    let row = child.start_position().row as u32 + 1;
                    line = Some(row + before.matches('\n').count() as u32);
                }
            }
            // An escape node is always an escape; `raw` keeps a fragment's
            // backslashes as written.
            let style = StringStyle {
                raw: style.raw && is_fragment,
                ..style
            };
            if spaced {
                text.push(' ');
            }
            text.push_str(&unescape(raw_text, style));
        }
    }
    if dollar {
        text.push('$');
    }
    flush(&mut text, &mut line, literals);
}

/// `text` of `fragment` without the `#"` (or `#"""`) that opens `string`
/// when the fragment starts it, nor the `"#` that closes it when the
/// fragment ends it.
fn strip_hash_delimiters<'t>(
    fragment: Node,
    string: Node,
    mut text: &'t str,
    quotes: &str,
) -> &'t str {
    if fragment.start_byte() == string.start_byte() {
        let open = text.trim_start_matches('#');
        text = open.strip_prefix(quotes).unwrap_or(text);
    }
    if fragment.end_byte() == string.end_byte() {
        let close = text.trim_end_matches('#');
        text = close.strip_suffix(quotes).unwrap_or(text);
    }
    text
}

/// Length in bytes of the name `text` starts with (a letter or `_`, then
/// letters, digits or `_`), or 0.
fn name_prefix_len(text: &str) -> usize {
    let mut chars = text.char_indices();
    match chars.next() {
        Some((_, c)) if c.is_alphabetic() || c == '_' => {}
        _ => return 0,
    }
    chars
        .find(|&(_, c)| !(c.is_alphanumeric() || c == '_'))
        .map_or(text.len(), |(i, _)| i)
}

fn flush(text: &mut String, line: &mut Option<u32>, literals: &mut LiteralCollector) {
    if let Some(line) = line.take() {
        literals.push(text, line);
    }
    text.clear();
}

/// The text a fragment stands for: `\n`, `\"` and the like resolved (an
/// escape with no printable meaning reads as a space, a backslash-newline
/// continuation as nothing), and doubled braces or quotes as one when the
/// style says so. A raw string keeps its backslashes.
fn unescape(fragment: &str, style: StringStyle) -> String {
    if style.markup {
        return decode_references(fragment);
    }
    if let Some(escape) = fragment.strip_prefix('\\').filter(|_| style.css_escapes) {
        let hex = escape.trim_end_matches(|c: char| c.is_ascii_whitespace());
        return match u32::from_str_radix(hex, 16) {
            Ok(code) => char::from_u32(code)
                .filter(|&c| c != '\0')
                .unwrap_or('\u{fffd}')
                .to_string(),
            Err(_) => escape.to_owned(),
        };
    }
    let mut out = String::with_capacity(fragment.len());
    let mut chars = fragment.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if !style.raw => match chars.next() {
                Some('\'') if style.shell_escapes => out.push_str("\\'"),
                Some(q @ ('"' | '\'' | '\\' | '`' | '$')) => out.push(q),
                Some('\n') => {}
                Some(other) if style.shell_escapes => {
                    out.push('\\');
                    out.push(other);
                }
                _ => out.push(' '),
            },
            '{' | '}' if style.doubled_braces && chars.peek() == Some(&c) => {
                chars.next();
                out.push(c);
            }
            '"' if style.doubled_quotes && chars.peek() == Some(&'"') => {
                chars.next();
                out.push('"');
            }
            _ => out.push(c),
        }
    }
    out
}

/// `text` with each character reference (`&amp;`, `&#39;`, `&#x27;`)
/// read as its character. An unknown or malformed one stays as written.
pub fn decode_references(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let decoded = rest
            .find(['&', ';'])
            .filter(|&end| rest.as_bytes()[end] == b';')
            .and_then(|end| Some((reference_char(&rest[..end])?, end)));
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character the reference `&name;` stands for, from `name`.
fn reference_char(name: &str) -> Option<char> {
    let code = match name {
        "amp" => return Some('&'),
        "lt" => return Some('<'),
        "gt" => return Some('>'),
        "quot" => return Some('"'),
        "apos" => return Some('\''),
        "nbsp" => return Some(' '),
        _ => name.strip_prefix('#')?,
    };
    let (digits, radix) = code
        .strip_prefix(['x', 'X'])
        .map_or((code, 10), |hex| (hex, 16));
    if digits.starts_with('+') {
        return None;
    }
    let value = u32::from_str_radix(digits, radix).ok()?;
    char::from_u32(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_references_read_as_their_character() {
        assert_eq!(
            decode_references("a &amp; b &lt;c&gt; &#39;d&#x27; &nbsp;e"),
            "a & b <c> 'd'  e"
        );
    }

    #[test]
    fn unknown_or_unterminated_references_stay_as_written() {
        assert_eq!(
            decode_references("&copy; &&#xZZ; &amp; &#x+41; &amp"),
            "&copy; &&#xZZ; & &#x+41; &amp"
        );
    }
}
