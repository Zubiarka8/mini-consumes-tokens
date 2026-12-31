//! `LanguageParser` implementation for Markdown, via `tree-sitter-md`.
//!
//! Every parsed file is a note: one `SymbolKind::Module` symbol named after
//! the file stem (identity is the file path, carried by the index's `files`
//! row — a title, alias or basename never replaces it) spanning the whole
//! file, even when the file is empty or has no heading. ATX and Setext
//! headings become `Element` symbols nested by heading level (the grammar's
//! own `section` nesting covers ATX headings only), with `level` as written.
//! A top-level heading has no `parent`: its file path already scopes it to its
//! note, and tools treat parentless symbols as a file's top level. A heading's
//! range runs to the line before the next heading of equal or shallower level,
//! so its descendants are inside it.
//!
//! Relations come from a heading's text and from `paragraph` blocks, never
//! from fenced/indented code blocks or inline code spans (masked before
//! scanning). Text before the first heading, and every link in a heading-less
//! note, belongs to the note symbol. `[[Note]]` and `![[Note]]` are
//! `References` and `Imports` relations respectively (an embed transcludes
//! the target, a link only mentions it). A `|alias` suffix is dropped.
//!
//! Targets carry `RelationTarget` evidence so the index never picks by name:
//! a note part is a `Module` named by its stem, constrained to an exact path
//! when written as one (`folder/Note`, `./Note`, `../Note`, a `.md` suffix is
//! dropped; a path escaping the repository root is kept as its raw spelling
//! and stays unresolved). `[[Note#Heading]]` adds an `Element` relation
//! scoped to that note's file; `[[#Heading]]` scopes to the source note. A
//! heading is matched by its exact text (no slug or case folding), and only
//! the last segment of `A#B#C` is used; `#^block` anchors are not indexed.
//!
//! A leading YAML frontmatter block yields `tag:<t>`, `alias:<a>` and
//! `title:<t>` references from the note — only `title`, `aliases` and `tags`
//! in scalar, inline-list and `- item` forms; anything else is ignored and
//! never evaluated. Each `aliases` entry is also declared as an alias of the
//! note (`ParsedFile::symbol_aliases`), so a bare `[[Alias]]` or
//! `[[Alias#Heading]]` reaches that note by exact, case-sensitive text; a
//! name shared by several notes, or by one note's alias and another's stem,
//! is ambiguous, never picked. A `title` is never an alias, and a path link
//! never uses aliases.
//! `#tag`-like text in code is not indexed.
//!
//! A standard link (`[text](docs/a.md#part)`) or link reference definition
//! whose destination is a local `.md` path is a `References` relation to that
//! note, relative to the source note's folder (a leading `/` is the repository
//! root). `[text](#part)` references the heading of the source note with that
//! GitHub-style slug, qualified by its parent heading when the text repeats
//! and the parent tells it apart (else it is ambiguous). The anchor of a link
//! to another note is not resolved, because its headings are not known here.
//! URLs and other file types are ignored.
//!
//! Every text is valid Markdown, so a place the grammar cannot read (for
//! example two table delimiter rows in a row) never rejects the file: the
//! blocks around it are indexed. Only a NUL byte, a sign of binary content, is
//! a syntax error.
//!
//! Every paragraph (outside frontmatter) and every table header/body row is
//! a prose literal at its first line, through `LiteralCollector`'s filter,
//! dedup and caps, so `hybrid_search`'s exact-phrase mode finds body text.
//! Code blocks and headings (already symbols) are not literals. The shared
//! prose filter and limits apply, including truncation of long blocks.
//! Obsidian relations use hand-rolled text scanning, since `tree-sitter-md`'s
//! inline grammar has no concept of this Obsidian-specific syntax.

use std::borrow::Cow;
use std::collections::HashMap;

use mct_core::{
    LanguageParser, LiteralCollector, Location, ParseError, ParsedFile, RelationKind,
    RelationTarget, SourceFile, SymbolId, SymbolKind, SymbolRecord, SymbolRelation,
    MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::location;
use tree_sitter::{Node, Parser};

pub struct MarkdownParser;

impl LanguageParser for MarkdownParser {
    fn language_id(&self) -> &'static str {
        "markdown"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["md"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        if let Some(at) = file.contents.find('\0') {
            return Err(ParseError::Syntax {
                path: file.relative_path.clone(),
                line: file.contents[..at].matches('\n').count() as u32 + 1,
                message: "NUL byte in text".to_string(),
            });
        }
        // The grammar needs a line ending after a last-line heading, and a
        // byte order mark would hide the frontmatter.
        let source = file.contents.trim_start_matches('\u{feff}');
        let source = if source.is_empty() || source.ends_with('\n') {
            Cow::Borrowed(source)
        } else {
            Cow::Owned(format!("{source}\n"))
        };

        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_md::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_md::LANGUAGE.into())
            .expect("tree-sitter-md block grammar is statically valid");

        let tree = parser
            .parse(source.as_ref(), None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

        let mut walker = Walker::new(&file.relative_path, &source);
        let note = walker.push_note();
        walker.push_frontmatter_relations(note);
        walker.walk_document(tree.root_node(), note);
        Ok(walker.finish())
    }
}

/// An ATX heading's visible text is its `heading_content` field (the `inline`
/// node `tree-sitter-md` wraps the text in), a Setext heading's is its
/// `paragraph` content (one or more lines, joined by single spaces), both as
/// raw source text. Inline Markdown formatting (`**bold**`) is not stripped; an
/// ATX closing sequence (`## Title ##`) is, since it is not part of the text.
fn heading_text(heading: Node, source: &str) -> String {
    let text = heading
        .child_by_field_name("heading_content")
        .map(|n| n.utf8_text(source.as_bytes()).unwrap_or_default())
        .unwrap_or_default();
    let mut words: Vec<_> = text.split_whitespace().collect();
    if heading.kind() == "atx_heading" && words.last().is_some_and(|w| w.bytes().all(|b| b == b'#'))
    {
        words.pop();
    }
    words.join(" ")
}

/// A heading node's declared level (1..6): the `atx_hN_marker` child of an ATX
/// heading, or the `setext_h1/h2_underline` child of a Setext one.
fn heading_level(heading: Node) -> Option<u32> {
    let mut cursor = heading.walk();
    let marker = heading.named_children(&mut cursor).find(|child| {
        let kind = child.kind();
        (kind.starts_with("atx_h") && kind.ends_with("_marker"))
            || (kind.starts_with("setext_h") && kind.ends_with("_underline"))
    })?;
    marker
        .kind()
        .trim_start_matches("atx_h")
        .trim_start_matches("setext_h")
        .trim_end_matches("_marker")
        .trim_end_matches("_underline")
        .parse()
        .ok()
}

/// One `[[...]]`/`![[...]]` match: whether it was an embed, its
/// alias-stripped note part (`.md` dropped, empty when absent) and its
/// heading/anchor part.
struct WikiLink {
    embed: bool,
    note: String,
    heading: Option<String>,
}

fn is_escaped(text: &str, at: usize) -> bool {
    text[..at].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1
}

/// Extracts `[[WikiLink]]` and `![[Embed]]` links from raw text. A `|alias`
/// display suffix is stripped before splitting on the first `#`. A candidate
/// span that itself contains a nested `[[` is rejected as malformed and
/// skipped, resuming just past the *outer* `[[` so a well-formed inner link
/// is still found (`a [[ b [[Real]] c` yields `Real`).
fn scan_wikilinks(text: &str) -> Vec<WikiLink> {
    let mut links = Vec::new();
    let mut i = 0;
    // Kept while still ahead, so a run of unclosed `[[` stays linear.
    let mut close = 0;
    while let Some(start) = text[i..].find("[[") {
        let open_at = i + start;
        let open = open_at + 2;
        if is_escaped(text, open_at) {
            i = open;
            continue;
        }
        if close < open {
            let Some(rel_end) = text[open..].find("]]") else {
                break;
            };
            close = open + rel_end;
        }
        let raw = &text[open..close];
        if raw.contains("[[") {
            i = open;
            continue;
        }
        let identity = match raw.split_once('|') {
            Some((note, _)) => note.strip_suffix('\\').unwrap_or(note),
            None => raw,
        }
        .trim();
        if !identity.is_empty() {
            let (note, heading) = match identity.split_once('#') {
                Some((note, heading)) => (note, Some(heading)),
                None => (identity, None),
            };
            links.push(WikiLink {
                embed: open_at > 0
                    && text.as_bytes()[open_at - 1] == b'!'
                    && !is_escaped(text, open_at - 1),
                note: strip_md_extension(note.trim()),
                heading: heading.and_then(anchor_heading),
            });
        }
        i = close + 2;
    }
    links
}

/// The heading an anchor names: the last `#`-separated segment (`A#B#C` is
/// heading `C` of the note), trimmed. A `^block` id is not a heading.
fn anchor_heading(anchor: &str) -> Option<String> {
    let last = anchor.rsplit('#').next().unwrap_or("").trim();
    (!last.is_empty() && !last.starts_with('^')).then(|| last.to_string())
}

/// Strips a trailing `.md`/`.MD`/... suffix (case-insensitive) from a
/// wikilink's note part, so `[[Note]]` and `[[Note.md]]` are the same target.
/// Uses `str::get` rather than slicing by byte offset, which would panic on a
/// non-char boundary.
fn strip_md_extension(note: &str) -> String {
    let has_md_suffix = note
        .len()
        .checked_sub(3)
        .and_then(|i| note.get(i..))
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".md"));
    if has_md_suffix {
        note[..note.len() - 3].trim_end().to_string()
    } else {
        note.to_string()
    }
}

/// Lexically normalizes a `/`-separated path: drops empty and `.` segments
/// and resolves `..`. `None` when it climbs above the root.
fn normalize_path(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Longest link destination read, in bytes; keeps the scan linear.
const MAX_LINK_DESTINATION: usize = 1024;

/// The destinations of the standard inline links in `text`, nested ones
/// (`[![image](a.png)](b.md)`) included.
fn scan_link_destinations(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut open = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => open += 1,
            b']' if open > 0 => {
                open -= 1;
                if bytes.get(i + 1) == Some(&b'(') {
                    if let Some((destination, end)) = link_destination(text, i + 2) {
                        found.push(destination);
                        i = end;
                        continue;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// Reads the destination that starts at byte `from`, just after `](`: either
/// `<...>` or a run without spaces and with balanced parentheses. Returns it
/// unescaped, with the byte it ends at. `None` when neither `)` nor a title
/// follows.
fn link_destination(text: &str, from: usize) -> Option<(String, usize)> {
    let rest = text[from..].trim_start();
    let start = text.len() - rest.len();
    let angle = rest.starts_with('<');
    let mut destination = String::new();
    let mut parens = 0usize;
    let mut chars = rest.char_indices().skip(usize::from(angle)).peekable();
    let end = loop {
        let (at, c) = chars.next()?;
        if at > MAX_LINK_DESTINATION {
            return None;
        }
        match c {
            '\\' => {
                if let Some((_, escaped)) = chars.next_if(|(_, next)| next.is_ascii_punctuation()) {
                    destination.push(escaped);
                    continue;
                }
            }
            '>' if angle => break at + 1,
            '<' | '\n' if angle => return None,
            _ if angle => {}
            ')' if parens == 0 => break at,
            ')' => parens -= 1,
            '(' => parens += 1,
            c if c.is_whitespace() => break at,
            _ => {}
        }
        destination.push(c);
    };
    let closed = rest[end..].trim_start().starts_with([')', '"', '\'', '(']);
    (parens == 0 && closed).then_some((destination, start + end))
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |at: usize| (*bytes.get(at)? as char).to_digit(16);
        match (bytes[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (byte, ..) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// The anchor GitHub gives a heading: its visible text (a link without its
/// destination) in lowercase, spaces as `-`, punctuation dropped.
fn slug(heading: &str) -> String {
    let mut text = String::new();
    let mut from = 0;
    while let Some(at) = heading[from..].find("](").map(|i| from + i) {
        text.push_str(&heading[from..at]);
        from = link_destination(heading, at + 2)
            .and_then(|(_, end)| Some(end + heading[end..].find(')')? + 1))
            .unwrap_or(at + 2);
    }
    text.push_str(&heading[from..]);
    text.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || matches!(c, '-' | '_') => Some(c),
            _ => None,
        })
        .collect()
}

/// The heading (by position) each anchor of a document names. A slug already
/// taken gets the first free `-1`, `-2`... suffix, as GitHub numbers them:
/// `Foo`, `Foo 1`, `Foo` are `foo`, `foo-1`, `foo-2`.
fn heading_slugs<'t>(headings: impl Iterator<Item = &'t str>) -> HashMap<String, usize> {
    let mut slugs = HashMap::new();
    // The last suffix tried for each slug, taken ones included.
    let mut last: HashMap<String, u32> = HashMap::new();
    for (at, heading) in headings.enumerate() {
        let base = slug(heading);
        let mut unique = base.clone();
        let mut n = last.get(&base).copied().unwrap_or(0);
        while last.contains_key(&unique) {
            n += 1;
            unique = format!("{base}-{n}");
        }
        last.insert(base, n);
        last.entry(unique.clone()).or_insert(0);
        slugs.insert(unique, at);
    }
    slugs
}

/// What the note part of a link names, as far as the text alone proves.
enum NoteRef {
    /// No note part (`[[#Heading]]`): the source note itself.
    Source,
    /// A bare name: the note's stem, whichever folder it lives in.
    Bare(String),
    /// A path (`folder/Note`, `./Note`, `../Note`) normalized to a file path.
    Path { stem: String, path: String },
    /// A path that climbs above the repository root; kept as raw spelling.
    Escapes(String),
}

fn note_ref(note: &str, source_dir: &str) -> NoteRef {
    if note.is_empty() {
        return NoteRef::Source;
    }
    let relative = note.starts_with("./") || note.starts_with("../");
    if !relative && !note.contains('/') {
        return NoteRef::Bare(note.to_string());
    }
    let joined = if relative && !source_dir.is_empty() {
        format!("{source_dir}/{note}")
    } else {
        note.to_string()
    };
    match normalize_path(&joined) {
        Some(path) if !path.is_empty() => {
            let stem = path.rsplit('/').next().unwrap_or(&path).to_string();
            NoteRef::Path {
                stem,
                path: format!("{path}.md"),
            }
        }
        _ => NoteRef::Escapes(note.to_string()),
    }
}

/// Blanks out inline code spans (a run of N backticks through the next run of
/// exactly N) with spaces, keeping the text's length, so a link or tag inside
/// code is never scanned. An unclosed run is literal text.
fn mask_code_spans(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut masked = chars.clone();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '`' {
            i += 1;
            continue;
        }
        let run = chars[i..].iter().take_while(|c| **c == '`').count();
        if chars[..i].iter().rev().take_while(|&&c| c == '\\').count() % 2 == 1 {
            i += run;
            continue;
        }
        let mut j = i + run;
        let mut close = None;
        while j < chars.len() {
            if chars[j] == '`' {
                let r = chars[j..].iter().take_while(|c| **c == '`').count();
                if r == run {
                    close = Some(j + r);
                    break;
                }
                j += r;
            } else {
                j += 1;
            }
        }
        match close {
            Some(end) => {
                masked[i..end].iter_mut().for_each(|c| *c = ' ');
                i = end;
            }
            None => i += run,
        }
    }
    masked.into_iter().collect()
}

/// Extracts `#tag` occurrences from raw text, each returned as its bare name.
/// A `#` only starts a tag when preceded by start-of-text or whitespace — this
/// keeps a URL fragment like `.../page#section` from being a tag. A candidate
/// that is entirely ASCII digits (`#123`) is rejected (issue/PR references,
/// not tags). The character class is Unicode-broad (`char::is_alphanumeric`,
/// `_`, `/`, `-`), like real Obsidian tagging.
fn scan_tags(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tags = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let at_boundary = i == 0 || chars[i - 1].is_whitespace();
        if chars[i] == '#' && at_boundary {
            let start = i + 1;
            let mut end = start;
            while end < chars.len() && is_tag_char(chars[end]) {
                end += 1;
            }
            if end > start {
                let candidate = &chars[start..end];
                if !candidate.iter().all(|c| c.is_ascii_digit()) {
                    tags.push(candidate.iter().collect());
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    tags
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '/' | '-')
}

/// The safe frontmatter subset: `title`, `aliases` and `tags`, each with the
/// 1-based line it was read from.
#[derive(Default)]
struct Frontmatter {
    /// 1-based line of the closing delimiter; 0 when there is no frontmatter.
    end_line: u32,
    title: Option<(String, u32)>,
    aliases: Vec<(String, u32)>,
    tags: Vec<(String, u32)>,
}

const MAX_FRONTMATTER_ITEMS: usize = 64;

/// Reads an optional `---` ... `---` (or `...`) block at the very start of the
/// document. Never evaluates anything: a key outside the subset, a nested map
/// or an unreadable value is skipped, and an unterminated block is not
/// frontmatter at all.
fn parse_frontmatter(source: &str) -> Frontmatter {
    let mut lines = source.lines().enumerate();
    if lines.next().map(|(_, l)| l.trim_end()) != Some("---") {
        return Frontmatter::default();
    }
    let body: Vec<(usize, &str)> = lines.collect();
    let Some(end) = body
        .iter()
        .position(|(_, l)| matches!(l.trim_end(), "---" | "..."))
    else {
        return Frontmatter::default();
    };
    let mut fm = Frontmatter {
        end_line: body[end].0 as u32 + 1,
        ..Default::default()
    };
    let mut i = 0;
    while i < end {
        let (idx, line) = body[i];
        i += 1;
        let line_no = idx as u32 + 1;
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.starts_with([' ', '\t', '-']) {
            continue;
        }
        let key = key.trim();
        if !matches!(key, "title" | "aliases" | "tags") {
            continue;
        }
        let value = uncomment(value.trim());
        let mut items: Vec<String> = Vec::new();
        if value.is_empty() {
            while i < end {
                let item = uncomment(body[i].1.trim());
                if item.is_empty() {
                    i += 1;
                    continue;
                }
                match item.strip_prefix('-') {
                    Some(rest) => {
                        items.push(unquote(rest.trim()));
                        i += 1;
                    }
                    _ => break,
                }
            }
        } else if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            let mut start = 0;
            for (comma, _) in unquoted_chars(inner).filter(|(_, c)| *c == ',') {
                items.push(unquote(&inner[start..comma]));
                start = comma + 1;
            }
            items.push(unquote(&inner[start..]));
        } else {
            items.push(unquote(value));
        }
        items.retain(|s| !s.is_empty());
        match key {
            "title" => {
                if let Some(first) = items.into_iter().next() {
                    fm.title = Some((first, line_no));
                }
            }
            "aliases" => fm.aliases.extend(
                items
                    .into_iter()
                    .map(|a| (a, line_no))
                    .take(MAX_FRONTMATTER_ITEMS),
            ),
            _ => {
                let tags = items
                    .into_iter()
                    .flat_map(|t| {
                        t.split([',', ' '])
                            .map(|p| p.trim_start_matches('#').to_string())
                            .collect::<Vec<_>>()
                    })
                    .filter(|t| {
                        !t.is_empty()
                            && t.chars().all(is_tag_char)
                            && !t.chars().all(|c| c.is_ascii_digit())
                    });
                fm.tags
                    .extend(tags.map(|t| (t, line_no)).take(MAX_FRONTMATTER_ITEMS));
            }
        }
    }
    fm
}

/// The characters of a YAML value outside its quoted strings. A quote only
/// opens a string at the start of an item, so `Don't` is plain text.
fn unquoted_chars(value: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quote = None;
    let mut item_start = true;
    value.char_indices().filter(move |&(_, c)| {
        if quote.is_some() {
            if quote == Some(c) {
                quote = None;
            }
            return false;
        }
        if item_start && matches!(c, '"' | '\'') {
            quote = Some(c);
            item_start = false;
            return false;
        }
        item_start = matches!(c, '[' | ',') || (item_start && (c == '-' || c.is_whitespace()));
        true
    })
}

/// Drops a trailing YAML ` # comment`. `#tag` is kept: people write it for
/// tags, although YAML reads it as a comment.
fn uncomment(value: &str) -> &str {
    let comment = unquoted_chars(value).find(|&(at, c)| {
        c == '#'
            && (at == 0 || value[..at].ends_with([' ', '\t']))
            && !value[at + 1..].starts_with(is_tag_char)
    });
    comment.map_or(value, |(at, _)| value[..at].trim_end())
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = s.strip_prefix(quote).and_then(|r| r.strip_suffix(quote)) {
            return inner.to_string();
        }
    }
    s.to_string()
}

/// Appends, in document order, every block-level node under `node`, looking
/// through `section` wrappers and unreadable stretches. `tree-sitter-md` nests sections for ATX
/// headings only (a Setext heading does not open one), so the heading
/// hierarchy is rebuilt from heading levels instead of from that nesting.
fn flatten_blocks<'t>(node: Node<'t>, depth: u32, out: &mut Vec<Node<'t>>) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "section" || child.is_error() {
            flatten_blocks(child, depth + 1, out);
        } else {
            out.push(child);
        }
    }
}

struct Walker<'a> {
    source: &'a str,
    /// Repository-relative path of the note being parsed (also its identity).
    note_path: String,
    note_dir: String,
    note_name: String,
    frontmatter: Frontmatter,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    symbol_aliases: Vec<mct_core::SymbolAlias>,
    literals: LiteralCollector,
    /// Every heading's text in document order, with its symbol; one inside a
    /// block quote or a list has none, but takes a slug like the others.
    headings: Vec<(String, Option<SymbolId>)>,
    /// `[text](#slug)` links, resolved once every heading is known.
    own_anchors: Vec<(SymbolId, String, Location)>,
    next_id: SymbolId,
}

impl<'a> Walker<'a> {
    fn new(path: &str, source: &'a str) -> Self {
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
        Self {
            source,
            note_path: path.to_string(),
            note_dir: dir.to_string(),
            note_name: strip_md_extension(file),
            frontmatter: parse_frontmatter(source),
            symbols: Vec::new(),
            relations: Vec::new(),
            relation_targets: Vec::new(),
            symbol_aliases: Vec::new(),
            literals: LiteralCollector::default(),
            headings: Vec::new(),
            own_anchors: Vec::new(),
            next_id: 0,
        }
    }

    fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
        level: Option<u32>,
    ) -> SymbolId {
        let id = self.next_id;
        self.next_id += 1;
        self.symbols.push(SymbolRecord {
            id,
            name,
            kind,
            location,
            parent,
            level,
        });
        id
    }

    /// The note's own `Module` symbol, spanning the whole file.
    fn push_note(&mut self) -> SymbolId {
        let location = Location {
            line: 1,
            column: 1,
            byte_len: self.source.len() as u32,
            end_line: Some(self.source.lines().count().max(1) as u32),
        };
        self.push_symbol(
            self.note_name.clone(),
            SymbolKind::Module,
            location,
            None,
            None,
        )
    }

    fn push_relation(
        &mut self,
        from: SymbolId,
        kind: RelationKind,
        to_name: String,
        location: Location,
        target: Option<RelationTarget>,
    ) {
        if let Some(mut target) = target {
            target.relation = self.relations.len();
            self.relation_targets.push(target);
        }
        self.relations.push(SymbolRelation {
            from,
            kind,
            to_name,
            location,
        });
    }

    /// `tag:`/`alias:`/`title:` references from the note for its frontmatter.
    fn push_frontmatter_relations(&mut self, note: SymbolId) {
        let fm = std::mem::take(&mut self.frontmatter);
        self.symbol_aliases
            .extend(fm.aliases.iter().map(|(name, _)| mct_core::SymbolAlias {
                symbol: note,
                name: name.clone(),
            }));
        let site = |line: u32| Location {
            line,
            column: 1,
            byte_len: 0,
            end_line: None,
        };
        let entries = fm
            .title
            .iter()
            .map(|(v, l)| (format!("title:{v}"), *l))
            .chain(fm.aliases.iter().map(|(v, l)| (format!("alias:{v}"), *l)))
            .chain(fm.tags.iter().map(|(v, l)| (format!("tag:{v}"), *l)));
        for (to_name, line) in entries {
            self.push_relation(note, RelationKind::References, to_name, site(line), None);
        }
        self.frontmatter.end_line = fm.end_line;
    }

    /// Scans `text` (code spans masked) for links, embeds and `#tag`s and
    /// records each as a relation from `from`. `loc` is the whole containing
    /// block's location — relations are block-granular, not exact-span.
    fn push_relations_from_text(&mut self, from: SymbolId, text: &str, loc: Location) {
        let text = mask_code_spans(text);
        for link in scan_wikilinks(&text) {
            let kind = if link.embed {
                RelationKind::Imports
            } else {
                RelationKind::References
            };
            let (note_target, heading_scope) = match note_ref(&link.note, &self.note_dir) {
                NoteRef::Source => (None, (Some(self.note_path.clone()), None)),
                NoteRef::Bare(name) => (Some((name.clone(), None)), (None, Some(name))),
                NoteRef::Path { stem, path } => {
                    (Some((stem, Some(path.clone()))), (Some(path), None))
                }
                NoteRef::Escapes(raw) => {
                    (Some((raw.clone(), Some(raw.clone()))), (Some(raw), None))
                }
            };
            if let Some((name, path)) = note_target {
                let target = RelationTarget {
                    path,
                    kind: Some(SymbolKind::Module),
                    ..Default::default()
                };
                self.push_relation(from, kind, name, loc, Some(target));
            }
            if let Some(heading) = link.heading {
                let target = RelationTarget {
                    path: heading_scope.0,
                    target_module: heading_scope.1,
                    kind: Some(SymbolKind::Element),
                    ..Default::default()
                };
                self.push_relation(from, kind, heading, loc, Some(target));
            }
        }
        for destination in scan_link_destinations(&text) {
            self.push_link(from, &destination, loc);
        }
        for tag in scan_tags(&text) {
            self.push_relation(
                from,
                RelationKind::References,
                format!("tag:{tag}"),
                loc,
                None,
            );
        }
    }

    /// Records a standard link's destination when it is a local note, or a
    /// heading of this one.
    fn push_link(&mut self, from: SymbolId, destination: &str, loc: Location) {
        let (path, anchor) = destination.split_once('#').unwrap_or((destination, ""));
        let path = path.split('?').next().unwrap_or_default();
        let has_scheme = path
            .split('/')
            .next()
            .is_some_and(|first| first.contains(':'));
        if has_scheme || path.starts_with("//") {
            return;
        }
        let Some(path) = percent_decode(path) else {
            return;
        };
        if path.is_empty() {
            if let Some(anchor) = percent_decode(anchor).filter(|a| !a.is_empty()) {
                self.own_anchors.push((from, anchor, loc));
            }
            return;
        }
        if strip_md_extension(&path) == path {
            return;
        }
        let joined = if path.starts_with('/') {
            path.clone()
        } else {
            format!("{}/{path}", self.note_dir)
        };
        // A path that leaves the repository keeps its raw spelling, as in
        // `NoteRef::Escapes`.
        let (name, path) = match normalize_path(&joined) {
            Some(full) => {
                let file = full.rsplit('/').next().unwrap_or(&full);
                (strip_md_extension(file), full)
            }
            None => (path.clone(), path),
        };
        let target = RelationTarget {
            path: Some(path),
            kind: Some(SymbolKind::Module),
            ..Default::default()
        };
        self.push_relation(from, RelationKind::References, name, loc, Some(target));
    }

    /// References the heading each `[text](#slug)` link names. An anchor no
    /// heading symbol has (an HTML `id`, a heading in a block quote) is dropped.
    ///
    /// A relation names its target by text, so a repeated heading is told
    /// apart by its parent when only one with that parent exists. Otherwise
    /// the relation stays ambiguous between the headings with that text.
    fn resolve_own_anchors(&mut self) {
        let anchors = std::mem::take(&mut self.own_anchors);
        if anchors.is_empty() {
            return;
        }
        let headings = std::mem::take(&mut self.headings);
        let slugs = heading_slugs(headings.iter().map(|(text, _)| text.as_str()));
        // How many headings have each text, and each text under each parent.
        let mut named: HashMap<&str, u32> = HashMap::new();
        let mut placed: HashMap<(&str, &str), u32> = HashMap::new();
        for symbol in &self.symbols {
            if symbol.kind == SymbolKind::Element {
                *named.entry(&symbol.name).or_default() += 1;
                if let Some(parent) = &symbol.parent {
                    *placed.entry((&symbol.name, parent)).or_default() += 1;
                }
            }
        }
        let mut found = Vec::new();
        for (from, anchor, loc) in anchors {
            let target = slugs
                .get(&anchor)
                .and_then(|&at| headings[at].1)
                .and_then(|id| self.symbols.get(id as usize))
                .filter(|symbol| !symbol.name.is_empty());
            if let Some(symbol) = target {
                let name = symbol.name.as_str();
                let qualifier = symbol.parent.clone().filter(|parent| {
                    named.get(name) > Some(&1) && placed.get(&(name, parent.as_str())) == Some(&1)
                });
                found.push((from, symbol.name.clone(), qualifier, loc));
            }
        }
        for (from, name, qualifier, loc) in found {
            let target = RelationTarget {
                path: Some(self.note_path.clone()),
                qualifier,
                kind: Some(SymbolKind::Element),
                ..Default::default()
            };
            self.push_relation(from, RelationKind::References, name, loc, Some(target));
        }
    }

    /// Walks the document's blocks in order. A heading closes every open
    /// heading of equal or shallower level and becomes a child of the nearest
    /// shallower one (or of the note); other blocks belong to the innermost
    /// open heading, or to the note before the first heading.
    fn walk_document(&mut self, root: Node, note: SymbolId) {
        let mut blocks = Vec::new();
        flatten_blocks(root, 0, &mut blocks);
        // (level, symbol id, name) of the open headings, shallowest first.
        let mut open: Vec<(u32, SymbolId, String)> = Vec::new();
        // Per heading symbol: (id, level, start row, start byte), for its range.
        let mut starts: Vec<(SymbolId, u32, usize, usize)> = Vec::new();
        for block in blocks {
            match block.kind() {
                "atx_heading" | "setext_heading" => {
                    let level = heading_level(block).unwrap_or(1);
                    while open.last().is_some_and(|(l, _, _)| *l >= level) {
                        open.pop();
                    }
                    let parent = open.last().map(|(_, _, n)| n.clone());
                    let name = heading_text(block, self.source);
                    let heading_loc = location(block);
                    let id = self.push_symbol(
                        name.clone(),
                        SymbolKind::Element,
                        heading_loc,
                        parent,
                        Some(level),
                    );
                    self.push_relations_from_text(id, &name, heading_loc);
                    self.headings.push((name.clone(), Some(id)));
                    starts.push((id, level, block.start_position().row, block.start_byte()));
                    open.push((level, id, name));
                }
                _ => {
                    let owner = open.last().map_or(note, |(_, id, _)| *id);
                    self.scan_paragraphs(block, owner, 0);
                }
            }
        }
        // A section runs to the line before the next heading of equal or
        // shallower level (so it contains its descendants), else to the end.
        let total_lines = self.source.lines().count().max(1) as u32;
        for (i, &(id, level, _, start_byte)) in starts.iter().enumerate() {
            let next = starts[i + 1..].iter().find(|(_, l, _, _)| *l <= level);
            let (end_line, end_byte) = match next {
                Some(&(_, _, row, byte)) => (row as u32, byte),
                None => (total_lines, self.source.len()),
            };
            if let Some(symbol) = self.symbols.get_mut(id as usize) {
                symbol.location.end_line = Some(end_line.max(symbol.location.line));
                symbol.location.byte_len = end_byte.saturating_sub(start_byte) as u32;
            }
        }
        self.resolve_own_anchors();
    }

    /// Scans paragraphs and table cells as owned by `owner`, and keeps each
    /// paragraph and table row as a prose literal.
    fn scan_paragraphs(&mut self, node: Node, owner: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        let kind = node.kind();
        if matches!(kind, "fenced_code_block" | "indented_code_block") {
            return;
        }
        if matches!(kind, "atx_heading" | "setext_heading") {
            self.headings.push((heading_text(node, self.source), None));
        }
        if kind == "link_reference_definition" {
            let mut cursor = node.walk();
            let destination = node
                .named_children(&mut cursor)
                .find(|child| child.kind() == "link_destination")
                .and_then(|child| child.utf8_text(self.source.as_bytes()).ok());
            if let Some(destination) = destination {
                let destination = destination.trim_start_matches('<').trim_end_matches('>');
                self.push_link(owner, destination, location(node));
            }
            return;
        }
        if matches!(kind, "paragraph" | "pipe_table_header" | "pipe_table_row") {
            let row = node.start_position().row as u32;
            if row >= self.frontmatter.end_line {
                let text = node.utf8_text(self.source.as_bytes()).unwrap_or_default();
                self.literals.push(text, row + 1);
                if kind == "paragraph" {
                    self.push_relations_from_text(owner, text, location(node));
                } else {
                    let mut cursor = node.walk();
                    for cell in node.named_children(&mut cursor) {
                        let text = cell.utf8_text(self.source.as_bytes()).unwrap_or_default();
                        self.push_relations_from_text(owner, text, location(cell));
                    }
                }
            }
            return;
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.scan_paragraphs(child, owner, depth + 1);
        }
    }

    fn finish(self) -> ParsedFile {
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            literals: self.literals.finish(),
            symbol_aliases: self.symbol_aliases,
            ..ParsedFile::default()
        }
    }
}
