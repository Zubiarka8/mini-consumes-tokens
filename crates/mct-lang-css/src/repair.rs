//! A second chance for valid CSS the pinned grammar rejects.
//!
//! `tree-sitter-css` 0.25 has no rule for much of CSS Syntax 3: a URL token
//! (`url(../a-32.svg)`), a named `@container`, a range `@media`, a fractional
//! keyframe (`33.3%`), `.theme &`, a `{}` custom property value and more. One
//! such construct would drop a whole stylesheet from the index.
//!
//! [`mask`] reads the file with the block structure of CSS Syntax 3 §5 and
//! rewrites what the extraction never looks at (at-rule preludes, values,
//! the arguments of most functional pseudo-classes) into filler the grammar accepts. Every
//! byte keeps its offset and every newline stays, so node ranges are valid in
//! the original text, which is where names are read from. What is extracted is
//! kept: selectors, `@import` targets, `@keyframes` names, custom properties,
//! `var()` reads, animation names and `content` strings. A file whose own
//! structure is broken (an unclosed block, bracket, string or comment) is not
//! repaired and stays a syntax error.

use mct_core::MAX_TRAVERSAL_DEPTH;

/// The rewritten source, same length and same newlines.
pub(crate) struct Masked {
    pub(crate) bytes: Vec<u8>,
    /// Byte ranges of custom properties with no value at all (`--x:;`): valid
    /// CSS, but there is no byte to hold the value the grammar requires, so
    /// the declaration is blanked and reported here.
    pub(crate) empty_properties: Vec<(usize, usize)>,
}

/// What stands for `&`: the grammar's descendant operator knows `*` and not
/// `&` (`.dark &`). The walker tells them apart by the original text.
const NESTING: u8 = b'*';

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Keyframes,
    Other,
}

/// `source` masked, or `None` when its structure is not valid CSS.
pub(crate) fn mask(source: &str) -> Option<Masked> {
    let src = source.as_bytes();
    let mut masker = Masker {
        src,
        out: src.to_vec(),
        empty_properties: Vec::new(),
    };
    let mut blocks: Vec<Block> = Vec::new();
    let mut at = if src.starts_with(b"\xEF\xBB\xBF") {
        3
    } else {
        0
    };
    loop {
        at = skip_space(src, at)?;
        let Some(&byte) = src.get(at) else {
            break;
        };
        match byte {
            b'}' => {
                blocks.pop()?;
                at += 1;
            }
            b';' => {
                masker.out[at] = b' ';
                at += 1;
            }
            _ => {
                let end = item_end(src, at)?;
                let opens = src[end] == b'{';
                if byte == b'@' {
                    let block = masker.at_rule(at, end);
                    if opens {
                        blocks.push(block);
                    }
                } else if opens {
                    if blocks.last() == Some(&Block::Keyframes) {
                        masker.fill(at, end, b"to");
                    } else {
                        masker.selectors(at, end, 0)?;
                    }
                    blocks.push(Block::Other);
                } else {
                    masker.declaration(at, end)?;
                }
                at = if src[end] == b'}' { end } else { end + 1 };
            }
        }
    }
    blocks.is_empty().then_some(Masked {
        bytes: masker.out,
        empty_properties: masker.empty_properties,
    })
}

struct Masker<'s> {
    src: &'s [u8],
    out: Vec<u8>,
    empty_properties: Vec<(usize, usize)>,
}

impl Masker<'_> {
    /// Overwrites one byte, never a newline: rows must not move.
    fn put(&mut self, at: usize, byte: u8) {
        if self.src[at] != b'\n' {
            self.out[at] = byte;
        }
    }

    /// `text` at `from`, then blanks up to `to`.
    fn fill(&mut self, from: usize, to: usize, text: &[u8]) {
        for at in from..to {
            self.put(at, text.get(at - from).copied().unwrap_or(b' '));
        }
    }

    /// One filler byte in `from..to`, at the first place that is no newline;
    /// whether there was one.
    fn placeholder(&mut self, from: usize, to: usize, byte: u8) -> bool {
        let place = (from..to).find(|&at| self.src[at] != b'\n');
        if let Some(at) = place {
            self.put(at, byte);
        }
        place.is_some()
    }

    /// Undoes the masking of `from..to`.
    fn keep(&mut self, from: usize, to: usize) {
        self.out[from..to].copy_from_slice(&self.src[from..to]);
    }

    /// Writes the identifier at `from..to` in the letters the grammar's
    /// `identifier` token knows: escapes and non-ASCII become `x`, and so does
    /// a leading `_`, which its descendant operator does not expect.
    fn identifier(&mut self, from: usize, to: usize) {
        self.keep(from, to);
        let mut at = from;
        while at < to {
            let next = ident_char_end(self.src, at).unwrap_or(at + 1).min(to);
            let plain = self.src[at].is_ascii_alphanumeric()
                || self.src[at] == b'-'
                || self.src[at] == b'_' && at > from;
            if !plain {
                for i in at..next {
                    self.put(i, b'x');
                }
            }
            at = next;
        }
    }

    /// Masks the at-rule whose keyword starts at `from` and whose prelude
    /// ends at `end`, and returns the kind of block it may open.
    fn at_rule(&mut self, from: usize, end: usize) -> Block {
        let src = self.src;
        let name_end = ident_end(src, from + 1).min(end);
        let name = src[from + 1..name_end].to_ascii_lowercase();
        let start = skip_space(src, name_end).unwrap_or(end).min(end);
        match (name.as_slice(), src[end]) {
            (b"import", b';') => {
                self.fill(from, end, b"@import");
                if let Some(quote @ (b'"' | b'\'')) = src.get(start) {
                    let close = string_end(src, start, *quote).unwrap_or(end);
                    self.keep(start, close.min(end));
                } else if let Some((open, close)) = url_token(src, start) {
                    self.keep(start, close + 1);
                    for (at, byte) in src.iter().enumerate().take(close).skip(open) {
                        if !byte.is_ascii_whitespace() {
                            self.put(at, b'x');
                        }
                    }
                } else if let Some(close) = function_end(src, start) {
                    self.keep(start, close);
                }
                Block::Other
            }
            (b"scope", b'{') => {
                // `&` in its block is the scoping root: the walker needs the
                // node kind, not the prelude.
                self.fill(from, end, b"@scope");
                Block::Other
            }
            (keyframes, b'{') if keyframes.ends_with(b"keyframes") => {
                self.fill(from, end, &src[from..name_end].to_ascii_lowercase());
                match src.get(start) {
                    Some(quote @ (b'"' | b'\'')) => {
                        let close = string_end(src, start, *quote).unwrap_or(end).min(end);
                        for at in start..close {
                            self.put(at, b'x');
                        }
                    }
                    _ => self.identifier(start, ident_end(src, start).min(end)),
                }
                Block::Keyframes
            }
            (b"property", b'{') => {
                self.fill(from, end, b"@property");
                self.identifier(start, ident_end(src, start).min(end));
                Block::Other
            }
            (_, last) => {
                self.fill(from, end, b"@x");
                // The grammar wants the `;` CSS lets the last statement of a
                // block leave out (`.a { @apply flex }`).
                if last == b'}' {
                    if let Some(at) = (from + 2..end).rev().find(|&at| src[at] != b'\n') {
                        self.put(at, b';');
                    }
                }
                Block::Other
            }
        }
    }

    fn declaration(&mut self, from: usize, end: usize) -> Option<()> {
        let src = self.src;
        // The IE `*zoom: 1` hack, and Tailwind 4's `--color-*: initial`.
        let name_start = from + usize::from(src[from] == b'*');
        let mut name_end = ident_end(src, name_start);
        if src.get(name_end) == Some(&b'*') && src[name_start..name_end].starts_with(b"--") {
            name_end += 1;
        }
        let colon = skip_space(src, name_end)?;
        if name_end == name_start || colon >= end || src[colon] != b':' {
            return None;
        }
        self.fill(from, colon, b"");
        self.identifier(name_start, name_end);
        let name = &src[name_start..name_end];
        if src[colon + 1..end].iter().all(|&byte| byte == b'\n') {
            if !name.starts_with(b"--") {
                return None;
            }
            self.fill(from, end, b"");
            if src[end] == b';' {
                self.put(end, b' ');
            }
            self.empty_properties.push((name_start, name_end));
            return Some(());
        }
        let animation =
            name.eq_ignore_ascii_case(b"animation") || name.eq_ignore_ascii_case(b"animation-name");
        let strings = animation || name.eq_ignore_ascii_case(b"content");
        self.value(colon + 1, end, animation, strings);
        Some(())
    }

    /// Blanks a value except what it names: `var()` reads anywhere, and
    /// outside any function the `words` of an animation and the `strings`.
    fn value(&mut self, from: usize, end: usize, words: bool, strings: bool) {
        let src = self.src;
        self.fill(from, end, b"");
        let mut kept = false;
        let mut depth = 0usize;
        let mut at = from;
        while at < end {
            let mut next = token_end(src, at).unwrap_or(end).min(end);
            match src[at] {
                b'!' => next = ident_end(src, skip_space(src, next).unwrap_or(end)).min(end),
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'"' | b'\'' if strings && depth == 0 && !src[at..next].contains(&b'\n') => {
                    self.keep(at, next);
                    kept = true;
                }
                _ if starts_ident(src, at) => {
                    if src.get(next) == Some(&b'(') {
                        if src[at..next].eq_ignore_ascii_case(b"var") {
                            kept |= self.var_read(at, next, end);
                        }
                    } else if words && depth == 0 {
                        self.identifier(at, next);
                        kept = true;
                    }
                }
                _ => {}
            }
            at = next;
        }
        if !kept {
            self.placeholder(from, end, b'x');
        }
    }

    /// Keeps `var(--name` of the call at `from` and closes it right there;
    /// its fallback is masked like the rest of the value.
    fn var_read(&mut self, from: usize, open: usize, end: usize) -> bool {
        let src = self.src;
        let name = skip_space(src, open + 1).unwrap_or(end);
        let name_end = ident_end(src, name);
        let close = (name_end..end).find(|&at| src[at] != b'\n');
        let (true, Some(close)) = (src[name.min(end)..].starts_with(b"--"), close) else {
            return false;
        };
        self.keep(from, open + 1);
        self.identifier(name, name_end);
        self.put(close, b')');
        true
    }

    fn selectors(&mut self, from: usize, end: usize, depth: u32) -> Option<()> {
        let src = self.src;
        let mut at = from;
        while at < end {
            let next = token_end(src, at)?.min(end);
            match src[at] {
                b'[' => {
                    let close = bracket_end(src, at)?;
                    self.fill(at + 1, close - 1, b"");
                    if src[at + 1..close - 1].iter().all(u8::is_ascii_whitespace)
                        || !self.placeholder(at + 1, close - 1, b'x')
                    {
                        return None;
                    }
                    at = close;
                    continue;
                }
                b'(' => {
                    let close = bracket_end(src, at)?;
                    self.arguments(at + 1, close - 1);
                    at = close;
                    continue;
                }
                b':' if src.get(at + 1).is_some_and(|_| starts_ident(src, at + 1)) => {
                    let name_end = ident_end(src, at + 1);
                    if src.get(name_end) == Some(&b'(') {
                        if depth < MAX_TRAVERSAL_DEPTH
                            && takes_selectors(&src[at + 1..name_end.min(end)])
                        {
                            let close = bracket_end(src, name_end)?;
                            self.selectors(name_end + 1, close - 1, depth + 1)?;
                            at = close;
                            continue;
                        }
                        // A neutral name makes the grammar accept any argument.
                        for i in at + 1..name_end {
                            self.put(i, b'x');
                        }
                    }
                    at = name_end;
                    continue;
                }
                b'&' => self.put(at, NESTING),
                // The descendant operator does not look past a comment.
                b'/' if src.get(at + 1) == Some(&b'*')
                    && (src[at - 1].is_ascii_whitespace()
                        || src.get(next).is_some_and(u8::is_ascii_whitespace)) =>
                {
                    self.fill(at, next, b"");
                }
                b'#' => {
                    // Not one token here: the name after it is read.
                    at += 1;
                    continue;
                }
                b'/' if src[at..end].starts_with(b"/deep/") => {
                    self.fill(at, at + 6, b"");
                    at += 6;
                    continue;
                }
                _ if starts_ident(src, at) => {
                    self.identifier(at, next);
                }
                _ => {}
            }
            at = next;
        }
        Some(())
    }

    /// Masks the arguments of a functional pseudo-class down to the `&`
    /// that nesting resolves.
    fn arguments(&mut self, from: usize, end: usize) {
        let src = self.src;
        if src[from..end].iter().all(u8::is_ascii_whitespace) {
            return;
        }
        self.fill(from, end, b"");
        let mut found = false;
        let mut at = from;
        while at < end {
            if src[at] == b'&' {
                self.put(at, NESTING);
                found = true;
            }
            at = token_end(src, at).unwrap_or(end);
        }
        if !found {
            self.placeholder(from, end, b'x');
        }
    }
}

/// The first byte at or after `at` that is neither whitespace nor in a
/// comment; `None` inside an unclosed comment.
fn skip_space(src: &[u8], mut at: usize) -> Option<usize> {
    loop {
        match src.get(at) {
            Some(byte) if byte.is_ascii_whitespace() => at += 1,
            Some(b'/') if src.get(at + 1) == Some(&b'*') => at = comment_end(src, at)?,
            // Not CSS, but the grammar reads `//` as a line comment.
            Some(b'/') if src.get(at + 1) == Some(&b'/') => {
                at = src[at..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(src.len(), |n| at + n);
            }
            _ => return Some(at),
        }
    }
}

/// Where the statement or declaration starting at `from` ends: its `{`, its
/// `;`, or the `}` of the block around it.
fn item_end(src: &[u8], from: usize) -> Option<usize> {
    // A custom property value may hold `{}`; no other declaration does.
    let custom = src[from..].starts_with(b"--")
        && skip_space(src, ident_end(src, from)).is_some_and(|at| src.get(at) == Some(&b':'));
    let mut at = from;
    loop {
        match src.get(at)? {
            b';' | b'}' => return Some(at),
            b'{' if !custom => return Some(at),
            b'(' | b'[' | b'{' => at = bracket_end(src, at)?,
            b')' | b']' => return None,
            _ => at = token_end(src, at)?,
        }
    }
}

/// The byte after the bracket that closes the one at `open`.
fn bracket_end(src: &[u8], open: usize) -> Option<usize> {
    let mut closers = Vec::new();
    let mut at = open;
    loop {
        match src.get(at)? {
            b'(' => closers.push(b')'),
            b'[' => closers.push(b']'),
            b'{' => closers.push(b'}'),
            byte @ (b')' | b']' | b'}') => {
                if closers.pop() != Some(*byte) {
                    return None;
                }
                if closers.is_empty() {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
        at = token_end(src, at)?;
    }
}

/// The byte after the token at `at`, as far as this module tells tokens
/// apart: a comment, a string, a whole URL token's name, an identifier, or
/// one character. `None` for an unclosed comment or string.
fn token_end(src: &[u8], at: usize) -> Option<usize> {
    match src[at] {
        b'/' if src.get(at + 1) == Some(&b'*') => comment_end(src, at),
        quote @ (b'"' | b'\'') => string_end(src, at, quote),
        // The digits and unit of `1e3px` or the hash `#fff` name nothing.
        byte if byte.is_ascii_digit() || byte == b'#' => Some(ident_end(src, at + 1)),
        _ => match url_token(src, at) {
            Some((_, close)) => Some(close + 1),
            None => Some(ident_end(src, at).max(at + 1)),
        },
    }
}

/// The contents of the unquoted `url(…)` at `at`, whose text is opaque.
fn url_token(src: &[u8], at: usize) -> Option<(usize, usize)> {
    if !src.get(at..at + 4)?.eq_ignore_ascii_case(b"url(") {
        return None;
    }
    let open = at + 4;
    let first = src[open..].iter().find(|b| !b.is_ascii_whitespace())?;
    if matches!(first, b'"' | b'\'') {
        return None;
    }
    let mut close = open;
    while src.get(close).is_some_and(|&b| b != b')') {
        close += if src[close] == b'\\' { 2 } else { 1 };
    }
    // Unclosed, it runs past the end of the file, where every caller stops.
    Some((open, close))
}

/// Whether the functional pseudo-class or pseudo-element `name` takes a
/// selector list, CSS Modules' `:global()` and `:local()` included.
pub(crate) fn takes_selectors(name: &[u8]) -> bool {
    const NAMES: &[&[u8]] = &[
        b"is",
        b"where",
        b"not",
        b"has",
        b"host",
        b"host-context",
        b"slotted",
        b"-webkit-any",
        b"-moz-any",
        b"global",
        b"local",
    ];
    NAMES.iter().any(|known| name.eq_ignore_ascii_case(known))
}

/// The byte after the function call at `at`, when there is one.
fn function_end(src: &[u8], at: usize) -> Option<usize> {
    let open = ident_end(src, at);
    (open > at && src.get(open) == Some(&b'(')).then(|| bracket_end(src, open))?
}

fn comment_end(src: &[u8], at: usize) -> Option<usize> {
    src[at + 2..]
        .windows(2)
        .position(|pair| pair == b"*/")
        .map(|n| at + 2 + n + 2)
}

/// The byte after the closing quote; `None` when a raw newline or the end of
/// the file comes first.
fn string_end(src: &[u8], at: usize, quote: u8) -> Option<usize> {
    let mut at = at + 1;
    loop {
        match *src.get(at)? {
            b'\\' if src.get(at + 1) == Some(&b'\r') && src.get(at + 2) == Some(&b'\n') => at += 3,
            b'\\' => at += 2,
            b'\n' => return None,
            byte if byte == quote => return Some(at + 1),
            _ => at += 1,
        }
    }
}

fn starts_ident(src: &[u8], at: usize) -> bool {
    !src[at].is_ascii_digit() && ident_char_end(src, at).is_some()
}

/// The end of the run of identifier characters at `at` (`at` when none).
fn ident_end(src: &[u8], mut at: usize) -> usize {
    while let Some(next) = ident_char_end(src, at) {
        at = next;
    }
    at
}

/// The byte after the identifier character at `at`: a letter, digit, `-`,
/// `_`, non-ASCII byte or escape (CSS Syntax 3 §4.3.7).
fn ident_char_end(src: &[u8], at: usize) -> Option<usize> {
    match *src.get(at)? {
        b'\\' => {
            let hex = src[at + 1..]
                .iter()
                .take(6)
                .take_while(|b| b.is_ascii_hexdigit())
                .count();
            let end = at + 1 + hex;
            match src.get(end) {
                Some(b'\n') if hex == 0 => None,
                Some(b' ' | b'\t' | b'\n') if hex > 0 => Some(end + 1),
                Some(_) if hex == 0 => Some(end + 1),
                None if hex == 0 => None,
                _ => Some(end),
            }
        }
        byte if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') || !byte.is_ascii() => {
            Some(at + 1)
        }
        _ => None,
    }
}
