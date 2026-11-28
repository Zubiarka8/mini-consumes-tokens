//! HTML-like component templates (Astro, Vue): read by a scan, not a
//! grammar. A template is never parsed; the scan finds component tags and
//! skips `<script>`/`<style>` bodies and HTML comments.

use std::ops::Range;

use mct_core::Location;

/// The whole file, where a component file's module symbol is: the file is
/// the component, so a render of it resolves to line 1, not to the first
/// statement of its script.
pub(crate) fn file_location(contents: &str) -> Location {
    let lines = contents.lines().count() as u32;
    Location {
        line: 1,
        column: 1,
        byte_len: contents.len() as u32,
        end_line: (lines > 1).then_some(lines),
    }
}

/// Where byte `at` of `contents` is, spanning `len` bytes on its line.
pub(crate) fn location_at(contents: &str, at: usize, len: usize) -> Location {
    let line_start = contents[..at].rfind('\n').map_or(0, |n| n + 1);
    let line = contents.as_bytes()[..at]
        .iter()
        .filter(|&&b| b == b'\n')
        .count() as u32
        + 1;
    Location {
        line,
        column: (at - line_start) as u32 + 1,
        byte_len: len as u32,
        end_line: None,
    }
}

/// The tag name right after the `<` at byte `at`.
pub(crate) fn tag_name(contents: &str, at: usize) -> &str {
    let rest = &contents[at + 1..];
    let len = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '$')))
        .unwrap_or(rest.len());
    &rest[..len]
}

/// The end of the `<script>`/`<style>` element whose opening tag starts at
/// `at`, or `None` when the tag there is another one.
pub(crate) fn raw_text_end(contents: &str, at: usize) -> Option<usize> {
    let name = tag_name(contents, at);
    let tag = ["script", "style"]
        .into_iter()
        .find(|tag| name.eq_ignore_ascii_case(tag))?;
    let close = format!("</{tag}");
    Some(
        contents[at..]
            .find(&close)
            .map_or(contents.len(), |n| at + n + close.len()),
    )
}

/// Each component tag from byte `start` on, in order: the name `component`
/// gives its tag name (`None` for an HTML element) and where the tag name
/// is. A tag inside a `{…}` expression counts too.
pub(crate) fn component_tags(
    contents: &str,
    start: usize,
    component: impl Fn(&str) -> Option<String>,
) -> Vec<(String, Location)> {
    let mut found = Vec::new();
    let mut i = start;
    while let Some(next) = contents[i..].find('<') {
        let at = i + next;
        let rest = &contents[at..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(contents.len(), |n| at + n + 3);
            continue;
        }
        if let Some(end) = raw_text_end(contents, at) {
            i = end;
            continue;
        }
        let name = tag_name(contents, at);
        if let Some(component) = component(name) {
            found.push((component, location_at(contents, at + 1, name.len())));
        }
        i = at + 1;
    }
    found
}

/// A JSX-style component name: an uppercase first letter (`Card`) or a
/// member name (`UI.Card`). A lowercase name is an HTML element.
pub(crate) fn pascal_or_member(name: &str) -> Option<String> {
    let first = name.chars().next()?;
    let component =
        first.is_ascii_uppercase() || (name.contains('.') && first.is_ascii_alphabetic());
    (component && !name.ends_with('.')).then(|| name.to_string())
}

/// One `<script>` block: its body and its `lang` and `type` attributes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Script<'a> {
    pub(crate) body: Range<usize>,
    pub(crate) lang: Option<&'a str>,
    pub(crate) kind: Option<&'a str>,
}

/// Every `<script>` block of the file, in order. HTML comments and
/// `<style>` bodies are skipped.
pub(crate) fn scripts(contents: &str) -> Vec<Script<'_>> {
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(next) = contents[i..].find('<') {
        let at = i + next;
        if contents[at..].starts_with("<!--") {
            i = contents[at..]
                .find("-->")
                .map_or(contents.len(), |n| at + n + 3);
            continue;
        }
        let name = tag_name(contents, at);
        if name.eq_ignore_ascii_case("script") {
            let Some(open) = contents[at..].find('>').map(|n| at + n + 1) else {
                break;
            };
            let close = contents[open..]
                .find("</script")
                .map_or(contents.len(), |n| open + n);
            let attributes = &contents[at + 1 + name.len()..open - 1];
            found.push(Script {
                body: open..close,
                lang: lang(attributes),
                kind: attribute(attributes, "type"),
            });
            i = close;
            continue;
        }
        i = raw_text_end(contents, at).unwrap_or(at + 1);
    }
    found
}

/// The value of a `lang` attribute (`lang="ts"`, `lang='tsx'`).
pub(crate) fn lang(attributes: &str) -> Option<&str> {
    attribute(attributes, "lang")
}

/// The value of the attribute `name` (`name="v"`, `name='v'`, `name=v`).
fn attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=");
    let (at, _) = attributes
        .match_indices(&key)
        .find(|(at, _)| *at == 0 || attributes[..*at].ends_with(char::is_whitespace))?;
    let value = attributes[at + key.len()..].trim_start_matches(['"', '\'']);
    let end = value
        .find(|c: char| matches!(c, '"' | '\'' | '/' | '>') || c.is_whitespace())
        .unwrap_or(value.len());
    Some(&value[..end])
}
