//! Conditional compilation. The grammar has no preprocessor: it reads the
//! first branch of every `#if` and skips the others, so a declaration under
//! `#else` would vanish from the index. [`parse_tree`] blanks the directives
//! first, keeping every byte offset and line:
//!
//! - every branch stays when each one holds whole declarations or
//!   statements, since any of them can be the one that is compiled;
//! - only the first stays when they split a construct (two headers for one
//!   body), as keeping both would read as neither.
//!
//! A file has one `namespace X;`, so of several under conditions the first
//! stays. Conditions are never evaluated, so `#if false` counts as a first branch.

use std::borrow::Cow;
use std::ops::Range;
use tree_sitter::{Parser, Tree};

/// Parses `source`; names and text are read from `source` itself. A tree with
/// errors is the one of the untouched source.
pub(crate) fn parse_tree(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    #[allow(clippy::expect_used)]
    // SAFETY: `tree_sitter_c_sharp::LANGUAGE` is a statically linked
    // grammar compiled into this binary; `set_language` only fails on an
    // ABI mismatch between the grammar and this `tree-sitter` version,
    // which Cargo.lock pins at build time — it never depends on the
    // content of an indexed repo.
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("tree-sitter-c-sharp grammar is statically valid");
    if let Cow::Owned(masked) = mask_directives(source) {
        let tree = parser.parse(&masked, None)?;
        if !tree.root_node().has_error() {
            return Some(tree);
        }
    }
    parser.parse(source, None)
}

/// A position in the code: the innermost open bracket (an index into
/// `Scan::brackets`) and the last byte that is no space, comment or directive.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    bracket: usize,
    last: u8,
}

/// An `#if` whose `#endif` is still ahead.
struct Group {
    entry: Place,
    /// Where the first branch ended, once an `#else` or `#elif` closed it.
    first_end: Option<Place>,
    /// Where the current branch starts.
    branch: usize,
    /// The branches after the first.
    others: Vec<Range<usize>>,
    whole: bool,
}

struct Scan {
    /// Every bracket opened so far with the index of the one around it. A
    /// closed bracket's index is never reused, so two equal indexes mean the
    /// code between them is balanced. Index 0 is the file itself.
    brackets: Vec<(u8, usize)>,
    place: Place,
    groups: Vec<Group>,
    blanks: Vec<Range<usize>>,
    /// Whether a file-scoped `namespace X;` was read.
    namespace: bool,
}

/// `source` without its conditional directives and the branches that cannot
/// be kept; borrowed when there is nothing to blank or the directives do not
/// pair up.
fn mask_directives(source: &str) -> Cow<'_, str> {
    if !source.contains('#') {
        return Cow::Borrowed(source);
    }
    let bytes = source.as_bytes();
    let mut scan = Scan {
        brackets: vec![(b'{', 0)],
        place: Place {
            bracket: 0,
            last: b';',
        },
        groups: Vec::new(),
        blanks: Vec::new(),
        namespace: false,
    };
    let mut at = if source.starts_with('\u{feff}') { 3 } else { 0 };
    let mut line_start = true;
    while let Some(&byte) = bytes.get(at) {
        if byte == b'#' && line_start {
            let end = line_end(bytes, at);
            if scan.directive(source, at..end).is_none() {
                return Cow::Borrowed(source);
            }
            at = end;
            continue;
        }
        if byte.is_ascii_whitespace() {
            line_start |= byte == b'\n';
            at += 1;
            continue;
        }
        let rest = bytes.get(at..).unwrap_or_default();
        if line_start && rest.starts_with(b"namespace ") {
            let line = at..line_end(bytes, at);
            let ends = rest.iter().find(|b| matches!(b, b';' | b'{' | b'\n'));
            if ends == Some(&b';') {
                if scan.namespace {
                    scan.blanks.push(line);
                }
                scan.namespace = true;
            }
        }
        line_start = false;
        if rest.starts_with(b"//") {
            at = line_end(bytes, at);
            continue;
        }
        if rest.starts_with(b"/*") {
            at = find(bytes, at + 2, b"*/");
            continue;
        }
        at = match byte {
            b'"' => string_end(bytes, at),
            b'\'' => quoted_end(bytes, at),
            _ => at + 1,
        };
        scan.code(byte);
    }
    if !scan.groups.is_empty() || scan.blanks.is_empty() {
        return Cow::Borrowed(source);
    }
    blank(source, scan.blanks).map_or(Cow::Borrowed(source), Cow::Owned)
}

impl Scan {
    fn code(&mut self, byte: u8) {
        self.place.last = byte;
        match byte {
            b'(' | b'[' | b'{' => {
                self.brackets.push((byte, self.place.bracket));
                self.place.bracket = self.brackets.len() - 1;
            }
            b')' | b']' | b'}' => {
                self.place.bracket = self.innermost().1;
            }
            _ => {}
        }
    }

    fn innermost(&self) -> (u8, usize) {
        self.brackets
            .get(self.place.bracket)
            .copied()
            .unwrap_or((b'{', 0))
    }

    /// Reads the directive on `line`. `None` when it has no `#if` to match.
    fn directive(&mut self, source: &str, line: Range<usize>) -> Option<()> {
        let text = source.get(line.clone())?.trim_start_matches('#').trim();
        let word_end = text
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(text.len());
        match text.get(..word_end)? {
            "if" => self.groups.push(Group {
                entry: self.place,
                first_end: None,
                branch: line.end,
                others: Vec::new(),
                whole: self.innermost().0 == b'{'
                    && matches!(self.place.last, b';' | b'{' | b'}' | b']' | b':' | b','),
            }),
            // `#elseif` is the spelling of `dotnet new` templates.
            "elif" | "elseif" | "else" => {
                self.close_branch(line.start)?;
                let group = self.groups.last_mut()?;
                group.branch = line.end;
                self.place = group.entry;
            }
            "endif" => {
                self.close_branch(line.start)?;
                let group = self.groups.pop()?;
                self.place = group.first_end?;
                if !group.whole {
                    self.blanks.extend(group.others);
                }
            }
            _ => return Some(()),
        }
        self.blanks.push(line);
        Some(())
    }

    fn close_branch(&mut self, end: usize) -> Option<()> {
        let place = self.place;
        let group = self.groups.last_mut()?;
        group.whole &= place == group.entry
            || (place.bracket == group.entry.bracket
                && matches!(place.last, b';' | b'}' | b']' | b','));
        if group.first_end.is_none() {
            group.first_end = Some(place);
        } else {
            group.others.push(group.branch..end);
        }
        Some(())
    }
}

/// `source` with `ranges` turned into spaces, line breaks kept.
fn blank(source: &str, mut ranges: Vec<Range<usize>>) -> Option<String> {
    ranges.sort_unstable_by_key(|range| range.start);
    let mut bytes = source.as_bytes().to_vec();
    let mut done = 0;
    for range in ranges {
        // A branch holds the directives nested in it: blank them once.
        let start = range.start.max(done);
        done = done.max(range.end);
        for byte in bytes.get_mut(start..range.end).unwrap_or_default() {
            if !matches!(byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).ok()
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    bytes
        .iter()
        .skip(from)
        .position(|b| *b == b'\n')
        .map_or(bytes.len(), |n| from + n)
}

/// Past the next `needle` at or after `from`.
fn find(bytes: &[u8], from: usize, needle: &[u8]) -> usize {
    bytes
        .get(from..)
        .and_then(|rest| rest.windows(needle.len()).position(|w| w == needle))
        .map_or(bytes.len(), |n| from + n + needle.len())
}

/// Past the string opening at `at`: raw (`"""`), verbatim (`@"`) or regular.
/// A quote inside an interpolation hole ends it early and opens the next one,
/// which hides the same brackets.
fn string_end(bytes: &[u8], at: usize) -> usize {
    let quotes = |from: usize| bytes.iter().skip(from).take_while(|b| **b == b'"').count();
    let verbatim = bytes
        .iter()
        .take(at)
        .rev()
        .take_while(|b| matches!(b, b'@' | b'$'))
        .any(|b| *b == b'@');
    let opening = quotes(at);
    if !verbatim && opening < 3 {
        return quoted_end(bytes, at);
    }
    let mut from = if verbatim { at + 1 } else { at + opening };
    loop {
        from = find(bytes, from, b"\"");
        if from >= bytes.len() {
            return bytes.len();
        }
        let run = 1 + quotes(from);
        from += run - 1;
        // A doubled quote is an escape in a verbatim string.
        if (verbatim && run % 2 == 1) || (!verbatim && run >= opening) {
            return from;
        }
    }
}

/// Past the one-line literal whose quote is at `at`, or at its line's end.
fn quoted_end(bytes: &[u8], at: usize) -> usize {
    let quote = bytes.get(at).copied();
    let mut from = at + 1;
    while let Some(&byte) = bytes.get(from) {
        match byte {
            b'\n' => return from,
            b'\\' if bytes.get(from + 1) != Some(&b'\n') => from += 2,
            _ if Some(byte) == quote => return from + 1,
            _ => from += 1,
        }
    }
    bytes.len()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn kept(source: &str) -> String {
        let masked = mask_directives(source);
        assert_eq!(masked.len(), source.len(), "offsets moved");
        let breaks = |s: &str| s.match_indices('\n').map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(breaks(&masked), breaks(source), "lines moved");
        masked.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn whole_branches_are_all_kept() {
        assert_eq!(
            kept("class A {\n#if X // é\n int a;\n#elif Y\n int b;\n#else\n int c;\n#endif\n}"),
            "class A { int a; int b; int c; }"
        );
    }

    #[test]
    fn branches_that_split_a_construct_keep_the_first() {
        for (source, expected) in [
            ("#if X\nclass A\n#else\nclass B\n#endif\n{ }", "class A { }"),
            (
                "#if X\npublic\n#else\ninternal\n#endif\nclass A { }",
                "public class A { }",
            ),
            (
                "#if X\nvoid M(int a) {\n#else\nvoid M() {\n#endif\n}\n#if Y\nint a;\n#else\nint b;\n#endif",
                "void M(int a) { } int a; int b;",
            ),
            (
                "void M(int a,\n#if X\nint b,\n#else\nlong b,\n#endif\nint c);",
                "void M(int a, int b, int c);",
            ),
        ] {
            assert_eq!(kept(source), expected);
        }
    }

    #[test]
    fn a_split_outer_group_drops_the_groups_nested_in_its_other_branch() {
        assert_eq!(
            kept("int x =\n#if A\n1\n#else\n#if B\n2\n#else\n3\n#endif\n#endif\n;"),
            "int x = 1 ;"
        );
    }

    #[test]
    fn only_the_first_file_scoped_namespace_stays() {
        assert_eq!(
            kept("#if X\nnamespace A;\n#else\nusing C;\nnamespace B;\n#endif\nclass D { }"),
            "namespace A; using C; class D { }"
        );
        assert_eq!(
            kept("#if X\nnamespace A { }\n#else\nnamespace B { }\n#endif"),
            "namespace A { } namespace B { }"
        );
    }

    #[test]
    fn directives_in_strings_and_comments_stay() {
        for source in [
            "/*\n#if X\n*/",
            "var a = @\"\"\"q\n#if X\n\";",
            "var a = $@\"\n#else\n\";",
            "var a = \"\"\"\"\n\"\"\"\n#endif\n\"\"\"\";",
            "#region Don't {\n#pragma warning disable\n#endregion",
        ] {
            assert!(
                matches!(mask_directives(source), Cow::Borrowed(_)),
                "{source}"
            );
        }
        // Brackets and quotes in literals do not unbalance a branch.
        assert_eq!(
            kept(
                "#if X\nvar a = '\"' + \"{\\\"\" + '\\'';\n#else\nvar b = $\"{d[\"}\"]}\";\n#endif"
            ),
            "var a = '\"' + \"{\\\"\" + '\\''; var b = $\"{d[\"}\"]}\";"
        );
    }

    #[test]
    fn unpaired_directives_leave_the_source_alone() {
        for source in [
            "#if X\nint a;",
            "#endif\n",
            "#else\n#endif\n",
            "#if X\n#endif\n#endif",
        ] {
            assert!(
                matches!(mask_directives(source), Cow::Borrowed(_)),
                "{source}"
            );
        }
    }
}
