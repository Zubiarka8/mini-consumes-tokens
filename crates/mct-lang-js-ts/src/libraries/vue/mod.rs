//! Vue single-file components (`.vue`): `<script>` and `<script setup>`
//! blocks, a `<template>`, and `<style>` blocks.
//!
//! The script blocks are parsed together, over the file with every other
//! byte blanked ([`scripts_only`]), so their symbols keep the file's own
//! lines and columns. The grammar is TypeScript, which also reads plain
//! JavaScript, or TSX when a block says `lang="tsx"` or `lang="jsx"`.
//!
//! The template is scanned, not parsed:
//!
//! - A component tag is a `Renders` from the file's module symbol:
//!   PascalCase (`<MyButton>`), a member name (`<Form.Item>`), or
//!   kebab-case (`<my-button>`, recorded as `MyButton`, the name Vue
//!   resolves it to). Vue's built-in components (`<Transition>`,
//!   `<KeepAlive>`, `<Teleport>`, `<Suspense>`, `<component>`, `<slot>`)
//!   are not.
//! - An identifier in a template expression (`{{ … }}`, or the value of a
//!   directive: `v-…`, `:prop`, `@event`, `#slot`) that names a
//!   file-level declaration of the script is a `References` to it from
//!   the module ([`template_names`]). That is how `<script setup>` hands a
//!   binding to its template. Member names (`user.name`) and object keys
//!   (`{ active: on }`) are not.
//!
//! The compiler macros of `<script setup>` (`defineProps`, `defineEmits`…)
//! are external when the file binds them nowhere.
//!
//! Not read: `<script src="…">` and `<template src="…">`, templates in
//! another language (`lang="pug"`), components registered globally
//! (`app.component(…)`) or under an alias (`components: { Alias: X }`),
//! and names a template expression reaches through a string
//! (`:is="'MyButton'"`).

use std::ops::Range;

use crate::template;

/// The `<script setup>` compiler macros of Vue 3.3+ (Vue's SFC syntax
/// specification and `<script setup>` guide, checked 2026-11-28).
pub(crate) const COMPILER_MACROS: &[&str] = &[
    "defineEmits",
    "defineExpose",
    "defineModel",
    "defineOptions",
    "defineProps",
    "defineSlots",
    "withDefaults",
];

/// Vue's built-in components, by the name a tag resolves to.
const BUILT_INS: &[&str] = &[
    "Component",
    "KeepAlive",
    "Slot",
    "Suspense",
    "Teleport",
    "Transition",
    "TransitionGroup",
];

/// One `<script>` block: its body and its `lang` attribute.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Script<'a> {
    pub(crate) body: Range<usize>,
    pub(crate) lang: Option<&'a str>,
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
        let name = template::tag_name(contents, at);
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
            });
            i = close;
            continue;
        }
        i = template::raw_text_end(contents, at).unwrap_or(at + 1);
    }
    found
}

/// The value of a `lang` attribute (`lang="ts"`, `lang='tsx'`).
fn lang(attributes: &str) -> Option<&str> {
    let (at, _) = attributes
        .match_indices("lang=")
        .find(|(at, _)| attributes[..*at].ends_with(char::is_whitespace) || *at == 0)?;
    let value = attributes[at + "lang=".len()..].trim_start_matches(['"', '\'']);
    let end = value
        .find(|c: char| matches!(c, '"' | '\'' | '/' | '>') || c.is_whitespace())
        .unwrap_or(value.len());
    Some(&value[..end])
}

/// `contents` with everything but the script bodies blanked, keeping every
/// line break: the code a `.vue` file declares.
pub(crate) fn scripts_only(contents: &str, scripts: &[Script]) -> String {
    let keep: Vec<_> = scripts.iter().map(|s| s.body.clone()).collect();
    mct_tree_sitter::mask(contents, &keep)
}

/// TSX when a block holds JSX, TypeScript otherwise.
pub(crate) fn grammar(scripts: &[Script]) -> tree_sitter::Language {
    if scripts
        .iter()
        .any(|s| matches!(s.lang, Some("tsx" | "jsx")))
    {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }
}

/// Each component tag of the template, in order: the component's name and
/// where its tag name is.
pub(crate) fn template_components(contents: &str) -> Vec<(String, mct_core::Location)> {
    template::component_tags(contents, 0, component)
}

/// The component a tag names, or `None` for an HTML element or a built-in.
fn component(tag: &str) -> Option<String> {
    let first = tag.chars().next()?;
    let name = if first.is_ascii_lowercase() && tag.contains('-') && !tag.contains('.') {
        pascal_case(tag)
    } else {
        template::pascal_or_member(tag)?
    };
    (!BUILT_INS.contains(&name.as_str())).then_some(name)
}

/// `my-button` as `MyButton`.
fn pascal_case(kebab: &str) -> String {
    kebab
        .split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect()
}

/// Every identifier read in a template expression, in order, with where it
/// is. Member names and object-literal keys are left out.
pub(crate) fn template_names(contents: &str) -> Vec<(String, mct_core::Location)> {
    expressions(contents)
        .into_iter()
        .flat_map(|range| identifiers(contents, range))
        .map(|(at, name)| {
            (
                name.to_string(),
                template::location_at(contents, at, name.len()),
            )
        })
        .collect()
}

/// The byte ranges of the template's expressions: `{{ … }}` bodies and
/// directive values.
fn expressions(contents: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < contents.len() {
        let rest = &contents[i..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(contents.len(), |n| i + n + 3);
        } else if rest.starts_with("{{") {
            let end = rest.find("}}").map_or(contents.len(), |n| i + n);
            ranges.push(i + 2..end);
            i = (end + 2).min(contents.len());
        } else if rest.starts_with('<') {
            let name = template::tag_name(contents, i);
            if let Some(end) = template::raw_text_end(contents, i) {
                i = end;
            } else if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                i = directive_values(contents, i + 1 + name.len(), &mut ranges);
            } else {
                i += 1;
            }
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    ranges
}

/// Reads a tag's attributes from byte `from` to its `>`, adding the value
/// of each directive to `ranges`. Returns where the tag ends.
fn directive_values(contents: &str, from: usize, ranges: &mut Vec<Range<usize>>) -> usize {
    let bytes = contents.as_bytes();
    let len = bytes.len();
    let skip_space = |mut i: usize| {
        while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        i
    };
    let mut i = from;
    loop {
        i = skip_space(i);
        if i >= len {
            return len;
        }
        if bytes[i] == b'>' {
            return i + 1;
        }
        let start = i;
        while i < len && !(bytes[i].is_ascii_whitespace() || matches!(bytes[i], b'=' | b'>' | b'/'))
        {
            i += 1;
        }
        let name = &contents[start..i];
        let directive = name.starts_with("v-") || name.starts_with([':', '@', '#']);
        let mut j = i;
        while j < len && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j < len && bytes[j] == b'=' {
            j += 1;
            while j < len && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let value = match bytes.get(j) {
                Some(&quote @ (b'"' | b'\'')) => {
                    let end = contents[j + 1..]
                        .find(quote as char)
                        .map_or(len, |n| j + 1 + n);
                    i = (end + 1).min(len);
                    j + 1..end
                }
                _ => {
                    let end = contents[j..]
                        .find(|c: char| c.is_whitespace() || c == '>')
                        .map_or(len, |n| j + n);
                    i = end;
                    j..end
                }
            };
            if directive {
                ranges.push(value);
            }
        }
        if i == start {
            i += 1;
        }
    }
}

/// The identifiers read in an expression, with their byte offsets: not
/// inside a string, not after a `.`, and not an object key.
fn identifiers(contents: &str, range: Range<usize>) -> Vec<(usize, &str)> {
    let bytes = contents.as_bytes();
    let is_start = |b: u8| b.is_ascii_alphabetic() || matches!(b, b'_' | b'$');
    let is_part = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$');
    let neighbour = |mut i: usize, step: isize| -> Option<u8> {
        loop {
            i = i.checked_add_signed(step)?;
            if !range.contains(&i) {
                return None;
            }
            if !bytes[i].is_ascii_whitespace() {
                return Some(bytes[i]);
            }
        }
    };
    let mut found = Vec::new();
    let mut i = range.start;
    while i < range.end {
        let b = bytes[i];
        if matches!(b, b'\'' | b'"' | b'`') {
            i += 1;
            while i < range.end && bytes[i] != b {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else if is_start(b) {
            let start = i;
            while i < range.end && is_part(bytes[i]) {
                i += 1;
            }
            let before = neighbour(start, -1);
            let key = matches!(before, Some(b'{' | b',')) && neighbour(i - 1, 1) == Some(b':');
            if before != Some(b'.') && !key {
                found.push((start, &contents[start..i]));
            }
        } else if b.is_ascii_digit() {
            while i < range.end && is_part(bytes[i]) {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests;
