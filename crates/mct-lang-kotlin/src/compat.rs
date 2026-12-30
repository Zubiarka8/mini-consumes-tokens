//! Valid Kotlin that `tree-sitter-kotlin-ng` 1.1.0 rejects, which would drop
//! the whole file: soft keywords used as names (`!final`, `open(x)`), a
//! `suspend { … }` lambda, `= []`, `String?::plus`, constructor modifiers on
//! their own line, an annotated setter, a `get("…")` call after a delegate,
//! `$$"…"` strings, several `@file:` annotations on a line, `when` guards,
//! context parameters, a leading `::f` and a trailing comma in an index.
//!
//! [`readable`] replaces the offending bytes with as many others, so every
//! node keeps its place and names are still read from the original text. It
//! runs only on a file the grammar rejected, and its result counts only if
//! it parses.

/// How far one construct (an annotation, a guard, a context list) is read,
/// and how deep string templates nest: past either, it is left as it is.
const MAX_SPAN: usize = 4096;
const MAX_TEMPLATE_DEPTH: u32 = 32;

/// Words the grammar always reads as a modifier.
const MODIFIERS: [&[u8]; 28] = [
    b"public",
    b"private",
    b"protected",
    b"internal",
    b"abstract",
    b"final",
    b"open",
    b"override",
    b"lateinit",
    b"vararg",
    b"noinline",
    b"crossinline",
    b"external",
    b"suspend",
    b"inline",
    b"data",
    b"inner",
    b"value",
    b"sealed",
    b"enum",
    b"annotation",
    b"operator",
    b"infix",
    b"tailrec",
    b"const",
    b"expect",
    b"actual",
    b"reified",
];

/// Words the grammar's scanner takes for a keyword at the start of a line
/// even when they only begin a name (`in1`).
const LINE_WORDS: [&[u8]; 9] = [
    b"else",
    b"in",
    b"instanceof",
    b"get",
    b"set",
    b"constructor",
    b"by",
    b"as",
    b"where",
];

/// Words that start a declaration, after a context parameter list.
const DECLARATIONS: [&[u8]; 6] = [b"fun", b"val", b"var", b"class", b"interface", b"object"];

/// `source` with the constructs the grammar rejects rewritten in place,
/// `None` when there is nothing to rewrite.
pub(crate) fn readable(source: &str) -> Option<String> {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    // The last significant byte and word, and whether a line break follows.
    let mut last = 0u8;
    let mut word: &[u8] = b"";
    let mut word_start = 0;
    let mut starts_line = true;
    while let Some(&byte) = bytes.get(i) {
        if byte.is_ascii_whitespace() {
            starts_line |= byte == b'\n';
            i += 1;
            continue;
        }
        if let Some(end) = skip_comment(bytes, i) {
            i = end;
            continue;
        }
        let start = i;
        let capped = &bytes[..bytes.len().min(start + MAX_SPAN)];
        if starts_line && (byte == b'@' || is_name(byte)) {
            blank_header(capped, &mut out, start);
        }
        if is_name(byte) {
            i = name_end(bytes, start);
            let previous = std::mem::replace(&mut word, &bytes[start..i]);
            let previous_start = std::mem::replace(&mut word_start, start);
            let after_name = !starts_line && (is_name(last) || b")]>\"`".contains(&last));
            if word == b"if" && after_name && is_guard(capped, i) {
                if previous == b"else" && is_name(last) {
                    blank(&mut out[previous_start..i]);
                } else {
                    // `is A if ok ->` reads as `is A, ok ->`.
                    out[start..i].copy_from_slice(b", ");
                }
            } else if word == b"suspend"
                && last != b'.'
                && bytes.get(blanks(bytes, i)) == Some(&b'{')
            {
                blank(&mut out[start..i]);
            } else if word == b"context" && starts_line {
                if let Some(end) = context_list(capped, i) {
                    blank(&mut out[start..end]);
                }
            } else if previous != b"fun" && is_soft_name(capped, word, i, starts_line) {
                out[i - 1] = b'_';
            } else if starts_line {
                let letters = word.iter().take_while(|b| b.is_ascii_alphabetic()).count();
                if letters < word.len() && LINE_WORDS.contains(&&word[..letters]) {
                    out[start] = b'_';
                }
            }
            last = bytes[i - 1];
            starts_line = false;
            continue;
        }
        i = match byte {
            b'$' => {
                let end = run_end(bytes, start, b'$');
                if end - start > 1 && bytes.get(end) == Some(&b'"') {
                    blank(&mut out[start..end]);
                    skip_string(bytes, &mut out, end, end - start, 0)
                } else {
                    end
                }
            }
            b'"' => skip_string(bytes, &mut out, start, 1, 0),
            b'\'' => skip_character(bytes, start),
            b'`' => skip_backticks(bytes, start),
            b'@' if !starts_line && bytes[start..].starts_with(b"@file:") => {
                // The first `@file:` of the line stays.
                let end = annotation_end(capped, start);
                blank(&mut out[start..end]);
                end
            }
            _ => {
                match byte {
                    b'?' if bytes[start..].starts_with(b"?::") => out[start] = b' ',
                    b',' if bytes.get(trivia(capped, start + 1)) == Some(&b']') => {
                        out[start] = b' ';
                    }
                    b'[' if b"=(,".contains(&last) && bytes.get(start + 1) == Some(&b']') => {
                        out[start..start + 2].copy_from_slice(b"0 ");
                    }
                    b':' if starts_line && bytes[start..].starts_with(b"::") && start > 0 => {
                        if matches!(bytes[start - 1], b' ' | b'\t') {
                            out[start - 1] = b';';
                        }
                    }
                    _ => {}
                }
                start + 1
            }
        };
        last = byte;
        word = b"";
        starts_line = false;
    }
    (out != bytes)
        .then(|| String::from_utf8(out).ok())
        .flatten()
}

/// Blanks what precedes `constructor`, or the annotations before `get` or
/// `set`, in the modifiers starting a line at `start`.
fn blank_header(bytes: &[u8], out: &mut [u8], start: usize) {
    let mut at = start;
    let mut annotated = false;
    loop {
        let end = if bytes.get(at) == Some(&b'@') {
            annotated = true;
            annotation_end(bytes, at)
        } else {
            name_end(bytes, at)
        };
        let next = trivia(bytes, end);
        match &bytes[at..end] {
            b"constructor" if bytes.get(next) == Some(&b'(') => break,
            b"get" | b"set" if annotated && bytes.get(next) == Some(&b'(') => break,
            part if part.starts_with(b"@") && end > at + 1 => {}
            part if MODIFIERS.contains(&part) => {}
            _ => return,
        }
        at = next;
    }
    blank(&mut out[start..at]);
}

/// Whether the soft keyword `word`, ending at `end`, is used as a name.
fn is_soft_name(bytes: &[u8], word: &[u8], end: usize, starts_line: bool) -> bool {
    let at = blanks(bytes, end);
    let Some(&next) = bytes.get(at) else {
        return false;
    };
    if skip_comment(bytes, at).is_some() {
        return false;
    }
    match word {
        // `get()` may be an accessor; a call with arguments is not.
        b"get" if next == b'(' => starts_line && bytes.get(trivia(bytes, at + 1)) != Some(&b')'),
        // `set or bit`, `set = 0`: an accessor has `(` or nothing after it.
        b"get" | b"set" => is_name(next) || b".=,)]?!:;+-*/%<>&|[".contains(&next),
        b"by" => b".=,):?".contains(&next),
        _ if !MODIFIERS.contains(&word) => false,
        // `suspend (Int) -> Unit` is a type.
        b"suspend" if next == b'(' => balanced(bytes, at)
            .is_none_or(|close| !bytes[trivia(bytes, close)..].starts_with(b"->")),
        _ => b"(.=,)]?!:;+-*/%<>&|".contains(&next),
    }
}

/// Whether an `if` ending at `i` is a `when` guard: its condition runs to a
/// `->` on the same line.
fn is_guard(bytes: &[u8], mut i: usize) -> bool {
    while let Some(&byte) = bytes.get(i) {
        i = match byte {
            b'(' | b'[' => match balanced(bytes, i) {
                Some(end) => end,
                None => return false,
            },
            b'"' => skip_string(bytes, &mut [], i, 1, 0),
            b'\'' => skip_character(bytes, i),
            b'-' if bytes.get(i + 1) == Some(&b'>') => return true,
            b'\n' | b'{' | b'}' | b')' | b',' | b';' => return false,
            _ => i + 1,
        };
    }
    false
}

/// The end of the `(…)` after `context` when a declaration follows it.
fn context_list(bytes: &[u8], i: usize) -> Option<usize> {
    let open = blanks(bytes, i);
    let end = balanced(bytes, open).filter(|_| bytes.get(open) == Some(&b'('))?;
    let next = trivia(bytes, end);
    let word = &bytes[next..name_end(bytes, next)];
    (bytes.get(next) == Some(&b'@') || DECLARATIONS.contains(&word) || MODIFIERS.contains(&word))
        .then_some(end)
}

/// The end of the annotation at `i`: `@A`, `@field:a.B<C>(…)` or `@[A B]`.
fn annotation_end(bytes: &[u8], i: usize) -> usize {
    let mut end = i + 1;
    while bytes
        .get(end)
        .is_some_and(|b| is_name(*b) || matches!(b, b'.' | b':'))
    {
        end += 1;
    }
    if bytes.get(end) == Some(&b'<') {
        end = memchr(bytes, end, b'>').map_or(end, |close| close + 1);
    }
    if matches!(bytes.get(end), Some(b'(' | b'[')) {
        end = balanced(bytes, end).unwrap_or(end);
    }
    end
}

/// The end of the bracket group opening at `i`, `None` when it never closes.
fn balanced(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut depth = 0usize;
    while let Some(&byte) = bytes.get(i) {
        if let Some(end) = skip_comment(bytes, i) {
            i = end;
            continue;
        }
        i = match byte {
            b'"' => skip_string(bytes, &mut [], i, 1, 0),
            b'\'' => skip_character(bytes, i),
            b'`' => skip_backticks(bytes, i),
            _ => i + 1,
        };
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The end of the string at `i`, whose templates take `dollars` signs. With
/// more than one, `out` gets the signs that open no template replaced.
fn skip_string(bytes: &[u8], out: &mut [u8], mut i: usize, dollars: usize, depth: u32) -> usize {
    let raw = bytes[i..].starts_with(b"\"\"\"");
    i += if raw { 3 } else { 1 };
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'\\' if !raw => i += 2,
            b'\n' if !raw => return i,
            b'"' if !raw => return i + 1,
            b'"' => {
                let end = run_end(bytes, i, b'"');
                if end - i >= 3 {
                    return end;
                }
                i = end;
            }
            b'$' => {
                let end = run_end(bytes, i, b'$');
                let opens = end - i >= dollars
                    && bytes
                        .get(end)
                        .is_some_and(|b| *b == b'{' || (is_name(*b) && !b.is_ascii_digit()));
                if dollars > 1 {
                    let literal = if opens { i..end - 1 } else { i..end };
                    out[literal].fill(b'_');
                }
                i = end;
                if opens && bytes.get(end) == Some(&b'{') {
                    i = skip_template(bytes, end, depth + 1);
                }
            }
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The end of the template expression whose `{` is at `i`.
fn skip_template(bytes: &[u8], mut i: usize, depth: u32) -> usize {
    if depth > MAX_TEMPLATE_DEPTH {
        return bytes.len();
    }
    let mut open = 0usize;
    while let Some(&byte) = bytes.get(i) {
        if let Some(end) = skip_comment(bytes, i) {
            i = end;
            continue;
        }
        i = match byte {
            b'"' => skip_string(bytes, &mut [], i, 1, depth),
            b'\'' => skip_character(bytes, i),
            _ => i + 1,
        };
        match byte {
            b'{' => open += 1,
            b'}' if open <= 1 => return i,
            b'}' => open -= 1,
            _ => {}
        }
    }
    bytes.len()
}

fn skip_character(bytes: &[u8], i: usize) -> usize {
    let mut end = i + 1;
    while let Some(&byte) = bytes.get(end) {
        match byte {
            b'\\' => end += 2,
            b'\'' => return end + 1,
            b'\n' => break,
            _ => end += 1,
        }
    }
    i + 1
}

fn skip_backticks(bytes: &[u8], i: usize) -> usize {
    bytes[i + 1..]
        .iter()
        .position(|b| matches!(b, b'`' | b'\n'))
        .map_or(bytes.len(), |n| i + n + 2)
}

/// The end of the comment at `i`, if one starts there. Block comments nest.
fn skip_comment(bytes: &[u8], i: usize) -> Option<usize> {
    let rest = &bytes[i..];
    if rest.starts_with(b"//") {
        return Some(memchr(bytes, i, b'\n').unwrap_or(bytes.len()));
    }
    if !rest.starts_with(b"/*") {
        return None;
    }
    let mut depth = 0usize;
    let mut at = i;
    while at < bytes.len() {
        if bytes[at..].starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if bytes[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return Some(at);
            }
        } else {
            at += 1;
        }
    }
    Some(bytes.len())
}

fn memchr(bytes: &[u8], from: usize, wanted: u8) -> Option<usize> {
    let found = bytes[from..].iter().position(|b| *b == wanted)?;
    Some(from + found)
}

/// Past whitespace and comments.
fn trivia(bytes: &[u8], mut i: usize) -> usize {
    loop {
        while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        match bytes.get(i).and_then(|_| skip_comment(bytes, i)) {
            Some(end) => i = end,
            None => return i.min(bytes.len()),
        }
    }
}

/// Past spaces and tabs.
fn blanks(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    i
}

fn run_end(bytes: &[u8], mut i: usize, wanted: u8) -> usize {
    while bytes.get(i) == Some(&wanted) {
        i += 1;
    }
    i
}

fn name_end(bytes: &[u8], mut i: usize) -> usize {
    while bytes.get(i).is_some_and(|b| is_name(*b)) {
        i += 1;
    }
    i
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// Spaces for everything but line breaks, so no row changes.
fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if !matches!(byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}
