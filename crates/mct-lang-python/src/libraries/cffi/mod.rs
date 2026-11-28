//! cffi (C Foreign Function Interface for Python).
//!
//! A function decorated with `@ffi.def_extern()` is the Python side of an
//! `extern "Python"` declaration in the `cdef()` string: C code calls it,
//! Python code usually never names it, so `find_dead_code` would report it
//! as unreferenced. The decorator is the whole evidence, so the function
//! gets a possible entry point note (ADR-027, rule `def-extern-callback`)
//! with no manifest requirement: `def_extern` is cffi's own name, and the
//! `ffi` object is often imported from a generated extension module
//! (`from _app_cffi import ffi`) that no manifest lists.
//!
//! What this records is a possibility: the C side may never call the
//! callback, and `name=` can bind it to another C name. Not marked:
//! `@ffi.callback(…)`, which wraps the function in a value the program
//! passes on itself, and a decorator reached through a call result
//! (`@get_ffi().def_extern()`).

use mct_core::{EntryPointHint, SymbolId};
use tree_sitter::Node;

use crate::text;

const FRAMEWORK: &str = "cffi";
const RULE: &str = "def-extern-callback";
const DECORATOR: &str = "def_extern";

/// The hint for `definition`, the function a `decorated_definition` wraps,
/// when one of its decorators is `@<name>.def_extern(…)`.
pub(crate) fn def_extern_hint(
    decorated: Node,
    definition: Node,
    source: &str,
    symbol: SymbolId,
) -> Option<EntryPointHint> {
    if definition.kind() != "function_definition" {
        return None;
    }
    let mut cursor = decorated.walk();
    let ffi = decorated
        .children(&mut cursor)
        .filter(|child| child.kind() == "decorator")
        .find_map(|decorator| def_extern_object(decorator, source))?;
    let name = definition
        .child_by_field_name("name")
        .map(|n| text(n, source))
        .unwrap_or_default();
    Some(EntryPointHint {
        symbol,
        framework: FRAMEWORK.to_string(),
        rule: RULE.to_string(),
        evidence: format!(
            "@{ffi}.{DECORATOR}() on {name}(); C code calls it through an extern \"Python\" declaration"
        ),
        requires: None,
    })
}

/// `ffi` for a decorator written `@ffi.def_extern(…)`.
fn def_extern_object<'s>(decorator: Node, source: &'s str) -> Option<&'s str> {
    let call = decorator.named_child(0)?;
    if call.kind() != "call" {
        return None;
    }
    let function = call.child_by_field_name("function")?;
    let object = function.child_by_field_name("object")?;
    let attribute = function.child_by_field_name("attribute")?;
    let is_def_extern = function.kind() == "attribute"
        && object.kind() == "identifier"
        && text(attribute, source) == DECORATOR;
    is_def_extern.then(|| text(object, source))
}

#[cfg(test)]
mod tests {
    use mct_core::RelationKind::{Calls, Imports, References};
    use mct_core::{ParsedFile, SymbolKind};

    use crate::libraries::{module, parse, relation};

    const SOURCE: &str = r#"from cffi import FFI

ffi = FFI()
ffi.cdef("""
    int add(int a, int b);
    extern "Python" void on_progress(int);
    extern "Python" int on_error(int);
""")
lib = ffi.dlopen("./libmath.so")


@ffi.def_extern()
def on_progress(percent):
    print(percent)


@ffi.def_extern(name="on_error", error=-1)
def report_error(code):
    return code


@ffi.callback("int(int, int)")
def compare(a, b):
    return a - b


class Bridge:
    @ffi.def_extern()
    def on_event(self, value):
        return value


def def_extern():
    pass


@def_extern
def plain(value):
    return value


def total(values):
    buffer = ffi.new("int[]", values)
    return sum(lib.add(buffer[i], 0) for i in range(len(values)))
"#;

    /// `(symbol name, evidence)` of every hint, with its rule checked.
    fn hints(parsed: &ParsedFile) -> Vec<(String, String)> {
        parsed
            .entry_points
            .iter()
            .map(|hint| {
                assert_eq!(
                    (hint.framework.as_str(), hint.rule.as_str()),
                    ("cffi", "def-extern-callback")
                );
                assert!(hint.requires.is_none());
                let symbol = parsed.symbols.iter().find(|s| s.id == hint.symbol).unwrap();
                (symbol.name.clone(), hint.evidence.clone())
            })
            .collect()
    }

    #[test]
    fn def_extern_callbacks_are_possible_entry_points() {
        let parsed = parse("app/native.py", SOURCE);
        let hints = hints(&parsed);
        let named: Vec<_> = hints.iter().map(|(name, _)| name.as_str()).collect();
        // Both `def_extern` forms, at module level and in a class body.
        assert_eq!(named, ["on_progress", "report_error", "on_event"]);
        assert_eq!(
            hints[0].1,
            "@ffi.def_extern() on on_progress(); C code calls it through an extern \"Python\" declaration"
        );
        // `@ffi.callback(…)` and a bare local `@def_extern` are not cffi's
        // extern callbacks.
        for name in ["compare", "plain"] {
            assert!(!named.contains(&name), "{name}");
        }
    }

    #[test]
    fn cffi_ffi_object_and_library_calls_are_indexed() {
        let parsed = parse("app/native.py", SOURCE);
        relation(&parsed, "native", Imports, "FFI");
        assert_eq!(
            module(&parsed, "native", Calls, "FFI").as_deref(),
            Some("cffi")
        );
        // The ffi object and the loaded library are untyped values.
        for name in ["cdef", "dlopen"] {
            relation(&parsed, "native", Calls, name);
            assert_eq!(module(&parsed, "native", Calls, name), None, "{name}");
        }
        relation(&parsed, "total", Calls, "new");
        relation(&parsed, "total", Calls, "add");
        // The decorators stay references from the decorated function.
        relation(&parsed, "on_progress", References, "def_extern");
        relation(&parsed, "compare", References, "callback");
        // `ffi` and `lib` are module variables; the C declarations in the
        // `cdef` string are not symbols.
        for (name, kind) in [("ffi", SymbolKind::Variable), ("lib", SymbolKind::Variable)] {
            assert!(
                parsed
                    .symbols
                    .iter()
                    .any(|s| s.name == name && s.kind == kind),
                "{name}"
            );
        }
        assert!(!parsed.symbols.iter().any(|s| s.name == "add"));
    }
}
