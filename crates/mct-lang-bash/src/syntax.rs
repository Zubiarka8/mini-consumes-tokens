//! Whether bash would accept a script, decided from its text alone.
//!
//! tree-sitter-bash cannot tell: it accepts broken scripts (`ls; fi`) and
//! misreads valid ones (`if ! { a; }; then …`). Only files that need a
//! grammar repair are checked here, before their errors are repaired away.
//!
//! The parser follows bash's grammar down to words. Like `bash -n` it does not
//! look inside backticks, here-documents or arithmetic. Extended globs always
//! count as enabled, because `shopt` only takes effect at run time.

use std::cell::Cell;

/// Nesting beyond this is rejected instead of risking the stack.
const MAX_DEPTH: usize = 100;

const CLOSING_WORDS: &[&str] = &["then", "elif", "else", "fi", "do", "done", "esac", "}"];
const COMPOUND_WORDS: &[&str] = &["if", "while", "until", "for", "select", "case", "{", "[["];
/// Builtins whose arguments can be `name=(…)`.
const ASSIGNMENT_BUILTINS: &[&[u8]] = &[
    b"alias",
    b"declare",
    b"eval",
    b"export",
    b"let",
    b"local",
    b"readonly",
    b"typeset",
];
/// Longest first, so that a prefix never wins.
const REDIRECTS: &[&str] = &[
    "&>>", "<<<", "<<-", "&>", "<<", "<&", "<>", ">>", ">&", ">|", "<", ">",
];
const BINARY_TESTS: &[&str] = &[
    "=", "==", "!=", "-eq", "-ne", "-lt", "-le", "-gt", "-ge", "-nt", "-ot", "-ef",
];
const UNARY_TESTS: &[u8] = b"abcdefghknoprstuvwxzGLNORS";

pub(crate) fn is_valid(source: &str) -> bool {
    let mut script = Script {
        source: source.as_bytes(),
        at: 0,
        depth: 0,
        posix: is_sh(source),
        // `((` is tried as arithmetic, then as subshells, which nests badly.
        fuel: Cell::new(source.len().saturating_mul(64).saturating_add(4096)),
        heredocs: Vec::new(),
    };
    let parsed = script.list(true).is_some() && script.peek().is_none();
    parsed && script.fuel.get() > 0
}

/// `name=`, `name+=` or `name[subscript]=`.
fn is_assigned_name(word: &[u8]) -> bool {
    let Some(target) = word.strip_suffix(b"=") else {
        return false;
    };
    let target = target.strip_suffix(b"+").unwrap_or(target);
    let name = target
        .split(|&byte| byte == b'[')
        .next()
        .unwrap_or_default();
    let subscripted = name.len() < target.len();
    !name.is_empty()
        && name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        && (!subscripted || target.ends_with(b"]"))
}

fn is_sh(source: &str) -> bool {
    let first = source.lines().next().unwrap_or_default();
    let mut words = first
        .strip_prefix("#!")
        .unwrap_or_default()
        .split([' ', '/']);
    words.any(|word| word == "sh")
}

/// Every method that parses returns `None` on a syntax error.
struct Script<'a> {
    source: &'a [u8],
    at: usize,
    depth: usize,
    /// In a `sh` script a `'` is literal in `"${a:-don't}"`; bash pairs it.
    posix: bool,
    fuel: Cell<usize>,
    /// The here-documents that start on the next line.
    heredocs: Vec<Heredoc>,
}

struct Heredoc {
    delimiter: Vec<u8>,
    /// `<<-`: lines lose their leading tabs.
    strips_tabs: bool,
    /// A quoted delimiter: a `\\` at the end of a line does not join the next.
    literal: bool,
}

impl Script<'_> {
    fn peek(&self) -> Option<u8> {
        self.peek_at(0)
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.fuel.set(self.fuel.get().saturating_sub(1));
        if self.fuel.get() == 0 {
            return None;
        }
        self.source.get(self.at + offset).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        self.source
            .get(self.at..)
            .is_some_and(|rest| rest.starts_with(text.as_bytes()))
    }

    fn eat(&mut self, text: &str) -> bool {
        let found = self.starts_with(text);
        if found {
            self.at += text.len();
        }
        found
    }

    fn expect(&mut self, text: &str) -> Option<()> {
        self.eat(text).then_some(())
    }

    /// Whether an unquoted word would stop `offset` bytes from here.
    fn word_ends(&self, mut offset: usize) -> bool {
        while self.peek_at(offset) == Some(b'\\') && self.peek_at(offset + 1) == Some(b'\n') {
            offset += 2;
        }
        match self.peek_at(offset) {
            Some(b'\r') => self.peek_at(offset + 1) == Some(b'\n'),
            // `<(…)` is part of a word.
            Some(b'<' | b'>') => self.peek_at(offset + 1) != Some(b'('),
            Some(byte) => b" \t\n;&|()".contains(&byte),
            None => true,
        }
    }

    fn at_word(&self, word: &str) -> bool {
        self.starts_with(word) && self.word_ends(word.len())
    }

    fn at_any(&self, words: &[&str]) -> bool {
        words.iter().any(|word| self.at_word(word))
    }

    fn eat_word(&mut self, word: &str) -> bool {
        self.blanks();
        self.at_word(word) && self.eat(word)
    }

    fn expect_word(&mut self, word: &str) -> Option<()> {
        self.eat_word(word).then_some(())
    }

    /// Skips blanks, escaped line breaks and a comment.
    fn blanks(&mut self) {
        while let Some(byte) = self.peek() {
            match (byte, self.peek_at(1)) {
                (b' ' | b'\t', _) | (b'\r', Some(b'\n')) => self.at += 1,
                (b'\\', Some(b'\n')) => self.at += 2,
                (b'#', _) => {
                    while self.peek().is_some_and(|byte| byte != b'\n') {
                        self.at += 1;
                    }
                }
                _ => break,
            }
        }
    }

    /// Skips blanks and line breaks, with the here-documents they start.
    fn lines(&mut self) {
        self.blanks();
        while self.eat("\n") {
            for heredoc in std::mem::take(&mut self.heredocs) {
                self.skip_heredoc(&heredoc);
            }
            self.blanks();
        }
    }

    fn skip_heredoc(&mut self, heredoc: &Heredoc) {
        let mut joined = false;
        while self.peek().is_some() {
            let rest = self.source.get(self.at..).unwrap_or_default();
            let mut line = rest.split(|&byte| byte == b'\n').next().unwrap_or_default();
            self.at = (self.at + line.len() + 1).min(self.source.len());
            line = line.strip_suffix(b"\r").unwrap_or(line);
            while let Some(stripped) = line.strip_prefix(b"\t").filter(|_| heredoc.strips_tabs) {
                line = stripped;
            }
            if line == heredoc.delimiter && !joined {
                break;
            }
            let backslashes = line.iter().rev().take_while(|&&byte| byte == b'\\').count();
            joined = !heredoc.literal && backslashes % 2 == 1;
        }
    }

    fn nested(&mut self, parse: impl FnOnce(&mut Self) -> Option<()>) -> Option<()> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let parsed = parse(self);
        self.depth -= 1;
        parsed
    }

    /// Commands up to a word or operator that closes the enclosing construct.
    fn list(&mut self, may_be_empty: bool) -> Option<()> {
        let mut empty = true;
        loop {
            self.lines();
            let closed = matches!(self.peek(), None | Some(b')'))
                || self.starts_with(";;")
                || self.starts_with(";&")
                || self.at_any(CLOSING_WORDS);
            if closed {
                break;
            }
            self.and_or()?;
            empty = false;
            self.blanks();
            match self.peek() {
                Some(b';') if !matches!(self.peek_at(1), Some(b';' | b'&')) => self.at += 1,
                Some(b'&') => self.at += 1,
                Some(b'\n') => {}
                _ => break,
            }
        }
        (may_be_empty || !empty).then_some(())
    }

    fn and_or(&mut self) -> Option<()> {
        self.pipeline()?;
        self.blanks();
        while self.eat("&&") || self.eat("||") {
            self.lines();
            self.pipeline()?;
            self.blanks();
        }
        Some(())
    }

    fn pipeline(&mut self) -> Option<()> {
        let mut prefixed = false;
        while self.eat_word("!") || self.eat_word("time") {
            self.eat_word("-p");
            prefixed = true;
        }
        self.blanks();
        let other = ["&&", ";;", ";&"].iter().any(|text| self.starts_with(text));
        if prefixed && !other && matches!(self.peek(), None | Some(b'\n' | b';' | b'&')) {
            return Some(());
        }
        self.nested(Self::command)?;
        self.blanks();
        while !self.starts_with("||") && (self.eat("|&") || self.eat("|")) {
            self.lines();
            self.nested(Self::command)?;
            self.blanks();
        }
        Some(())
    }

    fn at_compound(&self) -> bool {
        self.peek() == Some(b'(') || self.at_any(COMPOUND_WORDS)
    }

    fn command(&mut self) -> Option<()> {
        self.blanks();
        if self.at_compound() {
            self.compound()
        } else if self.eat_word("function") {
            self.blanks();
            self.word()?;
            self.blanks();
            let after_name = self.at;
            if self.eat("(") {
                self.blanks();
                if !self.eat(")") {
                    // `function f (a)`: the body is a subshell.
                    self.at = after_name;
                }
            }
            self.function_body()
        } else if self.eat_word("coproc") {
            self.blanks();
            let start = self.at;
            if !self.at_compound() {
                self.word()?;
                self.blanks();
            }
            if self.at_compound() {
                return self.compound();
            }
            self.at = start;
            self.simple()
        } else if self.at_any(CLOSING_WORDS) || self.at_any(&["]]", "in", "!"]) {
            None
        } else {
            self.simple()
        }
    }

    fn function_body(&mut self) -> Option<()> {
        self.lines();
        self.at_compound().then_some(())?;
        self.nested(Self::compound)
    }

    fn compound(&mut self) -> Option<()> {
        let start = self.at;
        if self.eat("((") && self.arithmetic().is_some() {
            return self.redirects();
        }
        self.at = start;
        if self.eat("(") {
            self.list(false)?;
            self.expect(")")?;
        } else if self.eat_word("{") {
            self.list(false)?;
            self.expect_word("}")?;
        } else if self.eat_word("[[") {
            self.test_or()?;
            self.expect_word("]]")?;
        } else if self.eat_word("if") {
            self.list(false)?;
            self.expect_word("then")?;
            self.list(false)?;
            while self.eat_word("elif") {
                self.list(false)?;
                self.expect_word("then")?;
                self.list(false)?;
            }
            if self.eat_word("else") {
                self.list(false)?;
            }
            self.expect_word("fi")?;
        } else if self.eat_word("while") || self.eat_word("until") {
            self.list(false)?;
            self.expect_word("do")?;
            self.list(false)?;
            self.expect_word("done")?;
        } else if self.eat_word("for") || self.eat_word("select") {
            self.for_loop()?;
        } else {
            self.expect_word("case")?;
            self.case()?;
        }
        self.redirects()
    }

    fn for_loop(&mut self) -> Option<()> {
        self.blanks();
        if self.eat("((") {
            let start = self.at;
            self.arithmetic()?;
            let clauses = self.source.get(start..self.at).unwrap_or_default();
            if clauses.iter().filter(|&&byte| byte == b';').count() != 2 {
                return None;
            }
            self.blanks();
            self.eat(";");
        } else {
            self.word()?;
            self.blanks();
            if !self.eat(";") {
                self.lines();
                if self.eat_word("in") {
                    self.blanks();
                    while self.has_word() {
                        self.word()?;
                        self.blanks();
                    }
                    if !self.eat(";") && self.peek() != Some(b'\n') {
                        return None;
                    }
                }
            }
        }
        self.lines();
        let close = if self.eat_word("{") {
            "}"
        } else {
            self.expect_word("do")?;
            "done"
        };
        self.list(false)?;
        self.expect_word(close)
    }

    fn case(&mut self) -> Option<()> {
        self.blanks();
        self.word()?;
        self.lines();
        self.expect_word("in")?;
        loop {
            self.lines();
            if self.eat_word("esac") {
                return Some(());
            }
            self.eat("(");
            loop {
                self.blanks();
                self.word()?;
                self.blanks();
                if !self.eat("|") {
                    break;
                }
            }
            self.expect(")")?;
            self.list(true)?;
            if !(self.eat(";;&") || self.eat(";;") || self.eat(";&")) {
                return self.expect_word("esac");
            }
        }
    }

    fn test_or(&mut self) -> Option<()> {
        loop {
            self.nested(Self::test_term)?;
            self.lines();
            if !(self.eat("&&") || self.eat("||")) {
                return Some(());
            }
        }
    }

    fn test_term(&mut self) -> Option<()> {
        self.lines();
        if self.eat_word("!") {
            return self.nested(Self::test_term);
        }
        if self.eat("(") {
            self.test_or()?;
            return self.expect(")");
        }
        let start = self.at;
        self.operand()?;
        let first = self.source.get(start..self.at).unwrap_or_default();
        let unary = matches!(first, [b'-', letter] if UNARY_TESTS.contains(letter));
        self.blanks();
        if unary {
            return self.operand();
        }
        if self.eat_word("=~") {
            self.blanks();
            return self.regex();
        }
        let binary = BINARY_TESTS.iter().any(|operator| self.eat_word(operator));
        if binary || self.eat("<") || self.eat(">") {
            self.blanks();
            return self.operand();
        }
        // Only a finished comparison may be followed by a line break.
        (self.peek() != Some(b'\n')).then_some(())
    }

    fn operand(&mut self) -> Option<()> {
        (!self.at_word("]]")).then_some(())?;
        self.word()
    }

    /// The right side of `=~`, where `(`, `|` and blanks in groups are literal.
    fn regex(&mut self) -> Option<()> {
        let start = self.at;
        let mut groups = 0usize;
        while let Some(byte) = self.peek() {
            match byte {
                b'(' => groups += 1,
                b')' if groups == 0 => break,
                b')' => groups -= 1,
                b' ' | b'\t' | b'\n' | b';' | b'&' | b'<' | b'>' if groups == 0 => break,
                _ => {
                    self.word_part(false)?;
                    continue;
                }
            }
            self.at += 1;
        }
        (groups == 0 && self.at > start).then_some(())
    }

    /// Assignments, words and redirects, or a function definition.
    fn simple(&mut self) -> Option<()> {
        let (mut parts, mut words) = (0usize, 0usize);
        let mut takes_arrays = false;
        let mut redirected = false;
        loop {
            self.blanks();
            if self.at_redirect().is_some() {
                self.redirect()?;
                redirected = parts > 0;
            } else if !self.has_word() {
                break;
            } else if words == 0 && self.assignment()? {
                // `a=1 >b c=(d)`: bash takes no array here.
                if redirected && self.peek() == Some(b'(') {
                    return None;
                }
                self.value()?;
            } else {
                let start = self.at;
                self.word()?;
                let word = self.source.get(start..self.at).unwrap_or_default();
                if words == 0 {
                    takes_arrays = ASSIGNMENT_BUILTINS.contains(&word);
                } else if takes_arrays && is_assigned_name(word) {
                    self.value()?;
                }
                words += 1;
                self.blanks();
                if parts == 0 && self.eat("(") {
                    self.blanks();
                    self.expect(")")?;
                    return self.function_body();
                }
            }
            parts += 1;
        }
        (parts > 0).then_some(())
    }

    /// Skips `name=`, `name+=` or `name[subscript]=` when one starts here. As
    /// in bash, `name[` must be closed even when no assignment follows.
    fn assignment(&mut self) -> Option<bool> {
        let start = self.at;
        if self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            return Some(false);
        }
        self.name();
        if self.at == start {
            return Some(false);
        }
        if self.peek() == Some(b'[') {
            self.subscript()?;
        }
        let assigns = self.eat("+=") || self.eat("=");
        if !assigns {
            self.at = start;
        }
        Some(assigns)
    }

    fn name(&mut self) {
        while self
            .peek()
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            self.at += 1;
        }
    }

    fn subscript(&mut self) -> Option<()> {
        self.expect("[")?;
        let mut open = 0usize;
        loop {
            match self.peek()? {
                b'[' => open += 1,
                b']' if open == 0 => break,
                b']' => open -= 1,
                _ => {
                    self.word_part(false)?;
                    continue;
                }
            }
            self.at += 1;
        }
        self.expect("]")
    }

    /// What follows the `=` of an assignment: an array, a word or nothing.
    fn value(&mut self) -> Option<()> {
        if self.eat("(") {
            self.array()?;
        }
        if self.has_word() {
            self.rest_of_word()?;
        }
        Some(())
    }

    fn array(&mut self) -> Option<()> {
        loop {
            self.lines();
            if self.eat(")") {
                return Some(());
            }
            let start = self.at;
            let bracketed = self.peek() == Some(b'[');
            if bracketed {
                self.subscript()?;
            }
            let keyed = bracketed && (self.eat("+=") || self.eat("="));
            if !keyed {
                self.at = start;
            }
            if !keyed || self.has_word() {
                self.word()?;
            }
        }
    }

    fn redirects(&mut self) -> Option<()> {
        self.blanks();
        while self.at_redirect().is_some() {
            self.redirect()?;
            self.blanks();
        }
        Some(())
    }

    /// The length of the `2` or `{name}` before a redirect that starts here.
    fn at_redirect(&self) -> Option<usize> {
        let rest = self.source.get(self.at..).unwrap_or_default();
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let name = rest.strip_prefix(b"{").map_or(0, |rest| {
            rest.iter()
                .take_while(|&&byte| byte.is_ascii_alphanumeric() || byte == b'_')
                .count()
        });
        let named = name > 0 && rest.get(name + 1) == Some(&b'}');
        let prefix = if named { name + 2 } else { digits };
        let operator = rest.get(prefix..).unwrap_or_default();
        match operator {
            [b'<' | b'>', b'(', ..] => None,
            [b'<' | b'>', ..] => Some(prefix),
            [b'&', b'>', ..] if prefix == 0 => Some(0),
            _ => None,
        }
    }

    fn redirect(&mut self) -> Option<()> {
        self.at += self.at_redirect()?;
        let operator = *REDIRECTS
            .iter()
            .find(|operator| self.starts_with(operator))?;
        self.expect(operator)?;
        self.blanks();
        let start = self.at;
        if operator.ends_with('&') {
            // `2>&1>f` is two redirects.
            self.rest_of_word()?;
        } else {
            self.word()?;
        }
        if operator == "<<" || operator == "<<-" {
            let word = self.source.get(start..self.at).unwrap_or_default();
            let is_quote = |byte: &u8| b"'\"\\".contains(byte);
            self.heredocs.push(Heredoc {
                delimiter: word
                    .iter()
                    .copied()
                    .filter(|byte| !is_quote(byte))
                    .collect(),
                strips_tabs: operator == "<<-",
                literal: word.iter().any(is_quote),
            });
        }
        Some(())
    }

    fn has_word(&self) -> bool {
        self.peek().is_some() && !self.word_ends(0)
    }

    fn word(&mut self) -> Option<()> {
        // `2` in `2>` belongs to the redirect.
        self.at_redirect().is_none().then_some(())?;
        self.rest_of_word()
    }

    fn rest_of_word(&mut self) -> Option<()> {
        let start = self.at;
        loop {
            if self.has_word() {
                self.word_part(false)?;
            } else if self.at > start && self.at_glob_group() {
                self.at += 1;
                self.nested(Self::group)?;
            } else {
                return (self.at > start).then_some(());
            }
        }
    }

    /// The `(` of `?(…)`, `*(…)`, `+(…)`, `@(…)` or `!(…)`, but not of a
    /// function named `a+()`.
    fn at_glob_group(&self) -> bool {
        let before = self.at.checked_sub(1).and_then(|at| self.source.get(at));
        self.peek() == Some(b'(')
            && self.peek_at(1) != Some(b')')
            && before.is_some_and(|byte| b"?*+@!".contains(byte))
    }

    /// One byte, or a whole quotation, expansion or group.
    fn word_part(&mut self, in_quotes: bool) -> Option<()> {
        match self.peek()? {
            b'\\' => self.at = (self.at + 2).min(self.source.len()),
            b'\'' if !in_quotes => {
                self.at += 1;
                self.until(b'\'')?;
            }
            b'"' => {
                self.at += 1;
                while !self.eat("\"") {
                    if self.peek()? == b'\'' {
                        self.at += 1;
                    } else {
                        self.word_part(true)?;
                    }
                }
            }
            b'`' => {
                self.at += 1;
                while !self.eat("`") {
                    let escaped = self.peek()? == b'\\';
                    self.at += if escaped { 2 } else { 1 };
                }
            }
            b'$' => return self.nested(|script| script.expansion(in_quotes)),
            b'<' | b'>' if !in_quotes && self.peek_at(1) == Some(b'(') => {
                self.at += 2;
                return self.nested(Self::substitution);
            }
            _ => self.at += 1,
        }
        Some(())
    }

    fn until(&mut self, close: u8) -> Option<()> {
        while self.peek()? != close {
            self.at += 1;
        }
        self.at += 1;
        Some(())
    }

    fn substitution(&mut self) -> Option<()> {
        self.list(true)?;
        self.expect(")")
    }

    fn group(&mut self) -> Option<()> {
        while !self.eat(")") {
            if self.eat("(") {
                self.nested(Self::group)?;
            } else {
                self.word_part(false)?;
            }
        }
        Some(())
    }

    fn expansion(&mut self, in_quotes: bool) -> Option<()> {
        self.expect("$")?;
        let start = self.at;
        if self.eat("((") && self.arithmetic().is_some() {
            return Some(());
        }
        self.at = start;
        match self.peek() {
            Some(b'(') => {
                self.at += 1;
                self.substitution()
            }
            Some(b'{') => {
                self.at += 1;
                self.parameter(in_quotes)
            }
            Some(b'[') => self.subscript(),
            Some(b'\'') if !in_quotes => {
                self.at += 1;
                while !self.eat("'") {
                    let escaped = self.peek()? == b'\\';
                    self.at += if escaped { 2 } else { 1 };
                }
                Some(())
            }
            _ => Some(()),
        }
    }

    /// The rest of `${…}`.
    fn parameter(&mut self, in_quotes: bool) -> Option<()> {
        if matches!(self.peek(), Some(b'#' | b'!')) && self.peek_at(1) != Some(b'}') {
            self.at += 1;
        }
        self.name();
        if self.peek() == Some(b'[') {
            self.subscript()?;
        }
        let takes_pattern = matches!(self.peek(), Some(b'#' | b'%' | b'/' | b'^' | b','));
        let literal_quote = self.posix && in_quotes && !takes_pattern;
        while !self.eat("}") {
            if literal_quote && self.peek()? == b'\'' {
                self.at += 1;
            } else {
                self.word_part(false)?;
            }
        }
        Some(())
    }

    /// The rest of `((…))`; `None` also when it is a nested subshell instead.
    fn arithmetic(&mut self) -> Option<()> {
        let mut open = 0usize;
        loop {
            match self.peek()? {
                b'(' => open += 1,
                b')' if open == 0 => return self.expect("))"),
                b')' => open -= 1,
                b'<' | b'>' => {}
                _ => {
                    self.word_part(false)?;
                    continue;
                }
            }
            self.at += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_valid;

    // Verdicts of `bash -n`, bash 5.3.
    const VALID: &[&str] = &[
        ">f a=(b) c",
        "x=1 a=(b)c",
        "a+() { b; }",
        "if ! { a; }; then b; fi",
        "a= b=c\nif d; then e; fi",
        "a 2>&1>b 2>&1<<E\nif\nE",
        "a=1>b",
        "function a (b)",
        "cat <<E\na\\\nE\n}",
        "[[ 2 > 1 ]]",
        "! &",
        "time &",
        "a | time b",
        "! time ! a",
        "time -p -p a",
        "! -p a",
        "for ((;;)) { a; }",
        "for ((a;b;c)); do d; done",
        "for i\ndo a; done",
        "for i;\n do a; done",
        "for i do a; done",
        "x() (a)",
        "x() [[ a ]]",
        "coproc a b",
        "coproc A { b; }",
        "\"x\"() { a; }",
        "declare a=(b)",
        "a=(b)c",
        "a[1]=(b)",
        "case a in esac",
        "case a in b) esac",
        "case a in (esac) b;; esac",
        "[[ a =~ b|c ]]",
        "[[ a =~ (b c) ]]",
        "a() { b; } > c",
        "> a",
        "2> a b",
        "a 2>& 1",
        "a <<E",
        "$(a;)",
        "`if`",
        "a=(b\nc # d\n)",
        "((a) )",
        "( (a) )",
        "((a);(b))",
        "echo $((a) )",
        "if a; then b; fi | { c; }",
        "x=1 then",
        ">f then",
        "time",
        "a <<<b <<<c d",
        "select x; do a; done",
        "[[ ! ( a && b ) ]]",
        "[[ a < b ]]",
        "echo ${a:+(;}",
        "echo ${ a; }",
        "a[1 + 2]=3",
        "echo ls[ x",
        "x=$((1 + (2)))",
        "x=$[1+2]",
        "echo a >(b)",
        "a > >(b)",
        "function if { a; }",
        "for if in a; do b; done",
        "for 1 in a; do b; done",
        "for a.b in a; do b; done",
        "case if in if) a;; esac",
    ];
    const INVALID: &[&str] = &[
        "a=1 >b c=(d)",
        "case a in b) time ;; esac",
        "case a in b) ! ;; esac",
        "cat <<'E'\na\\\nE\n}",
        "cat <<E\na\\\\\nE\n}",
        "a | ! b",
        "( ! )",
        "in",
        "declare $a=(b)",
        "a=([)",
        "a=([b c)",
        "[[ 2>1 ]]",
        "for i in 2>f; do a; done",
        "! && a",
        "! | a",
        "time | a",
        "a | ! b",
        "\"${d:+'}\"",
        "x=\"${d:-don't}\"",
        "for ((a;b)); do d; done",
        "for i; in a; do b; done",
        "x() a",
        "x () { a; } b",
        "function x a",
        "coproc A b { c; }",
        "x= y() { a; }",
        "echo a=(b)",
        "command declare a=(b)",
        "sudo declare a=(b)",
        "case a in b) c esac",
        "[[ a\n && b ]]",
        "[[ -f\n a ]]",
        "[[ a = (b) ]]",
        "[[ a b ]]",
        "[[ ]]",
        "{ a; } { b; }",
        "(a) (b)",
        "if a; then b; fi c",
        "{ a }",
        "a; ; b",
        "a & ; b",
        "a &; b",
        "; a",
        "a &&",
        "$(a",
        "$(;)",
        "echo $(if)",
        "\"$(if)\"",
        "a=(b;c)",
        "a=(b (c))",
        "((a)",
        "echo $((a)",
        "}",
        "then",
        "\\\nfi",
        "[[ -a = b ]]",
        "[[ -z = b ]]",
        "echo ${a",
        "a[1 + 2",
        "ls[ x",
        "until a; do b; done c",
        "((a))b",
        "((a)) b",
        "a >  2>b",
        "if() { a; }",
    ];

    #[test]
    fn agrees_with_bash() {
        for script in VALID {
            assert!(is_valid(script), "{script}");
        }
        for script in INVALID {
            assert!(!is_valid(script), "{script}");
        }
    }

    /// Unlike bash: a checkout on Windows can turn valid scripts into this.
    #[test]
    fn windows_line_endings_are_blanks() {
        assert!(is_valid("if a; then\r\n  b\r\nfi\r\n"));
        assert!(!is_valid("ls; fi\r\n"));
    }

    #[test]
    fn a_quote_in_a_default_is_literal_in_sh() {
        let script = "x=\"${a:-don't}\"\n";
        assert!(is_valid(&format!("#!/bin/sh\n{script}")));
        assert!(!is_valid(&format!("#!/bin/bash\n{script}")));
    }

    #[test]
    fn deep_or_ambiguous_nesting_is_rejected_quickly() {
        for open in ["(", "$((", "((", "$(", "${a:-", "[[ (", "{ "] {
            assert!(!is_valid(&open.repeat(20_000)), "{open}");
        }
    }
}
