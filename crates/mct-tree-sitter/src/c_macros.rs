//! Retries a failed C/C++ parse with the macro idioms the grammars cannot
//! read without a preprocessor. Every edit keeps byte offsets and lines.

use std::ops::Range;

use tree_sitter::{Node, Parser, Tree};

/// Returns a clean tree for `source` with its annotation, loop and type-argument macros
/// masked, or `tree` unchanged when that still does not parse. Callers keep
/// reading names and text from the original `source`.
pub fn recover_c_macros(parser: &mut Parser, source: &str, tree: Tree) -> Tree {
    if is_read_right(source, &tree) {
        return tree;
    }
    // Only the C++ grammar has raw strings; in C, `R"("` is a macro and a string.
    let cpp = parser
        .language()
        .is_some_and(|language| language.id_for_node_kind("raw_string_literal", true) != 0);
    let mut tree = tree;
    if tree.root_node().has_error() {
        let masked = mask(source, false, cpp).out;
        if let Some(clean) = parse_clean(parser, &masked) {
            if is_read_right(source, &clean) {
                return clean;
            }
            tree = clean;
        }
    }
    // The declaration macros are masked only when the file needs it: a name
    // that needs no masking to parse is never at risk.
    recover_declarations(parser, source, cpp).unwrap_or(tree)
}

fn parse_clean(parser: &mut Parser, source: &[u8]) -> Option<Tree> {
    let tree = parser.parse(source, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

/// Whether `tree` has no error and no exported class read as a function.
fn is_read_right(source: &str, tree: &Tree) -> bool {
    !tree.root_node().has_error()
        && (!["_API", "_EXPORT", "LOCKABLE"]
            .iter()
            .any(|name| source.contains(name))
            || misread_classes(tree).is_empty())
}

/// A clean tree with the declaration macros masked too, or `None` when the
/// file does not tell whether one of them is a macro or a type.
fn recover_declarations(parser: &mut Parser, source: &str, cpp: bool) -> Option<Tree> {
    let Masked { mut out, unsure } = mask(source, true, cpp);
    let tree = parse_clean(parser, &out)?;
    let misread = misread_classes(&tree);
    if misread.is_empty() {
        return unsure.is_empty().then_some(tree);
    }
    // The grammar took a body for statements, which no initializer of a
    // variable is: the name in front of the class's own is a macro.
    let macros: Vec<_> = misread.iter().map(|name| &source[name.clone()]).collect();
    for name in unsure {
        if !macros.contains(&&source[name.clone()]) {
            return None;
        }
        blank(&mut out[name]);
    }
    parse_clean(parser, &out).filter(|tree| misread_classes(tree).is_empty())
}

/// Where a `class MACRO Name { ... }` was read as a function `Name` returning
/// a `class MACRO`: the places of `MACRO`. A function has parameters.
fn misread_classes(tree: &Tree) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        if node.kind() == "function_definition" {
            found.extend(misread_class(node));
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return found;
            }
        }
    }
}

fn misread_class(function: Node) -> Option<Range<usize>> {
    let ty = function.child_by_field_name("type")?;
    let name = function.child_by_field_name("declarator")?;
    (matches!(
        ty.kind(),
        "class_specifier" | "struct_specifier" | "union_specifier"
    ) && ty.child_by_field_name("body").is_none()
        && matches!(
            name.kind(),
            "identifier" | "field_identifier" | "qualified_identifier" | "template_function"
        ))
    .then(|| ty.child_by_field_name("name"))?
    .map(|name| name.byte_range())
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

/// Clang thread-safety annotations on a variable. All take arguments.
const VARIABLE_ANNOTATIONS: &[&str] = &[
    "GUARDED_BY",
    "PT_GUARDED_BY",
    "ACQUIRED_BEFORE",
    "ACQUIRED_AFTER",
];

/// Clang thread-safety annotations on a function. All take arguments.
const FUNCTION_ANNOTATIONS: &[&str] = &[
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

struct Masked {
    out: Vec<u8>,
    /// Names left in place that may be a macro or a type.
    unsure: Vec<Range<usize>>,
}

/// `source` with its macros blanked; those of [`declaration_macro`] only when
/// `declarations` is set.
fn mask(source: &str, declarations: bool, cpp: bool) -> Masked {
    let mut out = source.as_bytes().to_vec();
    let code = code_only(source, cpp);
    let pairs = bracket_pairs(&code);
    let tags = if declarations {
        declared_tags(&code)
    } else {
        Vec::new()
    };
    // Names used as a macro beyond doubt, and class heads that need such proof.
    let mut macros = Vec::new();
    let mut unsure = Vec::new();
    // The brackets around `start`, innermost last.
    let mut open = Vec::new();
    let mut start = 0;
    while start < code.len() {
        let end = start + leading_word(&code[start..]).len();
        if end == start {
            match code.as_bytes()[start] {
                b'(' | b'{' => open.push(start),
                b')' | b'}' if pairs[start] < start => {
                    open.pop();
                }
                _ => {}
            }
            start += 1;
            continue;
        }
        let word = &code[start..end];
        if is_declaration_macro(word) {
            let place = Place {
                code: &code,
                pairs: &pairs,
                open: open.last().copied(),
                start,
                end,
            };
            if declarations && !tags.contains(&word) {
                if let Some(span) = place.declaration_macro(word) {
                    blank(&mut out[span]);
                    if !macros.contains(&word) {
                        macros.push(word);
                    }
                } else if place.class_head() == Some(ClassHead::OrVariable) {
                    unsure.push(start..end);
                }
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
    unsure.retain(|name: &Range<usize>| {
        let is_macro = macros.contains(&&code[name.clone()]);
        if is_macro {
            blank(&mut out[name.clone()]);
        }
        !is_macro
    });
    Masked { out, unsure }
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

fn is_function_annotation(word: &str) -> bool {
    FUNCTION_ANNOTATIONS.contains(&word)
}

/// `LEVELDB_EXPORT`, `SECP256K1_API`, `SECP256K1_WARN_UNUSED_RESULT`: a
/// linkage or result macro in front of a declaration, or a type of that name.
fn is_export_name(word: &str) -> bool {
    is_upper(word)
        && (word.ends_with("_API")
            || word.ends_with("_EXPORT")
            || word.ends_with("_WARN_UNUSED_RESULT"))
}

/// A name [`Place::declaration_macro`] decides on.
fn is_declaration_macro(word: &str) -> bool {
    VARIABLE_ANNOTATIONS.contains(&word)
        || is_function_annotation(word)
        || BARE_ANNOTATIONS.contains(&word)
        || SUITE_MARKERS.contains(&word)
        || word == "WITH_LOCK"
        || is_export_name(word)
}

/// Names shaped like a macro that this file uses as a class, struct, union or
/// enum tag (`struct LOCKABLE {`), so none of their uses is an annotation.
fn declared_tags(code: &str) -> Vec<&str> {
    let mut tags = Vec::new();
    let mut previous = "";
    let mut start = 0;
    while start < code.len() {
        let word = leading_word(&code[start..]);
        if word.is_empty() {
            // Only blanks may stand between the keyword and the name.
            if !code.as_bytes()[start].is_ascii_whitespace() {
                previous = "";
            }
            start += 1;
            continue;
        }
        start += word.len();
        if matches!(previous, "class" | "struct" | "union" | "enum")
            && is_declaration_macro(word)
            && !code[start..].trim_start().starts_with(is_word)
            && !tags.contains(&word)
        {
            tags.push(word);
        }
        previous = word;
    }
    tags
}

/// What `class X_API name` followed by a body or `;` declares.
#[derive(PartialEq)]
enum ClassHead {
    /// The class `name`: `X_API` is a macro.
    Certain,
    /// That, or a variable `name` of type `X_API`, as in `struct X_API v{};`.
    OrVariable,
}

/// A macro-like name at `start..end` and what surrounds it.
///
/// Every rule here asks for the context only an annotation can have, not for
/// the absence of others: a masked variable, type or call would vanish from
/// the index silently, while a file left unparsed is reported.
struct Place<'a> {
    code: &'a str,
    pairs: &'a [usize],
    /// The innermost bracket around the name.
    open: Option<usize>,
    start: usize,
    end: usize,
}

impl<'a> Place<'a> {
    /// What to blank for the macro `word` to disappear from its declaration.
    fn declaration_macro(&self, word: &str) -> Option<Range<usize>> {
        let (code, start, end) = (self.code, self.start, self.end);
        let before = code[..start].trim_end();
        let after = code[end..].trim_start();
        let call = || {
            let close = call_end(code, self.pairs, end)?;
            (close - end <= SCAN_LIMIT).then_some(start..close)
        };
        if VARIABLE_ANNOTATIONS.contains(&word) {
            let call = call()?;
            let empty = code[end..call.end - 1].trim() == "(";
            return (!empty
                && !self.has_parameters(call.end)
                && (self.follows_variable(before) || self.splits_variable(before, call.end)))
            .then_some(call);
        }
        if is_function_annotation(word) {
            let call = call()?;
            return (!self.has_parameters(call.end) && self.follows_function(before))
                .then_some(call);
        }
        if SUITE_MARKERS.contains(&word) {
            let call = call()?;
            let next = code[call.end..].trim_start();
            return (starts_line(code, start)
                && self.scope().is_some()
                && !next.starts_with([';', '{'])
                && !self.has_parameters(call.end))
            .then_some(call);
        }
        if word == "WITH_LOCK" {
            let at = locked_return(code, self.pairs, end)?;
            return Some(at..at + "return".len());
        }
        let annotates = match word {
            "NO_THREAD_SAFETY_ANALYSIS" => self.follows_function(before),
            "LIFETIMEBOUND" => {
                self.follows_function(before)
                    || self.in_parentheses()
                        && (before.ends_with(['(', ',']) && self.precedes_declaration(after)
                            || after.starts_with([',', ')', '='])
                                && ends_with_declarator(before, ')'))
            }
            "LOCKABLE" | "SCOPED_LOCKABLE" => self.class_head() == Some(ClassHead::Certain),
            _ => self.class_head() == Some(ClassHead::Certain) || self.exports(before, after),
        };
        annotates.then_some(start..end)
    }

    fn in_parentheses(&self) -> bool {
        self.open.is_some_and(|at| self.code[at..].starts_with('('))
    }

    /// What introduces the enclosing class, namespace or linkage block, empty
    /// at the top of the file; `None` inside a function body or parentheses.
    fn scope(&self) -> Option<&'a str> {
        let Some(open) = self.open else {
            return Some("");
        };
        if self.in_parentheses() {
            return None;
        }
        let head = &self.code[open.saturating_sub(SCAN_LIMIT)..open];
        let head = &head[head.rfind([';', '{', '}']).map_or(0, |at| at + 1)..];
        // From the keyword on: template parameters in front do not count.
        let keyword = words(head)
            .filter(|w| matches!(*w, "class" | "struct" | "union" | "namespace" | "extern"))
            .last()?;
        let named = &head[head.rfind(keyword)?..];
        (!named.contains(['(', '='])).then_some(named)
    }

    /// Whether the call that ends at `close` lists parameters (`(int a)`), so
    /// it declares a function instead of annotating one.
    fn has_parameters(&self, close: usize) -> bool {
        let arguments = &self.code[self.end..close];
        let mut previous = false;
        for part in arguments.split_inclusive(|c| !is_word(c)) {
            let word = leading_word(part);
            if is_builtin_type(word) || matches!(word, "const" | "struct") {
                return true;
            }
            // `Foo m`, `Foo *m`, `Foo<T> m`: two names side by side.
            if !word.is_empty() {
                if previous {
                    return true;
                }
                previous = true;
            }
            previous &= part.ends_with([' ', '\t', '\n', '\r', '*', '&', '>']);
        }
        false
    }

    /// `int n GUARDED_BY(m)`, `int a[2] GUARDED_BY(m)`, `void (*f)(int) GUARDED_BY(m)`.
    fn follows_variable(&self, before: &str) -> bool {
        let mut before = before;
        for _ in 0..16 {
            if before.ends_with(']') {
                let from = before.len().saturating_sub(SCAN_LIMIT);
                let Some(at) = before[from..].rfind('[') else {
                    return false;
                };
                before = before[..from + at].trim_end();
            } else if before.ends_with(')') {
                let head = before[..self.pairs[before.len() - 1]].trim_end();
                if !VARIABLE_ANNOTATIONS.contains(&trailing_word(head)) {
                    return after_function_pointer(before, self.pairs);
                }
                before = head[..head.len() - trailing_word(head).len()].trim_end();
            } else {
                break;
            }
        }
        !NAME_FOLLOWS.contains(&trailing_word(before)) && ends_with_declarator(before, ';')
    }

    /// `Clock::duration GUARDED_BY(m) time{};`: between the type and the name.
    fn splits_variable(&self, before: &str, close: usize) -> bool {
        let after = self.code[close..].trim_start();
        let name = leading_word(after);
        before.ends_with(|c| is_word(c) || matches!(c, '>' | '*' | '&'))
            && !NAME_FOLLOWS.contains(&trailing_word(before))
            && !STORAGE.contains(&trailing_word(before))
            && !name.is_empty()
            && !NAME_FOLLOWS.contains(&name)
            && !matches!(name, "override" | "final" | "noexcept")
            && after[name.len()..]
                .trim_start()
                .starts_with([';', '=', '{', '[', ','])
    }

    /// Whether `before` ends a function's or lambda's parameter list and
    /// qualifiers. `if (x)` and `MACRO(x)` end in `)` too.
    fn follows_function(&self, before: &str) -> bool {
        let mut before = before;
        for _ in 0..16 {
            before = before.trim_end_matches('&').trim_end();
            let word = trailing_word(before);
            if matches!(
                word,
                "const" | "volatile" | "noexcept" | "override" | "final" | "mutable"
            ) || BARE_ANNOTATIONS.contains(&word)
            {
                before = before[..before.len() - word.len()].trim_end();
                continue;
            }
            if !before.ends_with(')') {
                return false;
            }
            let head = before[..self.pairs[before.len() - 1]].trim_end();
            let name = trailing_word(head);
            if is_function_annotation(name) || name == "noexcept" {
                before = head[..head.len() - name.len()].trim_end();
                continue;
            }
            return head.ends_with(']') || self.names_function(head, name);
        }
        false
    }

    /// Whether `head`, in front of a `(`, ends with the `name` of a function
    /// being declared.
    fn names_function(&self, head: &str, name: &str) -> bool {
        let Some(scope) = self.scope() else {
            return false;
        };
        let symbol = head.trim_end_matches(|c: char| !is_word(c) && !c.is_ascii_whitespace());
        if trailing_word(symbol) == "operator" {
            return true;
        }
        if name.is_empty()
            || NAME_FOLLOWS.contains(&name)
            || matches!(
                name,
                "if" | "for" | "while" | "switch" | "catch" | "constexpr" | "decltype" | "alignas"
            )
        {
            return false;
        }
        let ty = head[..head.len() - name.len()].trim_end();
        let word = trailing_word(ty);
        // A constructor has no type: its class or a qualifier tells it apart.
        ty.ends_with(['*', '&', '~'])
            || ty.ends_with("::")
            || words(scope).any(|w| w == name)
            || ty.ends_with('>') && !is_upper(name)
            || word == "operator"
            || !word.is_empty() && !STORAGE.contains(&word) && !NAME_FOLLOWS.contains(&word)
    }

    /// How the name reads when it stands between `class` and another name.
    fn class_head(&self) -> Option<ClassHead> {
        let is_macro =
            |word: &str| matches!(word, "LOCKABLE" | "SCOPED_LOCKABLE") || is_export_name(word);
        if self.in_parentheses() || !is_macro(&self.code[self.start..self.end]) {
            return None;
        }
        // More than one name in front of the class's own: they are macros.
        let mut several = false;
        let mut before = self.code[..self.start].trim_end();
        let mut word = trailing_word(before);
        for _ in 0..16 {
            if !is_macro(word) {
                break;
            }
            several = true;
            before = before[..before.len() - word.len()].trim_end();
            word = trailing_word(before);
        }
        if !matches!(word, "class" | "struct") {
            return None;
        }
        let introducer = trailing_word(before[..before.len() - word.len()].trim_end());
        let mut rest = self.code[self.end..].trim_start();
        for _ in 0..16 {
            let word = leading_word(rest);
            let next = rest[word.len()..].trim_start();
            if !is_macro(word) || !next.starts_with(is_word) {
                break;
            }
            several = true;
            rest = next;
        }
        let (_, mut rest) = qualified_name(rest)?;
        let is_final = leading_word(rest) == "final";
        if is_final {
            rest = rest["final".len()..].trim_start();
        }
        let certain = match rest.chars().next()? {
            // A base, not a bit-field's width.
            ':' => rest[..rest.len().min(SCAN_LIMIT)]
                .find(['{', ';'])
                .is_some_and(|at| rest[at..].starts_with('{'))
                .then_some(true)?,
            '{' if several
                || is_final
                || introducer == "enum"
                || self.has_members(self.code.len() - rest.len()) =>
            {
                true
            }
            // A class local to a function is not exported.
            '{' | ';' if !several && self.in_function() => return None,
            '{' => false,
            ';' => several || introducer == "template",
            _ => return None,
        };
        Some(if certain {
            ClassHead::Certain
        } else {
            ClassHead::OrVariable
        })
    }

    /// Whether the innermost brace opens a function's body or a statement.
    fn in_function(&self) -> bool {
        self.open.is_some_and(|open| {
            let before = self.code[..open].trim_end();
            before.ends_with(')')
                || matches!(
                    trailing_word(before),
                    "const" | "noexcept" | "override" | "else" | "do" | "try"
                )
        })
    }

    /// Whether the `{` at `open` starts a class body: an initializer has no
    /// access specifier, nor a `;` outside its own nested brackets.
    fn has_members(&self, open: usize) -> bool {
        let body = self.code[open + 1..].trim_start();
        let word = leading_word(body);
        if matches!(word, "public" | "protected" | "private")
            && body[word.len()..].trim_start().starts_with(':')
        {
            return true;
        }
        let mut i = open + 1;
        for _ in 0..SCAN_LIMIT {
            match self.code.as_bytes().get(i) {
                Some(b';') => return true,
                Some(b'(' | b'{') => i = self.pairs[i],
                Some(b'}') | None => return false,
                _ => {}
            }
            i += 1;
        }
        false
    }

    /// `X_API int f(`, `X_API Foo *f(`: a whole declaration follows. In
    /// `X_API f(` and `X_API f = 1` the name is the type.
    fn exports(&self, before: &str, after: &str) -> bool {
        if self.in_parentheses() || !after.starts_with(is_word) {
            return false;
        }
        let word = trailing_word(before);
        if word.is_empty() {
            let starts = before.is_empty() || before.ends_with([';', '{', '}', ':', '>', ')', ']']);
            return starts && self.precedes_declaration(after)
                || before.ends_with(['*', '&']) && follows_return_type(before, after);
        }
        !NAME_FOLLOWS.contains(&word) && self.precedes_declaration(after)
            || (is_builtin_type(word) || word.ends_with("_t")) && follows_return_type(before, after)
    }

    /// Whether `after` starts with a type and the start of a declarator, so a
    /// name in front of it cannot be the type.
    fn precedes_declaration(&self, after: &str) -> bool {
        let mut after = after;
        for _ in 0..16 {
            let word = leading_word(after);
            let rest = after[word.len()..].trim_start();
            if word == "__attribute__" && rest.starts_with('(') {
                let close = self.pairs[self.code.len() - rest.len()];
                after = self.code[close + 1..].trim_start();
                continue;
            }
            if STORAGE.contains(&word)
                || matches!(word, "const" | "volatile")
                || is_annotation_name(word)
                || BARE_ANNOTATIONS.contains(&word)
                || is_export_name(word)
            {
                after = rest;
                continue;
            }
            if is_builtin_type(word)
                || matches!(word, "struct" | "union" | "enum" | "class" | "typename")
            {
                return true;
            }
            if word.is_empty()
                || is_upper(word)
                || NAME_FOLLOWS.contains(&word)
                || matches!(word, "xor" | "bitand" | "bitor" | "not_eq")
            {
                return false;
            }
            let Some((last, rest)) = qualified_name(after) else {
                return false;
            };
            // An upper-case word may be one more macro behind the variable.
            let next = leading_word(rest);
            return last != "operator"
                && if next.is_empty() {
                    rest.starts_with(['*', '&'])
                } else {
                    !is_upper(next) && !next.starts_with("__") && next != "asm"
                };
        }
        false
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c| !is_word(c)).filter(|w| !w.is_empty())
}

/// The last word of the `a::b<c>::d` that opens `text`, and what follows it.
fn qualified_name(text: &str) -> Option<(&str, &str)> {
    let mut rest = text;
    for _ in 0..16 {
        let word = leading_word(rest);
        if word.is_empty() {
            return None;
        }
        rest = rest[word.len()..].trim_start();
        if rest.starts_with('<') {
            let mut depth = 0usize;
            let close = rest.bytes().take(SCAN_LIMIT).position(|b| {
                match b {
                    b'<' => depth += 1,
                    b'>' => depth -= 1,
                    _ => {}
                }
                depth == 0
            })?;
            rest = rest[close + 1..].trim_start();
        }
        match rest.strip_prefix("::") {
            Some(next) => rest = next.trim_start(),
            None => return Some((word, rest)),
        }
    }
    None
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
                // `WITH_LOCK(m, return)` has no value to leave as the argument.
                let value = rest.strip_prefix("return")?.trim_start();
                return (leading_word(rest) == "return" && !value.starts_with([')', ';']))
                    .then(|| code.len() - rest.len());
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
fn code_only(source: &str, cpp: bool) -> String {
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
            b'"' if cpp && opens_raw_string(&bytes[..i]) => {
                raw_string_len(rest).unwrap_or_else(|| literal_len(rest, 1, b'"'))
            }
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

/// Whether the word that ends `before` makes the `"` behind it open a raw
/// string. In `STR"("` a macro stands next to an ordinary one.
fn opens_raw_string(before: &[u8]) -> bool {
    [&b"R"[..], b"u8R", b"uR", b"UR", b"LR"]
        .iter()
        .any(|prefix| {
            before.strip_suffix(*prefix).is_some_and(|rest| {
                !rest
                    .last()
                    .is_some_and(|b| is_word(char::from(*b)) || !b.is_ascii())
            })
        })
}

/// Length of the `"tag(...)tag"` that opens `bytes` behind an `R`: all of
/// them when it is never closed. `None` when it is an ordinary literal.
fn raw_string_len(bytes: &[u8]) -> Option<usize> {
    // The standard limits a tag to 16 characters.
    let open = bytes.iter().take(18).position(|b| *b == b'(')?;
    let tag = &bytes[1..open];
    if tag
        .iter()
        .any(|b| b.is_ascii_whitespace() || b"\\)\"".contains(b))
    {
        return None;
    }
    let close = [b")", tag, b"\""].concat();
    let at = bytes[open..].windows(close.len()).position(|w| w == close);
    Some(at.map_or(bytes.len(), |at| open + at + close.len()))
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
