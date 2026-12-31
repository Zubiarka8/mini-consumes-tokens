//! What a scan of the text, without the grammar, can tell about an
//! Objective-C file: whether a header is Objective-C at all, and where the
//! annotation macros are that tree-sitter-objc cannot read.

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

/// Whether `source` has a directive only Objective-C has, outside comments
/// and strings.
pub(crate) fn has_directive(source: &str) -> bool {
    // Most headers of a C or C++ project stop here.
    if !source.contains("import") && !source.contains('@') {
        return false;
    }
    let code = code_only(source, false);
    code.lines().map(str::trim_start).any(|line| {
        if let Some(directive) = line.strip_prefix('#') {
            return directive.trim_start().starts_with("import");
        }
        line.strip_prefix('@').is_some_and(|rest| {
            matches!(
                leading_word(rest),
                "interface" | "protocol" | "class" | "import" | "implementation" | "end"
            )
        })
    })
}

/// `source` with its annotation macros blanked, every position unchanged.
/// Only for a file that does not parse as written: the parse of the result
/// decides whether the guess was right.
pub(crate) fn blank(source: &str) -> String {
    let code = code_only(source, true);
    let bytes = code.as_bytes();
    let mut out = source.as_bytes().to_vec();
    // Open braces; `extern "C" {` does not nest what it holds.
    let mut braces: Vec<bool> = Vec::new();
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
                b'{' => braces.push(!previous.starts_with('"')),
                b'}' => {
                    braces.pop();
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
        let file_scope = parens == 0 && !braces.contains(&true);
        let next = code[end..].trim_start();
        let same_line = code[end..].split('\n').next().unwrap_or_default().trim();
        let known = PREFIXES.iter().any(|p| word.starts_with(p))
            || MEANINGS.iter().any(|m| word.contains(m));
        let upper = is_macro_name(word);
        let macro_call = end > name_end;
        let annotation = upper
            && ((file_scope && line_start && same_line.is_empty())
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
        // `SpecBegin(Name)` and `SpecEnd`, which wrap a test suite's code.
        let wrapper = file_scope
            && line_start
            && (word.ends_with("Begin") || word.ends_with("End"))
            && matches!(same_line, "" | "{");
        if annotation || statement || wrapper {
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
    use super::{blank, has_directive};

    /// `blank(source)` with runs of blanks collapsed, to compare by eye.
    fn left(source: &str) -> String {
        let out = blank(source);
        assert_eq!(out.len(), source.len());
        assert_eq!(out.lines().count(), source.lines().count());
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_header_is_objective_c_by_its_directives() {
        assert!(has_directive("  @interface Foo : NSObject\n@end\n"));
        assert!(has_directive("#import <Foundation/Foundation.h>\n"));
        assert!(has_directive("# import \"a.h\"\n"));
        assert!(!has_directive("#include <vector>\nclass Foo {};\n"));
        // Doxygen writes commands as directives.
        assert!(!has_directive("/**\n@class Foo\n*/\nclass Foo {};\n"));
        assert!(!has_directive("// @end\nconst char *s = \"\\\n@end\";\n"));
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
