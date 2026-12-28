//! What tells two overloads apart. Two headers of one method in the branches
//! of an `#if` may spell the same types in other words.

use mct_core::{ParsedFile, SymbolDetail, SymbolId, SymbolKind, SymbolRecord};
use std::collections::{HashMap, HashSet};

/// What a second header of the same declaration repeats.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Header {
    pub(crate) kind: SymbolKind,
    pub(crate) name: String,
    /// The type or member it is in. Not a namespace: a type under several
    /// conditional `namespace X;` is one type.
    parent: Option<String>,
    parameters: Vec<Option<String>>,
    /// Which parameters are `ref`, `out` or `in`: no two overloads differ in
    /// which of the three it is.
    by_reference: Vec<usize>,
    generics: usize,
}

/// The header of each symbol. `by_reference` has the parameters passed by
/// reference of the declarations that have any.
pub(crate) fn headers(
    parsed: &ParsedFile,
    by_reference: &HashMap<SymbolId, Vec<usize>>,
) -> Vec<Header> {
    let details = parsed.symbol_details.iter();
    let details: HashMap<_, _> = details.map(|d| (d.symbol, d)).collect();
    let named = |kinds: &[SymbolKind]| -> HashSet<&str> {
        let symbols = parsed.symbols.iter().filter(|s| kinds.contains(&s.kind));
        symbols.map(|s| s.name.as_str()).collect()
    };
    let modules = named(&[SymbolKind::Module]);
    let values = named(&[SymbolKind::Struct, SymbolKind::Enum]);
    let mut references = named(&[
        SymbolKind::Class,
        SymbolKind::Interface,
        SymbolKind::TypeAlias,
    ]);
    references.retain(|name| !values.contains(name));
    let header = |symbol: &SymbolRecord| {
        // A type has one declaration, whatever its primary constructor takes.
        let overloads = matches!(
            symbol.kind,
            SymbolKind::Method | SymbolKind::Function | SymbolKind::Field
        );
        let detail: Option<&SymbolDetail> = details.get(&symbol.id).copied();
        let generics = detail.and_then(|d| d.generics.as_deref());
        let generics = generics.map_or_else(Vec::new, type_parameters);
        let spelling = Spelling {
            references: &references,
            values: &values,
            generics: &generics,
        };
        let own = detail.filter(|_| overloads);
        let types = own.map_or(&[][..], |d| &d.parameters).iter();
        let types = types.map(|p| p.type_text.as_ref().map(|t| spelling.of(&t.text)));
        Header {
            kind: symbol.kind,
            name: symbol.name.clone(),
            parent: (symbol.parent.clone()).filter(|p| !modules.contains(p.as_str())),
            parameters: types.collect(),
            by_reference: own
                .and_then(|d| by_reference.get(&d.symbol).cloned())
                .unwrap_or_default(),
            generics: generics.len(),
        }
    };
    parsed.symbols.iter().map(header).collect()
}

/// `T` and `U` of `<[A] in T, U>`.
fn type_parameters(list: &str) -> Vec<String> {
    let tokens = tokens(list);
    let ends = |next: Option<&&str>| matches!(next, Some(&"," | &">"));
    let mut names = Vec::new();
    let mut attribute = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match *token {
            "[" | "(" => attribute += 1,
            "]" | ")" => attribute = attribute.saturating_sub(1),
            word if attribute == 0 && is_word(word) && ends(tokens.get(index + 1)) => {
                names.push(word.to_string());
            }
            _ => {}
        }
    }
    names
}

/// Types of the class library that are classes: `List<int>?` is `List<int>`.
const CLASSES: &[&str] = &[
    "Action",
    "Array",
    "Delegate",
    "Dictionary",
    "Exception",
    "Func",
    "HashSet",
    "ICollection",
    "IDictionary",
    "IDisposable",
    "IEnumerable",
    "IEnumerator",
    "IList",
    "IReadOnlyCollection",
    "IReadOnlyDictionary",
    "IReadOnlyList",
    "ISet",
    "Lazy",
    "List",
    "Predicate",
    "Queue",
    "Stack",
    "Stream",
    "StringBuilder",
    "Task",
    "Type",
    "Uri",
];

/// The keyword of a type of `System`.
fn keyword(name: &str) -> Option<&'static str> {
    Some(match name {
        "Boolean" => "bool",
        "Byte" => "byte",
        "Char" => "char",
        "Decimal" => "decimal",
        "Double" => "double",
        "Int16" => "short",
        "Int32" => "int",
        "Int64" => "long",
        "IntPtr" => "nint",
        "Object" => "object",
        "SByte" => "sbyte",
        "Single" => "float",
        "String" => "string",
        "UInt16" => "ushort",
        "UInt32" => "uint",
        "UInt64" => "ulong",
        "UIntPtr" => "nuint",
        _ => return None,
    })
}

fn is_word(token: &str) -> bool {
    token.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '@'))
}

fn tokens(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let length = if is_word(rest) {
            let part = |c: char| c.is_alphanumeric() || c == '_';
            let after = rest.get(first.len_utf8()..).unwrap_or_default();
            first.len_utf8() + after.find(|c| !part(c)).unwrap_or(after.len())
        } else if rest.starts_with("::") {
            2
        } else {
            first.len_utf8()
        };
        let (token, after) = rest.split_at(length);
        tokens.push(token);
        rest = after.trim_start();
    }
    tokens
}

/// One spelling for each type, as far as the file tells.
struct Spelling<'a> {
    /// Classes, interfaces and delegates of the file, and its other types.
    references: &'a HashSet<&'a str>,
    values: &'a HashSet<&'a str>,
    /// The type parameters of the method: their names are its own business.
    generics: &'a [String],
}

impl Spelling<'_> {
    fn of(&self, text: &str) -> String {
        let tokens = tokens(text);
        let mut out: Vec<String> = Vec::new();
        // For each open bracket, whether it is a tuple's.
        let mut open: Vec<bool> = Vec::new();
        // Whether what is before is known to be a reference type.
        let mut reference = false;
        // The same for what is before each open bracket.
        let mut kinds: Vec<bool> = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            let previous = index.checked_sub(1).and_then(|i| tokens.get(i)).copied();
            let next = tokens.get(index + 1).copied();
            match *token {
                "(" | "<" | "[" => {
                    open.push(*token == "(");
                    kinds.push(reference);
                    out.push((*token).to_string());
                }
                ")" | ">" | "]" => {
                    open.pop();
                    let before = kinds.pop().unwrap_or(false);
                    // An array is a class, a tuple is not.
                    reference = *token == "]" || (*token == ">" && before);
                    out.push((*token).to_string());
                }
                // `string?` is `string`, though `int?` is not `int`.
                "?" if reference => {}
                "::" if previous == Some("global") => {}
                "." | "::" => out.push(".".to_string()),
                word if is_word(word) => {
                    let after_type = matches!(previous, Some(">" | "]" | ")" | "?" | "*"))
                        || previous.is_some_and(is_word);
                    // The name of a tuple's element.
                    if after_type && open.last() == Some(&true) {
                        continue;
                    }
                    let qualified = matches!(previous, Some("." | "::"));
                    let name = word.trim_start_matches('@');
                    if !qualified {
                        if let Some(at) = self.generics.iter().position(|g| g == name) {
                            reference = false;
                            out.push(format!("#{at}"));
                            continue;
                        }
                    }
                    let system = matches!(out.as_slice(), [.., s, dot] if s == "System" && dot == ".")
                        && !matches!(out.as_slice(), [.., dot, _, _] if dot == ".");
                    let ours = self.references.contains(name) || self.values.contains(name);
                    let keyword = keyword(name).filter(|_| system || (!qualified && !ours));
                    if let Some(keyword) = keyword {
                        if system {
                            out.truncate(out.len().saturating_sub(2));
                        }
                        reference = matches!(keyword, "string" | "object");
                        out.push(keyword.to_string());
                        continue;
                    }
                    // `dynamic` is `object` to an overload.
                    let name = if name == "dynamic" { "object" } else { name };
                    reference = matches!(name, "string" | "object")
                        || self.references.contains(name)
                        || (CLASSES.contains(&name) && !self.values.contains(name));
                    // `global::A.B` is `A.B`.
                    if name != "global" || next != Some("::") {
                        out.push(name.to_string());
                    }
                }
                other => {
                    reference = false;
                    out.push(other.to_string());
                }
            }
        }
        out.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(first: &str, second: &str) -> bool {
        let references = HashSet::from(["Row", "IRow"]);
        let values = HashSet::from(["Money"]);
        let spelled = |text: &str, generic: &str| {
            let generics = [generic.to_string()];
            let spelling = Spelling {
                references: &references,
                values: &values,
                generics: &generics,
            };
            spelling.of(text)
        };
        spelled(first, "T") == spelled(second, "U")
    }

    #[test]
    fn one_type_in_other_words_is_one_type() {
        for (first, second) in [
            ("System.String", "string"),
            ("global::System.Int32", "int"),
            ("Int32?", "int?"),
            ("List<System.Int64>?", "List< long >"),
            (
                "Dictionary<string, List<object?>?>",
                "Dictionary<string,List<object>>",
            ),
            ("(int a, string? b)", "(int, string)"),
            ("(int a, (Row? b, int[] c) d)[]", "(int, (Row, int[]))[]"),
            ("Row?", "Row"),
            ("int[]?", "int[]"),
            ("Money?[]?", "Money?[]"),
            ("dynamic", "object"),
            ("T", "U"),
            ("List<T>", "List<U>"),
            ("@Row", "Row"),
            ("global::A.B", "A.B"),
        ] {
            assert!(same(first, second), "{first} and {second}");
        }
    }

    #[test]
    fn other_types_stay_apart() {
        for (first, second) in [
            ("int?", "int"),
            ("Money?", "Money"),
            ("Unknown?", "Unknown"),
            ("(int a, int b)?", "(int, int)"),
            ("List<int?>", "List<int>"),
            ("int[]", "int[,]"),
            ("int[]", "int[][]"),
            ("My.String", "string"),
            ("My.System.String", "string"),
            ("List<int>", "List<long>"),
            ("(int, long)", "(int, int)"),
            ("T", "T"),
            ("int*", "int"),
        ] {
            assert!(!same(first, second), "{first} and {second}");
        }
    }

    #[test]
    fn type_parameters_are_the_names_of_the_list() {
        assert_eq!(type_parameters("<[A(1, B)] in T, U>"), ["T", "U"]);
    }
}
