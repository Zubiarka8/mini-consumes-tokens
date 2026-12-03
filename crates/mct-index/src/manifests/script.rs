//! Lexical boundaries shared by the static Gradle and Swift readers.

pub(super) enum Kind<'a> {
    Code,
    Comment,
    Quoted(&'a str),
    Incomplete,
}

pub(super) struct Token<'a> {
    pub start: usize,
    pub text: &'a str,
    pub kind: Kind<'a>,
}

pub(super) fn tokens(text: &str, dollar_interpolation: bool) -> impl Iterator<Item = Token<'_>> {
    let mut start = 0;
    std::iter::from_fn(move || {
        let rest = &text[start..];
        let (len, kind) = token(rest, dollar_interpolation, 0)?;
        let result = Token {
            start,
            text: &rest[..len],
            kind,
        };
        start += len;
        Some(result)
    })
}

fn token(text: &str, dollar_interpolation: bool, nesting: u8) -> Option<(usize, Kind<'_>)> {
    let first = text.chars().next()?;
    if text.starts_with("//") {
        return Some((text.find('\n').unwrap_or(text.len()), Kind::Comment));
    }
    if let Some(body) = text.strip_prefix("/*") {
        let mut depth = 1;
        let mut offset = 2;
        let mut rest = body;
        while let Some(at) = rest.find(['/', '*']) {
            offset += at;
            rest = &rest[at..];
            if rest.starts_with("*/") {
                depth -= 1;
                if depth == 0 {
                    return Some((offset + 2, Kind::Comment));
                }
            } else if rest.starts_with("/*") {
                depth += 1;
            } else {
                offset += 1;
                rest = &rest[1..];
                continue;
            }
            offset += 2;
            rest = &rest[2..];
        }
        return Some((text.len(), Kind::Incomplete));
    }
    let opener = if first == '#' && !dollar_interpolation {
        text.trim_start_matches('#')
    } else {
        text
    };
    let hashes = &text[..text.len() - opener.len()];
    let delimiter = ["\"\"\"", "'''", "\"", "'"]
        .into_iter()
        .find(|open| opener.starts_with(open));
    if let Some(delimiter) = delimiter {
        let body = &opener[delimiter.len()..];
        if let Some(close) = string_end(body, delimiter, hashes, dollar_interpolation, nesting) {
            let end = text.len() - body.len() + close + delimiter.len() + hashes.len();
            return Some((end, Kind::Quoted(&body[..close])));
        }
        return Some((text.len(), Kind::Incomplete));
    }
    Some((first.len_utf8().max(hashes.len()), Kind::Code))
}

fn string_end(
    body: &str,
    delimiter: &str,
    hashes: &str,
    dollar_interpolation: bool,
    nesting: u8,
) -> Option<usize> {
    let mut rest = body;
    while let Some(at) = rest.find(['\\', '$', '\'', '"']) {
        rest = &rest[at..];
        if rest
            .strip_prefix(delimiter)
            .is_some_and(|tail| tail.starts_with(hashes))
        {
            return Some(body.len() - rest.len());
        }
        if let Some(escape) = rest
            .strip_prefix('\\')
            .and_then(|tail| tail.strip_prefix(hashes))
        {
            rest = &escape[escape.chars().next()?.len_utf8()..];
        } else if dollar_interpolation && delimiter.starts_with('"') && rest.starts_with("${") {
            rest = interpolation_end(&rest[2..], nesting)?;
        } else {
            rest = &rest[1..];
        }
    }
    None
}

fn interpolation_end(mut text: &str, nesting: u8) -> Option<&str> {
    if nesting == 16 {
        return None;
    }
    let mut braces = 1;
    while let Some((len, kind)) = token(text, true, nesting + 1) {
        let (current, rest) = text.split_at(len);
        text = rest;
        if matches!(kind, Kind::Code) {
            match current {
                "{" => braces += 1,
                "}" => {
                    braces -= 1;
                    if braces == 0 {
                        return Some(text);
                    }
                }
                _ => {}
            }
        }
    }
    None
}
