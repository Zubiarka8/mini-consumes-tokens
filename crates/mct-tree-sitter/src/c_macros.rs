//! Retries a failed C/C++ parse with the macro idioms the grammars cannot
//! read without a preprocessor. Every edit keeps byte offsets and lines.

use tree_sitter::{Parser, Tree};

/// Returns a clean tree for `source` with its annotation, loop and type-argument macros
/// masked, or `tree` unchanged when that still does not parse. Callers keep
/// reading names and text from the original `source`.
pub fn recover_c_macros(parser: &mut Parser, source: &str, tree: Tree) -> Tree {
    if !tree.root_node().has_error() {
        return tree;
    }
    match parser.parse(mask(source), None) {
        Some(clean) if !clean.root_node().has_error() => clean,
        _ => tree,
    }
}

/// Words after which a name is a value or a tag, never an annotation.
const NAME_FOLLOWS: &[&str] = &[
    "return",
    "case",
    "goto",
    "sizeof",
    "struct",
    "union",
    "enum",
    "class",
    "typename",
    "using",
    "namespace",
    "const",
    "volatile",
    "else",
    "do",
    "throw",
    "new",
    "delete",
    "operator",
    "and",
    "or",
    "not",
    "co_return",
    "co_await",
    "co_yield",
];

/// Specifiers that can stand next to a type but are not one.
const STORAGE: &[&str] = &[
    "static",
    "extern",
    "inline",
    "typedef",
    "register",
    "constexpr",
    "friend",
    "virtual",
    "explicit",
    "mutable",
];

/// Clang thread-safety and similar annotations that take arguments and follow
/// the declarator they describe.
const CALL_ANNOTATIONS: &[&str] = &[
    "GUARDED_BY",
    "PT_GUARDED_BY",
    "ACQUIRED_BEFORE",
    "ACQUIRED_AFTER",
    "EXCLUSIVE_LOCKS_REQUIRED",
    "SHARED_LOCKS_REQUIRED",
    "LOCKS_EXCLUDED",
    "LOCK_RETURNED",
    "EXCLUSIVE_LOCK_FUNCTION",
    "SHARED_LOCK_FUNCTION",
    "UNLOCK_FUNCTION",
    "EXCLUSIVE_TRYLOCK_FUNCTION",
    "SHARED_TRYLOCK_FUNCTION",
    "ASSERT_EXCLUSIVE_LOCK",
    "ASSERT_SHARED_LOCK",
];

/// Annotations without arguments.
const BARE_ANNOTATIONS: &[&str] = &[
    "LIFETIMEBOUND",
    "LOCKABLE",
    "SCOPED_LOCKABLE",
    "NO_THREAD_SAFETY_ANALYSIS",
];

/// Boost.Test suite markers: whole statements written without a `;`.
const SUITE_MARKERS: &[&str] = &[
    "BOOST_AUTO_TEST_SUITE",
    "BOOST_FIXTURE_TEST_SUITE",
    "BOOST_AUTO_TEST_SUITE_END",
];

/// How far a scan that no bracket bounds may go, so hostile input stays linear.
const SCAN_LIMIT: usize = 4096;

fn is_word(c: char) -> bool {
    c == '_' || c.is_ascii_alphanumeric()
}

fn is_annotation_name(word: &str) -> bool {
    // `_UNUSED` covers project prefixes (`REFTABLE_UNUSED`).
    word.ends_with("_UNUSED") || matches!(word, "UNUSED" | "NORETURN" | "__cdecl" | "__stdcall")
}

fn mask(source: &str) -> Vec<u8> {
    let mut out = source.as_bytes().to_vec();
    let code = code_only(source);
    let pairs = bracket_pairs(&code);
    let mut start = 0;
    while start < code.len() {
        let end = start + leading_word(&code[start..]).len();
        if end == start {
            start += 1;
            continue;
        }
        let word = &code[start..end];
        if CALL_ANNOTATIONS.contains(&word) {
            if follows_declarator(&code[..start]) {
                if let Some(close) = call_end(&code, &pairs, end) {
                    blank(&mut out[start..close]);
                }
            }
        } else if BARE_ANNOTATIONS.contains(&word) || is_export_name(&code, word, end) {
            if !is_value_position(&code[..start], &code[end..]) {
                out[start..end].fill(b' ');
            }
        } else if SUITE_MARKERS.contains(&word) && starts_line(&code, start) {
            if let Some(close) = call_end(&code, &pairs, end) {
                blank(&mut out[start..close]);
            }
        } else if word == "WITH_LOCK" {
            if let Some(at) = locked_return(&code, &pairs, end) {
                out[at..at + "return".len()].fill(b' ');
            }
        } else if is_annotation_name(word) {
            if is_annotation(&code, &pairs, start, end) {
                out[start..end].fill(b' ');
            }
        } else if word == "struct" {
            if let Some(from) = type_argument(&code, start, end) {
                // `container_of(p, const struct x, m)`: leaves the type's name.
                for byte in &mut out[from..end] {
                    if is_word(char::from(*byte)) {
                        *byte = b' ';
                    }
                }
            }
        } else if (word.contains("for_each") || word.contains("foreach"))
            && starts_statement(&code, start)
        {
            // `for_each_x(a, b)` and its body read as two statements once a
            // blank between them is a `;`.
            if let Some(blank) = blank_before_body(&code, &out, &pairs, end) {
                out[blank] = b';';
                drop_else(&code, &pairs, blank + 1, &mut out);
            }
        }
        start = end;
    }
    out
}

/// Blanks `span`, keeping its line breaks.
fn blank(span: &mut [u8]) {
    for byte in span.iter_mut().filter(|b| !matches!(b, b'\n' | b'\r')) {
        *byte = b' ';
    }
}

/// Past the `)` of the argument list that follows a macro name ending at `end`.
fn call_end(code: &str, pairs: &[usize], end: usize) -> Option<usize> {
    let open = code.len() - code[end..].trim_start().len();
    (code[open..].starts_with('(') && pairs[open] > open).then(|| pairs[open] + 1)
}

/// Whether `before` ends a declarator, where a trailing annotation goes.
fn follows_declarator(before: &str) -> bool {
    let before = before.trim_end();
    before.ends_with(|c| is_word(c) || matches!(c, ')' | ']'))
        && !NAME_FOLLOWS
            .iter()
            .any(|w| *w != "const" && *w == trailing_word(before))
}

/// Whether a name here is read as a value or declared as one, so it is not an
/// annotation. In front of another word (`(LIFETIMEBOUND const int&`) it is one.
fn is_value_position(before: &str, after: &str) -> bool {
    let before = before.trim_end();
    let previous = trailing_word(before);
    previous == "return"
        || !after.trim_start().starts_with(is_word)
            && (before.ends_with(['=', '.', '(', '+', '-', '!'])
                || before.ends_with("->")
                || is_builtin_type(previous))
}

/// `LEVELDB_EXPORT`, `SECP256K1_API`, `SECP256K1_WARN_UNUSED_RESULT`: an
/// upper-case linkage or result macro in front of more of a declaration.
fn is_export_name(code: &str, word: &str, end: usize) -> bool {
    is_upper(word)
        && (word.ends_with("_API")
            || word.ends_with("_EXPORT")
            || word.ends_with("_WARN_UNUSED_RESULT"))
        && code[end..].trim_start().starts_with(is_word)
}

fn starts_line(code: &str, start: usize) -> bool {
    code[..start]
        .trim_end_matches([' ', '\t'])
        .chars()
        .next_back()
        .is_none_or(|c| c == '\n')
}

/// The `return` that opens the second argument of `WITH_LOCK(mutex, return x)`.
fn locked_return(code: &str, pairs: &[usize], end: usize) -> Option<usize> {
    let close = call_end(code, pairs, end)? - 1;
    let mut i = code.len() - code[end..].trim_start().len() + 1;
    while i < close {
        match code.as_bytes()[i] {
            b'(' | b'{' => i = pairs[i].max(i),
            b',' => {
                let rest = code[i + 1..].trim_start();
                return (leading_word(rest) == "return").then(|| code.len() - rest.len());
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// `source` with comments, literals and preprocessor lines blanked, so words
/// in them are neither masked nor taken for the context of one that is. Same
/// length and lines; a byte outside ASCII reads as part of a word.
fn code_only(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut code = String::with_capacity(bytes.len());
    let mut directive = false;
    let mut line_start = true;
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        let after_word = i > 0 && bytes[i - 1].is_ascii_alphanumeric();
        let len = match rest[0] {
            b'/' if rest.starts_with(b"//") => literal_len(rest, 2, b'\n'),
            b'/' if rest.starts_with(b"/*") => rest[2..]
                .windows(2)
                .position(|w| w == b"*/")
                .map_or(rest.len(), |at| at + 4),
            b'"' => literal_len(rest, 1, b'"'),
            // `1'000` separates digits; `L'a'` is a character.
            b'\'' if !after_word || matches!(bytes[i - 1], b'L' | b'u' | b'U' | b'8') => {
                literal_len(rest, 1, b'\'')
            }
            b'\\' if directive && rest.starts_with(b"\\\r\n") => 3,
            b'\\' if directive => rest.len().min(2),
            _ => 0,
        };
        if len > 0 {
            for &b in &rest[..len] {
                code.push(if b == b'\n' { '\n' } else { ' ' });
            }
            i += len;
            continue;
        }
        match rest[0] {
            b'\n' => {
                directive = false;
                line_start = true;
            }
            b'#' if line_start => directive = true,
            b if !b.is_ascii_whitespace() => line_start = false,
            _ => {}
        }
        code.push(match rest[0] {
            b if directive && b != b'\n' => ' ',
            b if b.is_ascii() => char::from(b),
            _ => '_',
        });
        i += 1;
    }
    code
}

/// Length of the literal or comment opening `bytes`, up to and including
/// `close`. An unclosed one ends before its newline; a backslash escapes.
fn literal_len(bytes: &[u8], open: usize, close: u8) -> usize {
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += if bytes[i + 1..].starts_with(b"\r\n") {
                    3
                } else {
                    2
                }
            }
            b'\n' => return i,
            b if b == close => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// For each bracket in `code`, where its partner is; other places hold their
/// own position.
fn bracket_pairs(code: &str) -> Vec<usize> {
    let mut pairs: Vec<usize> = (0..code.len()).collect();
    let mut open = Vec::new();
    for (i, b) in code.bytes().enumerate() {
        let opener = match b {
            b'(' | b'{' => {
                open.push((b, i));
                continue;
            }
            b')' => b'(',
            b'}' => b'{',
            _ => continue,
        };
        if let Some((_, from)) = open.pop_if(|(b, _)| *b == opener) {
            pairs[from] = i;
            pairs[i] = from;
        }
    }
    pairs
}

fn leading_word(text: &str) -> &str {
    &text[..text.find(|c| !is_word(c)).unwrap_or(text.len())]
}

fn trailing_word(text: &str) -> &str {
    &text[text.trim_end_matches(is_word).len()..]
}

/// Where the `[const] struct` of a macro's type argument starts: a `struct x`
/// that is a whole argument after the first.
fn type_argument(code: &str, start: usize, end: usize) -> Option<usize> {
    let mut before = code[..start].trim_end();
    before = before.strip_suffix("const").unwrap_or(before).trim_end();
    let name = code[end..].trim_start();
    let rest = &name[leading_word(name).len()..];
    (before.ends_with(',') && rest.trim_start().starts_with([',', ')'])).then_some(before.len())
}

/// Whether the macro name at `start..end` sits where an annotation does. The
/// same spelling used as a variable, value or type name must stay, or its
/// symbol and references silently vanish; when both readings are possible the
/// name stays too, since a file that then fails to parse is at least reported.
fn is_annotation(code: &str, pairs: &[usize], start: usize, end: usize) -> bool {
    let before = code[..start].trim_end();
    let previous = trailing_word(before);
    if NAME_FOLLOWS.contains(&previous) {
        return false;
    }
    let unused = code[start..end].ends_with("UNUSED");
    let after = code[end..].trim_start();
    match after.chars().next() {
        Some(c) if is_word(c) => {
            precedes_type(code, pairs, end, unused) || !unused && follows_return_type(before, after)
        }
        // `void *data UNUSED)`: after a parameter's name. `int UNUSED)` is a
        // parameter of that name.
        Some(c @ (',' | ')' | '[')) => {
            unused
                && (before.ends_with(']')
                    || after_function_pointer(before, pairs)
                    || ends_with_declarator(before, c))
        }
        // `static char *name MAYBE_UNUSED;`
        Some(c @ (';' | '=')) => {
            code[start..end] == *"MAYBE_UNUSED" && ends_with_declarator(before, c)
        }
        _ => false,
    }
}

/// Whether the text at `from`, behind an annotation's name, starts with a type
/// of its own (`NORETURN void die`), so that the name cannot be the type. In
/// `NORETURN counter;` it is.
fn precedes_type(code: &str, pairs: &[usize], from: usize, unused: bool) -> bool {
    let mut after = code[from..].trim_start();
    let mut storage = false;
    // More specifiers than any declaration has: hostile input, kept linear.
    for _ in 0..16 {
        let word = leading_word(after);
        let mut rest = after[word.len()..].trim_start();
        if STORAGE.contains(&word) {
            storage = true;
        } else if word == "__attribute__" && rest.starts_with('(') {
            let close = pairs[code.len() - rest.len()];
            rest = code[close + 1..].trim_start();
        } else if !matches!(word, "const" | "volatile") && !is_annotation_name(word) {
            if matches!(word, "struct" | "union" | "enum" | "class") || is_builtin_type(word) {
                return true;
            }
            let next = leading_word(rest);
            let declares = if next.is_empty() {
                rest.starts_with(['*', '&']) || storage && rest.starts_with(['<', ':'])
            } else {
                !is_annotation_name(next) && !next.starts_with("__")
            };
            // `NORETURN EXPORT get(int)`, `IS_UNUSED api get(int)`: the word
            // may be another macro, and the name the return type.
            let is_type = if unused {
                word.ends_with("_t")
            } else {
                !is_upper(word)
            };
            return !word.is_empty() && declares && (storage || is_type);
        }
        after = rest;
    }
    false
}

/// `void NORETURN die(`, `char *__cdecl Foo::name(`: between a return type and
/// the function's name.
fn follows_return_type(before: &str, after: &str) -> bool {
    let previous = trailing_word(before);
    let named = after.trim_start_matches(|c| is_word(c) || matches!(c, ':' | '~'));
    named.trim_start().starts_with('(')
        && (before.ends_with(['*', '&'])
            || !previous.is_empty() && !STORAGE.contains(&previous) && !is_upper(previous))
}

/// Whether `before` ends with a name that has its type in front: `Foo *name`,
/// `Foo name`, and not the `Foo` of `static Foo MAYBE_UNUSED;`, where the
/// annotation's spelling is the variable. `next` follows that spelling.
fn ends_with_declarator(before: &str, next: char) -> bool {
    let name = trailing_word(before);
    if name.is_empty() || is_builtin_type(name) || name.ends_with("_t") {
        return false;
    }
    let mut ty = before[..before.len() - name.len()].trim_end();
    while matches!(trailing_word(ty), "const" | "volatile" | "restrict") {
        ty = ty[..ty.len() - trailing_word(ty).len()].trim_end();
    }
    if ty.ends_with(',') {
        // `int a, b MAYBE_UNUSED;` but not the parameter `(int a, Foo UNUSED)`.
        let from = ty.len().saturating_sub(SCAN_LIMIT);
        let statement = ty[from..].rsplit([';', '{', '}']).next().unwrap_or(ty);
        return matches!(next, ';' | '=')
            && statement.matches('(').count() == statement.matches(')').count();
    }
    let word = trailing_word(ty);
    ty.ends_with(['*', '&', '>'])
        || !word.is_empty() && !NAME_FOLLOWS.contains(&word) && !STORAGE.contains(&word)
}

/// Whether `before` ends a `(*name)(parameters)` declarator. A cast, the other
/// `)` a value can follow, has no `)` in front of its `(`.
fn after_function_pointer(before: &str, pairs: &[usize]) -> bool {
    before.ends_with(')') && before[..pairs[before.len() - 1]].trim_end().ends_with(')')
}

fn is_builtin_type(word: &str) -> bool {
    matches!(
        word,
        "void"
            | "char"
            | "short"
            | "int"
            | "long"
            | "float"
            | "double"
            | "bool"
            | "signed"
            | "unsigned"
    )
}

/// Spelled like a macro, so it may be one rather than a type.
fn is_upper(word: &str) -> bool {
    !word.contains(|c: char| c.is_ascii_lowercase())
}

/// Whether the word at `start` opens an indented line and a statement. After
/// `void` or `Foo &` on the line above it is a function being defined.
fn starts_statement(code: &str, start: usize) -> bool {
    let before = code[..start].trim_end();
    let gap = &code[before.len()..start];
    gap.contains('\n')
        && !gap.ends_with('\n')
        && (before.ends_with([';', '{', '}', ')', ':'])
            || matches!(trailing_word(before), "else" | "do"))
}

/// A blank after the `)` closing the call opened at `from`, when a block or
/// an indented statement follows it.
fn blank_before_body(code: &str, out: &[u8], pairs: &[usize], from: usize) -> Option<usize> {
    let open = from + usize::from(out.get(from) == Some(&b' '));
    let close = *pairs.get(open)?;
    if !code[open..].starts_with('(') || close == open {
        return None;
    }
    match out.get(close + 1..close + 3)? {
        b" {" => Some(close + 1),
        [b'\n', b' ' | b'\t'] => Some(close + 2),
        _ => None,
    }
}

/// Blanks each `else` behind the loop body at `from`. The `if` it belongs to
/// now ends at the loop's `;`, and a stray `else` reads as a type name.
fn drop_else(code: &str, pairs: &[usize], mut from: usize, out: &mut [u8]) {
    while let Some(end) = statement_end(code, pairs, from) {
        let rest = code[end..].trim_start();
        if leading_word(rest) != "else" {
            return;
        }
        let at = code.len() - rest.len();
        from = at + "else".len();
        out[at..from].fill(b' ');
    }
}

/// Past the `;` or block that ends the statement at `from`.
fn statement_end(code: &str, pairs: &[usize], from: usize) -> Option<usize> {
    let mut i = from;
    for _ in 0..SCAN_LIMIT {
        match code.as_bytes().get(i)? {
            b';' => return Some(i + 1),
            b'{' if pairs[i] > i => return Some(pairs[i] + 1),
            b'(' => i = pairs[i],
            b'}' => return None,
            _ => {}
        }
        i += 1;
    }
    None
}
