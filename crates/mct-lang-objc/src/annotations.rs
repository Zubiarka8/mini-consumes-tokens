//! What a scan of the text, without the grammar, can tell about an
//! Objective-C file: whether a header is Objective-C at all, and where the
//! annotation macros are that tree-sitter-objc cannot read.

use mct_core::Claim;

/// Prefixes of Apple's annotation macros (`NS_SWIFT_NAME`, `API_AVAILABLE`).
const PREFIXES: [&str; 9] = [
    "NS_", "API_", "UI_", "CF_", "CG_", "UIKIT_", "__OSX_", "__IOS_", "__TVOS_",
];

/// What a project's own annotation macros say (`FOO_DEPRECATED_MSG("…")`).
const MEANINGS: [&str; 5] = [
    "DEPRECATED",
    "AVAILABLE",
    "AVAILABILITY",
    "WARN_UNUSED_RESULT",
    "HIDDEN",
];

/// Endings of the linkage macros a project defines for itself.
const LINKAGE: [&str; 4] = ["_EXTERN", "_EXPORT", "_INLINE", "_EXTERN_C"];

/// Frameworks whose umbrella header neither C nor C++ can compile.
const OBJC_ONLY: [&str; 4] = [
    "<Foundation/Foundation.h>",
    "<UIKit/UIKit.h>",
    "<AppKit/AppKit.h>",
    "<Cocoa/Cocoa.h>",
];

/// Whether the header `source` is Objective-C, by what it has outside
/// comments, strings and macro bodies. An `@` directive is proof anywhere:
/// the C++ grammar rejects it in an `#if` too. The import of a framework only
/// Objective-C can compile parses as C++, so it is proof only where every
/// build compiles it. Any other `#import` is valid in C and C++ too.
pub(crate) fn claim(source: &str) -> Claim {
    // Most headers of a C or C++ project stop here.
    if !source.contains("import") && !source.contains('@') {
        return Claim::No;
    }
    let code = code_only(source, false);
    let always = usize::from(has_include_guard(&code));
    let mut claim = Claim::No;
    let mut depth = 0usize;
    for line in logical_lines(&code) {
        if let Some((word, rest)) = directive(line) {
            match word {
                "if" | "ifdef" | "ifndef" => depth += 1,
                "endif" => depth = depth.saturating_sub(1),
                "import" => {
                    if depth == always && OBJC_ONLY.iter().any(|f| rest.starts_with(f)) {
                        return Claim::First;
                    }
                    claim = Claim::IfOwnerFails;
                }
                _ => {}
            }
        } else if line.strip_prefix('@').is_some_and(|rest| {
            matches!(
                leading_word(rest),
                "interface" | "protocol" | "class" | "import" | "implementation" | "end"
            )
        }) {
            return Claim::First;
        }
    }
    claim
}

/// Whether one `#ifndef X`, `#define X` … `#endif` without an `#else` wraps
/// all of `code`. The same lines around a part of it are a feature guard,
/// which a build can close by defining `X`.
fn has_include_guard(code: &str) -> bool {
    let mut lines =
        logical_lines(code).filter(|line| directive(line).is_none_or(|(word, _)| word != "pragma"));
    let Some(("ifndef", name)) = lines.next().and_then(directive) else {
        return false;
    };
    let defines = |(word, rest)| word == "define" && leading_word(rest) == name;
    if name.is_empty() || !lines.next().and_then(directive).is_some_and(defines) {
        return false;
    }
    let mut depth = 1usize;
    while let Some(line) = lines.next() {
        match directive(line).map(|(word, _)| word) {
            Some("if" | "ifdef" | "ifndef") => depth += 1,
            Some("endif") if depth == 1 => return lines.next().is_none(),
            Some("endif") => depth -= 1,
            Some(word) if depth == 1 && word.starts_with("el") => return false,
            _ => {}
        }
    }
    false
}

/// The lines of `code` that are not blank, without the ones that continue
/// the line before them (`\`), which are mostly macro bodies.
fn logical_lines(code: &str) -> impl Iterator<Item = &str> {
    let mut continued = false;
    code.lines()
        .filter(move |line| !std::mem::replace(&mut continued, line.trim_end().ends_with('\\')))
        .map(str::trim)
        .filter(|line| !line.is_empty())
}

/// A preprocessor line as its name and the rest.
fn directive(line: &str) -> Option<(&str, &str)> {
    let line = line.strip_prefix('#')?.trim_start();
    let word = leading_word(line);
    Some((word, line[word.len()..].trim()))
}

/// `source` with its annotation macros blanked, every position unchanged.
/// Only for a file that does not parse as written: the parse of the result
/// decides whether the guess was right.
pub(crate) fn blank(source: &str) -> String {
    let code = code_only(source, true);
    let bytes = code.as_bytes();
    let mut out = source.as_bytes().to_vec();
    // Open braces, and how many of them nest: `extern "C" {` does not.
    let mut braces: Vec<bool> = Vec::new();
    let mut nested = 0usize;
    let mut parens = 0usize;
    let mut previous = "";
    let mut method_line = false;
    let mut line_start = true;
    let mut at = 0;
    while at < bytes.len() {
        let word = leading_word(&code[at..]);
        if word.is_empty() {
            let c = bytes[at];
            match c {
                b'\n' => line_start = true,
                b'{' => {
                    let nests = !previous.starts_with('"');
                    braces.push(nests);
                    nested += usize::from(nests);
                }
                b'}' => {
                    nested -= usize::from(braces.pop() == Some(true));
                }
                b'(' => parens += 1,
                b')' => parens = parens.saturating_sub(1),
                _ => {}
            }
            if c.is_ascii_whitespace() {
                at += 1;
                continue;
            }
            if line_start && matches!(c, b'-' | b'+') {
                method_line = true;
            } else if matches!(c, b';' | b'{' | b'}') {
                method_line = false;
            }
            line_start = false;
            // Every byte here starts a character: words and the rest of a
            // multi-byte one are skipped whole.
            let len = code[at..].chars().next().map_or(1, char::len_utf8);
            previous = &code[at..at + len];
            at += len;
            continue;
        }
        let name_end = at + word.len();
        let end = arguments_end(bytes, name_end).unwrap_or(name_end);
        let file_scope = parens == 0 && nested == 0;
        let next = code[end..].trim_start();
        let after = code[end..].trim_start_matches([' ', '\t', '\r']);
        let ends_line = after.is_empty() || after.starts_with('\n');
        let known = PREFIXES.iter().any(|p| word.starts_with(p))
            || MEANINGS.iter().any(|m| word.contains(m));
        let upper = is_macro_name(word);
        let macro_call = end > name_end;
        let annotation = upper
            && ((file_scope && line_start && ends_line)
                || (known && starts_name(next))
                || (file_scope
                    && line_start
                    && LINKAGE.iter().any(|s| word.ends_with(s))
                    && starts_name(next))
                || ((known || (method_line && file_scope))
                    && ends_operand(previous)
                    && next.starts_with([';', '{', '}', ',', '=', ')'])));
        // `DeclareThing(a, (id b));` alone at file scope declares nothing a
        // static read can name; `describe(…, ^{ … });` runs the code in it.
        let statement = file_scope
            && line_start
            && macro_call
            && word.starts_with(|c: char| c.is_ascii_uppercase())
            && !code[name_end..end].contains('{')
            && next.starts_with(';');
        // `RETURN_AS(NSString *, name);` in a body: a type is no argument.
        let type_argument = !file_scope
            && line_start
            && upper
            && macro_call
            && code[name_end..end]
                .split([',', ')'])
                .any(|argument| argument.trim_end().ends_with('*'));
        // `SpecBegin(Name)` and `SpecEnd`, which wrap a test suite's code.
        let wrapper = file_scope
            && line_start
            && (word.ends_with("Begin") || word.ends_with("End"))
            && (ends_line || after.starts_with('{'));
        if annotation || statement || type_argument || wrapper {
            for byte in &mut out[at..end] {
                if !matches!(byte, b'\n' | b'\r') {
                    *byte = b' ';
                }
            }
            // The line goes on as if the macro was not there.
            at = end;
            continue;
        }
        previous = word;
        line_start = false;
        at = name_end;
    }
    // Blanking whole tokens keeps the text valid UTF-8.
    String::from_utf8(out).unwrap_or_else(|_| source.to_string())
}

/// `source` with one branch of each `#if` kept and the conditional lines
/// blanked, or `None` when it has none: a branch that splits a statement
/// (`#if X`, `else if (a) {`) reads as code only without them. The first
/// branch stays, unless it is `#if 0` or for C++ alone.
pub(crate) fn one_branch(source: &str) -> Option<String> {
    let code = code_only(source, false);
    let mut out = source.as_bytes().to_vec();
    // For each open `#if`: whether the branch being read is kept, whether
    // one was already, and whether the `#if` itself is in a kept branch.
    let mut open: Vec<(bool, bool, bool)> = Vec::new();
    let mut found = false;
    let mut at = 0;
    while at < code.len() {
        let length = line_length(&code.as_bytes()[at..]);
        let end = (at + length + 1).min(code.len());
        let directive = code[at..end].trim_start().strip_prefix('#').map(str::trim);
        let word = directive.map_or("", leading_word);
        let conditional = matches!(word, "if" | "ifdef" | "ifndef" | "elif" | "else" | "endif");
        match word {
            "if" | "ifdef" | "ifndef" => {
                found = true;
                let test = directive.map_or("", |d| d[word.len()..].trim());
                let keep =
                    !(word == "if" && test == "0" || word == "ifdef" && test == "__cplusplus");
                let outer = open.last().is_none_or(|(keep, ..)| *keep);
                open.push((keep && outer, keep, outer));
            }
            "elif" | "else" => {
                if let Some((keep, kept, outer)) = open.last_mut() {
                    *keep = !*kept && *outer;
                    *kept = true;
                }
            }
            "endif" => {
                open.pop();
            }
            _ => {}
        }
        if conditional || open.last().is_some_and(|(keep, ..)| !keep) {
            for byte in &mut out[at..end] {
                if !matches!(byte, b'\n' | b'\r') {
                    *byte = b' ';
                }
            }
        }
        at = end;
    }
    found.then(|| String::from_utf8(out).unwrap_or_else(|_| source.to_string()))
}

/// `NS_REQUIRES_SUPER`, not `NSString`, `ID` or a word of lowercase letters.
fn is_macro_name(word: &str) -> bool {
    word.contains('_')
        && word.bytes().any(|b| b.is_ascii_uppercase())
        && !word.bytes().any(|b| b.is_ascii_lowercase())
}

fn starts_name(text: &str) -> bool {
    text.starts_with(|c: char| c == '_' || c == '@' || c.is_ascii_alphabetic())
}

/// Whether an annotation can follow `token`: the end of a declarator or of a
/// value, not a type qualifier or an operator that a name must follow.
fn ends_operand(token: &str) -> bool {
    matches!(token, ")" | "]" | "}" | ">")
        || (!matches!(
            token,
            "const" | "static" | "extern" | "return" | "case" | "goto" | "__strong" | "__weak"
        ) && token.starts_with(|c: char| c == '_' || c.is_ascii_alphanumeric()))
}

/// Past the `)` of an argument list opening right after a macro name.
fn arguments_end(code: &[u8], from: usize) -> Option<usize> {
    let blanks = code[from..]
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    let open = from + blanks;
    if code.get(open) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    // Bounded, so unbalanced input stays linear.
    for (i, byte) in code[open..].iter().take(4096).enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn leading_word(text: &str) -> &str {
    let end = text
        .bytes()
        .position(|b| b != b'_' && !b.is_ascii_alphanumeric())
        .unwrap_or(text.len());
    &text[..end]
}

/// `source` with comments and the inside of strings blanked, and
/// preprocessor lines too when `directives` is set; same length.
fn code_only(source: &str, directives: bool) -> String {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let mut line_start = true;
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let (keep, end) = if rest.starts_with(b"//") {
            (0, at + line_length(rest))
        } else if rest.starts_with(b"/*") {
            let close = rest[2..].windows(2).position(|w| w == b"*/");
            (0, close.map_or(bytes.len(), |i| at + i + 4))
        } else if matches!(bytes[at], b'"' | b'\'') {
            (1, string_end(bytes, at))
        } else if directives && line_start && bytes[at] == b'#' {
            (0, at + line_length(rest))
        } else {
            line_start = bytes[at] == b'\n' || (line_start && bytes[at].is_ascii_whitespace());
            at += 1;
            continue;
        };
        for byte in &mut out[(at + keep).min(end)..end.saturating_sub(keep).max(at + keep)] {
            if !matches!(byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
        at = end.max(at + 1);
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Up to the end of the line, across `\` continuations.
fn line_length(rest: &[u8]) -> usize {
    let mut from = 0;
    while let Some(i) = rest[from..].iter().position(|b| *b == b'\n') {
        let line = rest[from..from + i].strip_suffix(b"\r");
        if !line.unwrap_or(&rest[from..from + i]).ends_with(b"\\") {
            return from + i;
        }
        from += i + 1;
    }
    rest.len()
}

/// Past the closing quote, or the end of the line when it is missing.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'\n' => return at,
            b if b == bytes[start] => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::{blank, claim, one_branch, Claim};

    /// `blank(source)` with runs of blanks collapsed, to compare by eye.
    fn left(source: &str) -> String {
        let out = blank(source);
        assert_eq!(out.len(), source.len());
        assert_eq!(out.lines().count(), source.lines().count());
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_header_is_objective_c_by_its_directives() {
        assert_eq!(claim("  @interface Foo : NSObject\n@end\n"), Claim::First);
        assert_eq!(claim("#import <Foundation/Foundation.h>\n"), Claim::First);
        assert_eq!(claim("# import \"a.h\"\n"), Claim::IfOwnerFails);
        assert_eq!(claim("#include <vector>\nclass Foo {};\n"), Claim::No);
        // Doxygen writes commands as directives.
        assert_eq!(claim("/**\n@class Foo\n*/\nclass Foo {};\n"), Claim::No);
        assert_eq!(claim("// @end\nconst char *s = \"\\\n@end\";\n"), Claim::No);
    }

    #[test]
    fn a_framework_import_counts_only_when_always_compiled() {
        for sign in ["#import <Foundation/Foundation.h>", "@class Foo;"] {
            let claim = |before: &str, after: &str| claim(&format!("{before}\n{sign}\n{after}"));
            // An include guard wraps the whole file and is no condition.
            for (before, after) in [
                ("", ""),
                ("#ifndef A_H\n\n#define A_H", "#endif // A_H\n"),
                (
                    "/* x */\n#pragma once\n# ifndef A_H\n# define A_H 1",
                    "int a;\n#endif\n\n",
                ),
                ("#ifndef A_H\n#define A_H\n#if X\n#else\n#endif", "#endif\n"),
                ("#ifdef X\n#endif", ""),
                ("#define X \\\n  int", ""),
            ] {
                assert_eq!(claim(before, after), Claim::First, "{before} {sign}");
            }
            for (before, after) in [
                ("#ifdef __OBJC__", "#endif\n"),
                ("#ifndef __cplusplus", "#endif\n"),
                ("#ifndef A_H\n#define B_H", "#endif\n"),
                (
                    "#ifndef A_H\n#define A_H\n#ifndef NO_F\n#define NO_F",
                    "#endif\n#endif\n",
                ),
                ("#ifndef NO_F\n#define NO_F", "#endif\nint a;\n"),
                (
                    "#pragma once\n#ifndef NO_F\n#define NO_F",
                    "#endif\nint a;\n",
                ),
                ("#ifndef NO_F\n#define NO_F", "#else\nint a;\n#endif\n"),
                ("int a;\n#ifndef NO_F\n#define NO_F", "#endif\n"),
            ] {
                // C++ cannot read a directive, so there is no point in trying.
                let expected = if sign.starts_with('@') {
                    Claim::First
                } else {
                    Claim::IfOwnerFails
                };
                assert_eq!(claim(before, after), expected, "{before} {sign}");
            }
        }
        // The body of a macro is no code of the header.
        assert_eq!(claim("#define D(x) \\\n@class x;\nint a;\n"), Claim::No);
    }

    #[test]
    fn blanks_annotations_and_keeps_declared_names() {
        assert_eq!(
            left("NS_ASSUME_NONNULL_BEGIN\nextern int FOO_BAR;\nNS_ASSUME_NONNULL_END\n"),
            "extern int FOO_BAR;"
        );
        assert_eq!(
            left("- (void)f NS_SWIFT_NAME(g(_:)) API_AVAILABLE(ios(9));\n"),
            "- (void)f ;"
        );
        assert_eq!(
            left("extern NSString *const NS_KEY;\nint a = NS_MAX;\n"),
            "extern NSString *const NS_KEY; int a = NS_MAX;"
        );
        assert_eq!(
            left("FOO_EXTERN int f(void) FOO_DEPRECATED_MSG(\"é (\");\n"),
            "int f(void) ;"
        );
    }

    #[test]
    fn keeps_one_branch_of_each_conditional() {
        let kept = |source| {
            let out = one_branch(source).unwrap_or_default();
            assert_eq!(out.len(), source.len());
            out.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        assert_eq!(kept("#if A\na\n#elif B\nb\n#else\nc\n#endif\nd\n"), "a d");
        assert_eq!(kept("#if 0\na\n#else\nb\n#endif\n"), "b");
        assert_eq!(
            kept("#ifdef __cplusplus\nextern\n#endif\n#if A\n#if B\nx\n#endif\n#else\ny\n#endif"),
            "x"
        );
        assert_eq!(one_branch("#define A 1\n"), None);
    }

    #[test]
    fn unbalanced_and_non_ascii_text_keeps_its_length() {
        for source in [
            "NS_FOO((",
            "é NS_A é \"",
            "/* é",
            "}}}) NS_X;",
            "#define A \\",
        ] {
            assert_eq!(blank(source).len(), source.len(), "{source}");
        }
    }
}
