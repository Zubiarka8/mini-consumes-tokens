//! Qualified-name aliases: a declaration also answers to its fully
//! qualified name (`com.acme.Order`, `inv.detail.Clock`, `billing.Invoice.total`),
//! so a qualified search finds it exactly. The qualifier is the namespaces
//! that enclose the declaration, then every enclosing type, with the
//! segments joined by `.` whatever the language writes (`::`, `.`).
//!
//! A declaration inside a function (a local, a parameter, a nested function
//! or class) has no qualified name, and neither does one with no qualifier:
//! its plain name is already indexed.

use crate::{ParsedFile, SymbolAlias, SymbolKind, SymbolRecord};

/// The separator every qualified alias uses between segments.
pub const QUALIFIED_SEPARATOR: char = '.';

/// Adds [`qualified_aliases`] to `parsed`, where a namespace is every
/// `Module` symbol but the file's own (the first one): a Java or Kotlin
/// package, a C# or C++ namespace, a Go package, a Rust inline `mod`.
pub fn add_qualified_aliases(parsed: &mut ParsedFile, root: &str) {
    let file_module = parsed
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Module)
        .map(|s| s.id);
    let aliases = qualified_aliases(&parsed.symbols, root, |s| {
        s.kind == SymbolKind::Module && Some(s.id) != file_module
    });
    parsed.symbol_aliases.extend(aliases);
}

/// One alias per declaration in `symbols` that has a qualifier: `root` (a
/// path-derived module such as Python's `shop.models`, empty when the
/// language names its namespaces in source), then the enclosing symbols
/// `is_namespace` accepts (a package, a namespace), then each enclosing
/// type, outermost first. A namespace already named after the one around
/// it (C++'s `inv::detail` inside `inv`) replaces it.
pub fn qualified_aliases(
    symbols: &[SymbolRecord],
    root: &str,
    is_namespace: impl Fn(&SymbolRecord) -> bool,
) -> Vec<SymbolAlias> {
    let containers: Vec<(&SymbolRecord, Container)> = symbols
        .iter()
        .filter_map(|s| {
            let role = if is_namespace(s) {
                Container::Namespace
            } else if is_type(s.kind) {
                Container::Type
            } else if matches!(s.kind, SymbolKind::Function | SymbolKind::Method) {
                Container::Callable
            } else {
                return None;
            };
            Some((s, role))
        })
        .collect();
    let root = canonical(root);
    let mut aliases = Vec::new();
    for symbol in symbols {
        if symbol.kind == SymbolKind::Module || !is_identifier(&symbol.name) {
            continue;
        }
        let Some((mut namespaces, mut types)) = qualifier(symbol, &containers) else {
            continue;
        };
        // A method declared outside its type's body (a Go receiver, a Rust
        // `impl`, a Swift extension, an out-of-line C++ definition) is
        // qualified through the type its parent names.
        if types.is_empty() && symbol.kind == SymbolKind::Method {
            if let Some(parent) = symbol.parent.as_deref() {
                let declared = containers
                    .iter()
                    .find(|(c, role)| *role == Container::Type && c.name == parent)
                    .and_then(|(c, _)| qualifier(c, &containers));
                if let Some((type_namespaces, type_types)) = declared {
                    (namespaces, types) = (type_namespaces, type_types);
                }
                types.push(parent.to_string());
            }
        }
        let mut segments: Vec<String> = Vec::new();
        segments.extend((!root.is_empty()).then(|| root.clone()));
        segments.extend(namespaces);
        segments.extend(types);
        if segments.is_empty() {
            continue;
        }
        segments.push(symbol.name.clone());
        aliases.push(SymbolAlias {
            symbol: symbol.id,
            name: segments.join(&QUALIFIED_SEPARATOR.to_string()),
        });
    }
    aliases
}

/// The namespaces and the types that enclose `symbol`, outermost first;
/// `None` inside a function.
fn qualifier(
    symbol: &SymbolRecord,
    containers: &[(&SymbolRecord, Container)],
) -> Option<(Vec<String>, Vec<String>)> {
    let mut enclosing: Vec<&(&SymbolRecord, Container)> = containers
        .iter()
        .filter(|(c, _)| c.id != symbol.id && contains(c, symbol))
        .collect();
    if enclosing
        .iter()
        .any(|(_, role)| *role == Container::Callable)
    {
        return None;
    }
    // Outermost first: earlier start, then the longer span.
    enclosing.sort_by_key(|(c, _)| {
        (
            c.location.line,
            c.location.column,
            std::cmp::Reverse(end_line(c)),
        )
    });
    let mut namespaces: Vec<String> = Vec::new();
    let mut types = Vec::new();
    for (c, role) in enclosing {
        match role {
            Container::Namespace => {
                let name = canonical(&c.name);
                match namespaces.last_mut() {
                    Some(outer) if name.starts_with(&format!("{outer}{QUALIFIED_SEPARATOR}")) => {
                        *outer = name;
                    }
                    _ => namespaces.push(name),
                }
            }
            Container::Type => types.push(c.name.clone()),
            Container::Callable => {}
        }
    }
    Some((namespaces, types))
}

/// The dotted module path of `relative_path`: its directories and file
/// stem, without `extension`, and without a trailing `index_stem` (Python's
/// `__init__`, Rust's `mod`/`lib`/`main`), which names its directory. With
/// `source_root` (Rust's `src`), only the part after the last such
/// directory counts.
pub fn path_module(
    relative_path: &str,
    extensions: &[&str],
    index_stems: &[&str],
    source_root: Option<&str>,
) -> String {
    let mut path = relative_path;
    for extension in extensions {
        if let Some(stripped) = path.strip_suffix(extension) {
            path = stripped;
            break;
        }
    }
    let mut segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(root) = source_root {
        if let Some(at) = segments.iter().rposition(|s| *s == root) {
            segments.drain(..=at);
        }
    }
    if segments
        .last()
        .is_some_and(|last| index_stems.contains(last))
    {
        segments.pop();
    }
    if segments.iter().all(|s| is_identifier(s)) {
        segments.join(&QUALIFIED_SEPARATOR.to_string())
    } else {
        String::new()
    }
}

/// A qualified query in the alias form: `::` and `.` separate segments, and
/// a leading `crate`, `self`, `global` or `::` (which name the root, not a
/// segment) is dropped. `None` unless it has two or more identifier segments.
pub fn canonical_qualified_query(query: &str) -> Option<String> {
    let query = query.trim();
    let query = query.strip_prefix("::").unwrap_or(query);
    let mut segments: Vec<&str> = query.split("::").flat_map(|s| s.split('.')).collect();
    if matches!(segments.first(), Some(&("crate" | "self" | "global"))) {
        segments.remove(0);
    }
    (segments.len() >= 2 && segments.iter().all(|s| is_identifier(s)))
        .then(|| segments.join(&QUALIFIED_SEPARATOR.to_string()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Container {
    Namespace,
    Type,
    Callable,
}

fn is_type(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Class
            | SymbolKind::Struct
            | SymbolKind::Interface
            | SymbolKind::Enum
            | SymbolKind::Trait
    )
}

fn end_line(s: &SymbolRecord) -> u32 {
    s.location.end_line.unwrap_or(s.location.line)
}

/// Whether `outer`'s span holds `inner`'s: it starts at or before it and
/// ends at or after it.
fn contains(outer: &SymbolRecord, inner: &SymbolRecord) -> bool {
    let (o, i) = (&outer.location, &inner.location);
    (o.line, o.column) <= (i.line, i.column) && end_line(outer) >= end_line(inner)
}

fn canonical(name: &str) -> String {
    name.replace("::", ".")
}

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::Location;

    fn symbol(id: u32, name: &str, kind: SymbolKind, lines: (u32, u32)) -> SymbolRecord {
        SymbolRecord {
            id,
            name: name.into(),
            kind,
            location: Location {
                line: lines.0,
                column: 1,
                byte_len: 1,
                end_line: Some(lines.1),
            },
            parent: None,
            level: None,
        }
    }

    fn names(aliases: &[SymbolAlias]) -> Vec<(u32, &str)> {
        aliases
            .iter()
            .map(|a| (a.symbol, a.name.as_str()))
            .collect()
    }

    #[test]
    fn a_declaration_answers_to_its_namespace_and_enclosing_types() {
        use SymbolKind::*;
        let symbols = [
            symbol(0, "Order", Module, (1, 20)),
            symbol(1, "com.acme", Module, (1, 20)),
            symbol(2, "Order", Class, (3, 19)),
            symbol(3, "LIMIT", Constant, (4, 4)),
            symbol(4, "Line", Class, (5, 9)),
            symbol(5, "total", Method, (6, 8)),
            symbol(6, "sum", Variable, (7, 7)),
        ];
        let aliases = qualified_aliases(&symbols, "", |s| s.id == 1);
        assert_eq!(
            names(&aliases),
            [
                (2, "com.acme.Order"),
                (3, "com.acme.Order.LIMIT"),
                (4, "com.acme.Order.Line"),
                (5, "com.acme.Order.Line.total"),
            ]
        );
    }

    #[test]
    fn the_innermost_namespace_is_already_qualified() {
        use SymbolKind::*;
        let symbols = [
            symbol(0, "inv", Module, (1, 10)),
            symbol(1, "inv::detail", Module, (2, 9)),
            symbol(2, "Clock", TypeAlias, (3, 3)),
            symbol(3, "top", Function, (12, 12)),
        ];
        let aliases = qualified_aliases(&symbols, "", |s| s.kind == Module);
        assert_eq!(names(&aliases), [(2, "inv.detail.Clock")]);
    }

    #[test]
    fn a_method_outside_its_type_is_qualified_through_its_parent() {
        use SymbolKind::*;
        let mut total = symbol(3, "total", Method, (8, 8));
        total.parent = Some("Invoice".into());
        let mut other = symbol(4, "close", Method, (9, 9));
        other.parent = Some("Elsewhere".into());
        let symbols = [
            symbol(0, "invoice", Module, (1, 10)),
            symbol(1, "billing", Module, (1, 10)),
            symbol(2, "Invoice", Struct, (3, 5)),
            total,
            other,
        ];
        let aliases = qualified_aliases(&symbols, "", |s| s.id == 1);
        assert_eq!(
            names(&aliases),
            [
                (2, "billing.Invoice"),
                (3, "billing.Invoice.total"),
                (4, "billing.Elsewhere.close"),
            ]
        );
    }

    #[test]
    fn nested_namespaces_named_alone_are_joined() {
        use SymbolKind::*;
        let symbols = [
            symbol(0, "a", Module, (1, 10)),
            symbol(1, "b", Module, (2, 9)),
            symbol(2, "f", Function, (3, 3)),
        ];
        let aliases = qualified_aliases(&symbols, "lib", |s| s.kind == Module);
        assert_eq!(names(&aliases), [(2, "lib.a.b.f")]);
    }

    #[test]
    fn a_path_root_qualifies_every_top_level_declaration() {
        use SymbolKind::*;
        let symbols = [
            symbol(0, "models", Module, (1, 10)),
            symbol(1, "load", Function, (1, 3)),
            symbol(2, "inner", Function, (2, 2)),
        ];
        let aliases = qualified_aliases(&symbols, "shop.models", |_| false);
        assert_eq!(names(&aliases), [(1, "shop.models.load")]);
    }

    #[test]
    fn a_path_module_drops_the_extension_index_stem_and_source_root() {
        let py = |p| path_module(p, &[".pyi", ".py"], &["__init__"], None);
        assert_eq!(py("shop/models.py"), "shop.models");
        assert_eq!(py("shop/__init__.py"), "shop");
        assert_eq!(py("my-app/models.py"), "");
        let rs = |p| path_module(p, &[".rs"], &["mod", "lib", "main"], Some("src"));
        assert_eq!(rs("crates/billing/src/invoice/mod.rs"), "invoice");
        assert_eq!(rs("src/lib.rs"), "");
        assert_eq!(rs("src/a/b.rs"), "a.b");
    }

    #[test]
    fn a_qualified_query_takes_the_alias_form() {
        assert_eq!(
            canonical_qualified_query("crate::billing::Invoice").as_deref(),
            Some("billing.Invoice")
        );
        assert_eq!(
            canonical_qualified_query("com.acme.Order").as_deref(),
            Some("com.acme.Order")
        );
        assert_eq!(
            canonical_qualified_query("::ns::f").as_deref(),
            Some("ns.f")
        );
        assert_eq!(canonical_qualified_query("Order"), None);
        assert_eq!(canonical_qualified_query("a b.c"), None);
    }
}
