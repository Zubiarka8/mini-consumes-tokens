//! A PEP 544 protocol, a class with `typing.Protocol` among its bases, is an
//! `interface`, as a TS interface or a Swift protocol is; its methods stay
//! `method`s of it. The base counts only when the file proves it is the
//! `typing` (or `typing_extensions`) one: a bare name only their imports
//! bind, or `Protocol` on a module alias of them. Anything else, an abstract
//! base class included, stays a `class`.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::SymbolKind;
use mct_lang_python::PythonParser;

fn kinds(source: &str) -> Vec<(String, SymbolKind, Option<String>)> {
    let parsed = mct_corpus::parse_source(&PythonParser, "src/shapes.py", "Python", source);
    parsed
        .symbols
        .iter()
        .filter(|s| !matches!(s.kind, SymbolKind::Module))
        .map(|s| (s.name.clone(), s.kind, s.parent.clone()))
        .collect()
}

fn row(name: &str, kind: SymbolKind, parent: Option<&str>) -> (String, SymbolKind, Option<String>) {
    (name.to_string(), kind, parent.map(str::to_string))
}

fn kind_of(source: &str, name: &str) -> SymbolKind {
    let rows = kinds(source);
    rows.iter().find(|r| r.0 == name).unwrap().1
}

#[test]
fn a_subclass_of_typing_protocol_is_an_interface() {
    let source = r#"import typing
import typing_extensions as te
from typing import Protocol, TypeVar
from typing_extensions import Protocol as P
T = TypeVar("T")
class Sized(Protocol):
    def size(self) -> int: ...
class Box(Protocol[T]):
    def get(self) -> T: ...
class Closer(typing.Protocol):
    def close(self) -> None: ...
class Reader(Sized, te.Protocol):
    def read(self) -> bytes: ...
class Named(P):
    name: str
class File(Sized):
    def size(self) -> int:
        return 0
"#;
    assert_eq!(
        kinds(source)
            .into_iter()
            .filter(|r| r.0 != "T")
            .collect::<Vec<_>>(),
        [
            row("Sized", SymbolKind::Interface, None),
            row("size", SymbolKind::Method, Some("Sized")),
            row("Box", SymbolKind::Interface, None),
            row("get", SymbolKind::Method, Some("Box")),
            row("Closer", SymbolKind::Interface, None),
            row("close", SymbolKind::Method, Some("Closer")),
            row("Reader", SymbolKind::Interface, None),
            row("read", SymbolKind::Method, Some("Reader")),
            row("Named", SymbolKind::Interface, None),
            row("name", SymbolKind::Field, Some("Named")),
            row("File", SymbolKind::Class, None),
            row("size", SymbolKind::Method, Some("File")),
        ]
    );
}

#[test]
fn a_base_named_protocol_from_anywhere_else_proves_nothing() {
    for source in [
        "from .typing import Protocol\nclass Sized(Protocol):\n    pass\n",
        "from models.typing import Protocol\nclass Sized(Protocol):\n    pass\n",
        "from typing import Protocol\nProtocol = object\nclass Sized(Protocol):\n    pass\n",
        "class Protocol:\n    pass\nclass Sized(Protocol):\n    pass\n",
        "import models as typing\nclass Sized(typing.Protocol):\n    pass\n",
        "from typing import Generic\nclass Sized(Generic):\n    pass\n",
        "from abc import ABC\nclass Sized(ABC):\n    pass\n",
    ] {
        assert_eq!(kind_of(source, "Sized"), SymbolKind::Class, "{source}");
    }
}
