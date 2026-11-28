//! A caught exception type is a use of it: `except E:`, `except (A, B) as
//! e:`, `except* E:` and the Python 3.14 `except A, B:` each record a
//! `references` relation from the enclosing symbol, with the evidence a
//! bare use of that name gets. The `as` alias is a binding, not a use.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind};
use mct_lang_python::PythonParser;

const SOURCE: &str = r#"from app.errors import NotFound, Timeout


class Retry(Exception):
    pass


def load(store, key):
    try:
        return store[key]
    except NotFound:
        return None
    except (Timeout, Retry) as error:
        raise error
    except* ValueError:
        pass


def load_any(store, key):
    try:
        return store[key]
    except KeyError, IndexError:
        return None
    except unknown:
        return None
"#;

/// `(owner, target, line)` of every `references` relation.
fn references(parsed: &ParsedFile) -> Vec<(String, String, u32)> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| {
            let owner = parsed.symbols.iter().find(|s| s.id == r.from).unwrap();
            (owner.name.clone(), r.to_name.clone(), r.location.line)
        })
        .collect()
}

#[test]
fn caught_types_are_references_from_the_enclosing_function() {
    let parsed = mct_corpus::parse_source(&PythonParser, "app/load.py", "Python", SOURCE);
    let refs = references(&parsed);
    for (owner, target, line) in [
        ("load", "NotFound", 11),
        ("load", "Timeout", 13),
        ("load", "Retry", 13),
        ("load", "ValueError", 15),
        ("load_any", "KeyError", 22),
        ("load_any", "IndexError", 22),
    ] {
        assert!(
            refs.contains(&(owner.to_string(), target.to_string(), line)),
            "{owner} -> {target} at {line}: {refs:?}"
        );
    }
    // The alias is bound, not used, and a name with no evidence is skipped.
    for name in ["error", "unknown"] {
        assert!(refs.iter().all(|(_, t, _)| t != name), "{name}: {refs:?}");
    }
}
