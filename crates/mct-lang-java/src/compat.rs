//! Valid Java that `tree-sitter-java` 0.23.5 rejects, which would drop the
//! whole file: a qualified record pattern (`case Out.Rec(int v)`), a decimal
//! floating literal with leading zeros (`00d`) and a raw NUL.
//!
//! [`readable`] blanks the offending bytes with spaces, so every node keeps
//! its place and names are still read from the original text. It runs only on
//! a file the grammar rejected, and its result counts only if it parses.

/// How far one pattern is read, and how deep patterns nest: past either, the
/// file stays rejected.
const MAX_PATTERN_BYTES: usize = 4096;
const MAX_PATTERN_DEPTH: u32 = 32;

/// `source` with the bytes the grammar rejects blanked, `None` when there is
/// nothing to blank.
pub(crate) fn readable(source: &str) -> Option<String> {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        if let Some(end) = skip_comment(bytes, i) {
            i = end;
        } else if rest.starts_with(b"\"\"\"") {
            i = skip_quoted(bytes, i, b"\"\"\"");
        } else if rest[0] == b'"' || rest[0] == b'\'' {
            i = skip_quoted(bytes, i, &rest[..1]);
        } else if is_name(rest[0]) && !rest[0].is_ascii_digit() {
            let end = name_end(bytes, i);
            let keyword = &bytes[i..end];
            i = end;
            if keyword == b"case" || keyword == b"instanceof" {
                let limit = bytes.len().min(end + MAX_PATTERN_BYTES);
                i = pattern(&bytes[..limit], &mut out, end, 0);
                while keyword == b"case" && bytes[..limit].get(i) == Some(&b',') {
                    i = pattern(&bytes[..limit], &mut out, i + 1, 0);
                }
            }
        } else if rest[0].is_ascii_digit() {
            let mut end = i;
            while end < bytes.len() && (is_name(bytes[end]) || bytes[end] == b'.') {
                end += 1;
            }
            if i == 0 || bytes[i - 1] != b'.' {
                blank_leading_zeros(&bytes[i..end], &mut out[i..end]);
            }
            i = end;
        } else {
            i += 1;
        }
    }
    for byte in out.iter_mut().filter(|b| **b == 0) {
        *byte = b' ';
    }
    (out != bytes)
        .then(|| String::from_utf8(out).ok())
        .flatten()
}

/// Reads the pattern at `i`, blanking the qualifier of each record type in
/// it, and returns where it stopped.
fn pattern(bytes: &[u8], out: &mut [u8], i: usize, depth: u32) -> usize {
    let start = skip_trivia(bytes, i);
    let mut last = start;
    let mut end = name_end(bytes, start);
    if &bytes[start..end] == b"final" {
        return pattern_after_final(bytes, out, end, depth);
    }
    if start == end {
        return start;
    }
    loop {
        let dot = skip_trivia(bytes, end);
        if bytes.get(dot) != Some(&b'.') {
            break;
        }
        let next = skip_trivia(bytes, dot + 1);
        let next_end = name_end(bytes, next);
        if next == next_end {
            return next;
        }
        (last, end) = (next, next_end);
    }
    let mut open = skip_trivia(bytes, end);
    if bytes.get(open) == Some(&b'<') {
        open = skip_trivia(bytes, skip_type_arguments(bytes, open));
    }
    if bytes.get(open) != Some(&b'(') {
        return open;
    }
    for byte in &mut out[start..last] {
        if *byte != b'\n' && *byte != b'\r' {
            *byte = b' ';
        }
    }
    if depth >= MAX_PATTERN_DEPTH {
        return open;
    }
    let mut at = open + 1;
    loop {
        // One component: a nested pattern, or a type and a name.
        at = pattern(bytes, out, at, depth + 1);
        while let Some(&byte) = bytes.get(at) {
            if byte == b'<' {
                at = skip_type_arguments(bytes, at);
            } else if is_name(byte) || byte.is_ascii_whitespace() || b"[]?@.".contains(&byte) {
                at += 1;
            } else {
                break;
            }
        }
        match bytes.get(at) {
            Some(b',') => at += 1,
            Some(b')') => return skip_trivia(bytes, at + 1),
            _ => return at,
        }
    }
}

fn pattern_after_final(bytes: &[u8], out: &mut [u8], i: usize, depth: u32) -> usize {
    if depth >= MAX_PATTERN_DEPTH {
        return i;
    }
    pattern(bytes, out, i, depth + 1)
}

/// The end of the `<…>` that opens at `i`.
fn skip_type_arguments(bytes: &[u8], mut i: usize) -> usize {
    let mut open = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'<' => open += 1,
            b'>' => open -= 1,
            b'(' | b')' | b';' | b'{' | b'}' | b'"' | b'\'' => return i,
            _ => {}
        }
        i += 1;
        if open == 0 {
            break;
        }
    }
    i
}

/// `00d` -> ` 0d`: a decimal floating literal may start with zeros
/// (JLS §3.10.2), which the grammar takes for an octal integer.
fn blank_leading_zeros(literal: &[u8], out: &mut [u8]) {
    let digits = literal
        .iter()
        .take_while(|b| b.is_ascii_digit() || **b == b'_')
        .count();
    let floating = matches!(
        literal.get(digits),
        Some(b'.' | b'd' | b'D' | b'f' | b'F' | b'e' | b'E')
    );
    let zeros = literal[..digits.saturating_sub(1)]
        .iter()
        .take_while(|b| **b == b'0' || **b == b'_')
        .count();
    if floating {
        out[..zeros].fill(b' ');
    }
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

fn name_end(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && is_name(bytes[i]) {
        i += 1;
    }
    i
}

fn skip_trivia(bytes: &[u8], mut i: usize) -> usize {
    loop {
        while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        match skip_comment(bytes, i) {
            Some(end) => i = end,
            None => return i,
        }
    }
}

/// The end of the comment that starts at `i`, if one does.
fn skip_comment(bytes: &[u8], i: usize) -> Option<usize> {
    let rest = bytes.get(i..)?;
    let length = if rest.starts_with(b"//") {
        rest.iter().position(|b| *b == b'\n')
    } else if rest.starts_with(b"/*") {
        rest[2..]
            .windows(2)
            .position(|w| w == b"*/")
            .map(|at| at + 4)
    } else {
        return None;
    };
    Some(length.map_or(bytes.len(), |length| i + length))
}

/// The end of the literal that `quote` opens at `i`. A one-character quote
/// also ends at the line's end, so an unclosed one hides one line at most.
fn skip_quoted(bytes: &[u8], i: usize, quote: &[u8]) -> usize {
    let mut at = i + quote.len();
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
        } else if bytes[at..].starts_with(quote) {
            return at + quote.len();
        } else if quote.len() == 1 && bytes[at] == b'\n' {
            return at;
        } else {
            at += 1;
        }
    }
    bytes.len()
}
