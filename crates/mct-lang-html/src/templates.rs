//! Server template tags (`{{ x }}`, `{% if %}`, `{# note #}`, `<% %>`,
//! `<? ?>`) and loose text (`a > b`, `a & b`) that `tree-sitter-html` has no
//! rule for. [`mask`] overwrites them byte for byte, so a tree of the masked
//! text has the positions of the source.
//!
//! shortcut: a closing delimiter inside a string of the tag itself
//! (`{{ "}}" }}`) ends the tag early, and script code written `{{ … }}` is
//! taken for a tag; read the template language itself if that shows up.

use std::collections::HashSet;

/// Opening and closing delimiters.
const DELIMITERS: &[(&str, &str)] = &[
    ("{{", "}}"),
    ("{%", "%}"),
    ("{#", "#}"),
    ("<%", "%>"),
    ("<?", "?>"),
];

/// Finds template tags left to right, in linear time overall: a delimiter
/// with no closing one ahead is not searched for again.
struct Tags<'a> {
    source: &'a str,
    unclosed: [bool; DELIMITERS.len()],
}

impl<'a> Tags<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            unclosed: [false; DELIMITERS.len()],
        }
    }

    /// The end of the template tag that starts at byte `at`.
    fn end(&mut self, at: usize) -> Option<usize> {
        let rest = self.source.as_bytes().get(at..)?;
        let which = DELIMITERS
            .iter()
            .position(|(open, _)| rest.starts_with(open.as_bytes()))?;
        if self.unclosed[which] {
            return None;
        }
        let body = at + 2;
        let close = self.source.get(body..)?.find(DELIMITERS[which].1);
        self.unclosed[which] = close.is_none();
        close.map(|n| body + n + 2)
    }
}

/// Starts every masked printed value. A letter, so a name the value is part of
/// (`toggle_{{ id }}`) stays one name that carries it.
pub(crate) const PRINTED: char = '\u{1c2}';

#[derive(Clone, Copy)]
enum Context {
    Text,
    /// The body of a `<script>` or `<style>`, up to this closing tag.
    Raw(&'static str),
    Tag,
    Quoted(u8),
    Unquoted,
}

/// `source` with every template tag and every stray `<`, `>` and `&` of the
/// text overwritten, the same length and lines. A tag between attributes, or
/// a statement tag in a script, becomes spaces, so what is around it stays
/// apart. Elsewhere it becomes digits, after [`PRINTED`] if it prints: a value
/// stays one value, and in a script a printed value reads as a name.
pub(crate) fn mask(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let mut tags = Tags::new(source);
    let mut context = Context::Text;
    let mut raw_body = None;
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = tags.end(i) {
            let statement = !prints(&source[i..end]);
            let fill = match context {
                Context::Tag => b' ',
                Context::Raw(_) if statement => b' ',
                _ => b'0',
            };
            for byte in &mut out[i..end] {
                if !matches!(byte, b'\n' | b'\r') {
                    *byte = fill;
                }
            }
            if !statement && fill != b' ' {
                // Two bytes, as long as the opening delimiter.
                PRINTED.encode_utf8(&mut out[i..i + 2]);
            }
            // A handler may start right after the tag: `{% if x %}save()`.
            if statement && matches!(context, Context::Quoted(_)) {
                out[end - 1] = b';';
            }
            i = end;
            continue;
        }
        let next = bytes.get(i + 1).copied().unwrap_or_default();
        match (context, bytes[i]) {
            (Context::Text, b'<') if bytes[i..].starts_with(b"<!--") => {
                i = source[i..].find("-->").map_or(bytes.len(), |n| i + n + 3);
                continue;
            }
            (Context::Text, b'<') if next.is_ascii_alphabetic() || matches!(next, b'/' | b'!') => {
                raw_body = ["script", "style"]
                    .into_iter()
                    .find(|name| opens(&bytes[i + 1..], name));
                context = Context::Tag;
            }
            (Context::Text, b'<' | b'>') => out[i] = b'0',
            (Context::Text, b'&') if !next.is_ascii_alphabetic() && next != b'#' => out[i] = b'0',
            (Context::Raw(name), b'<') if next == b'/' && opens(&bytes[i + 2..], name) => {
                context = Context::Tag;
            }
            (Context::Tag | Context::Unquoted, b'>') => {
                context = raw_body.take().map_or(Context::Text, Context::Raw);
            }
            (Context::Tag, b'=') => {
                while bytes.get(i + 1).is_some_and(u8::is_ascii_whitespace) {
                    i += 1;
                }
                context = match bytes.get(i + 1) {
                    Some(&quote @ (b'"' | b'\'')) => {
                        i += 1;
                        Context::Quoted(quote)
                    }
                    _ => Context::Unquoted,
                };
            }
            (Context::Quoted(quote), byte) if byte == quote => context = Context::Tag,
            (Context::Unquoted, b'=') => out[i] = b'0',
            (Context::Unquoted, byte) if byte.is_ascii_whitespace() => context = Context::Tag,
            _ => {}
        }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| source.to_string())
}

/// Whether a template tag prints a value, as against `{% if %}` or a note.
fn prints(tag: &str) -> bool {
    ["{{", "<%=", "<?="]
        .iter()
        .any(|open| tag.starts_with(open))
}

/// Whether the tag name at the start of `rest` is `name`.
fn opens(rest: &[u8], name: &str) -> bool {
    rest.get(..name.len())
        .is_some_and(|tag| tag.eq_ignore_ascii_case(name.as_bytes()))
        && !rest
            .get(name.len())
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

/// The class names a `class` value spells out, each once. A statement tag
/// (`{% if x %}`) separates names. A name glued to a printed value
/// (`btn-{{ kind }}`), or cut at its hyphen by a statement tag
/// (`btn{% if x %}-lg{% endif %}`), is unknown and left out.
pub(crate) fn class_names(value: &str) -> Vec<String> {
    const CUT: char = '\u{1}';
    const VALUE: char = '\u{2}';
    let mut tags = Tags::new(value);
    let mut plain = String::with_capacity(value.len());
    let mut skip_to = 0;
    for (at, c) in value.char_indices() {
        if at < skip_to {
            continue;
        }
        match tags.end(at) {
            Some(end) => {
                plain.push(if prints(&value[at..end]) { VALUE } else { CUT });
                skip_to = end;
            }
            None => plain.push(c),
        }
    }
    let cut = plain.contains(CUT);
    let mut seen = HashSet::new();
    plain
        .split(|c: char| c.is_whitespace() || c == CUT)
        .filter(|name| !name.is_empty() && !name.contains(VALUE))
        .filter(|name| !(cut && (name.starts_with(['-', '_']) || name.ends_with(['-', '_']))))
        .filter(|name| seen.insert(*name))
        .map(str::to_string)
        .collect()
}
