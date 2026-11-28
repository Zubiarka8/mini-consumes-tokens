//! typing_extensions (backports of new `typing` features) application
//! patterns through the shared Python parser. Every construct is a typing
//! name: base classes, decorators and annotations, so uses are ordinary
//! `extends`/`references` relations with the import's module evidence.

use mct_core::RelationKind::{Calls, Extends, Imports, Overrides, References};
use mct_core::{ParsedFile, RelationKind, SymbolKind};

use crate::libraries::{evidence, parse, relation};

const SOURCE: &str = r#"
from __future__ import annotations

from typing import TYPE_CHECKING

from typing_extensions import (
    Annotated,
    Literal,
    NotRequired,
    Protocol,
    Self,
    TypedDict,
    deprecated,
    final,
    override,
    overload,
    runtime_checkable,
)

if TYPE_CHECKING:
    from app.models import Order


class Address(TypedDict):
    street: str
    city: NotRequired[str]


@runtime_checkable
class Repository(Protocol):
    def get(self, key: str) -> Order: ...

    def with_cache(self) -> Self: ...


class Base:
    def save(self) -> None:
        pass


@final
class Invoice(Base):
    status: Literal["draft", "sent"] = "draft"

    @override
    def save(self) -> None:
        super().save()

    def tagged(self, label: Annotated[str, "max=20"]) -> Self:
        return self


@overload
def parse(raw: str) -> int: ...
@overload
def parse(raw: bytes) -> int: ...
def parse(raw):
    return int(raw)


@deprecated("Use parse() instead")
def old_parse(raw):
    return parse(raw)


def check(repo: Repository) -> bool:
    return isinstance(repo, Repository)
"#;

/// The module evidence on `from -kind-> to`.
fn module(parsed: &ParsedFile, from: &str, kind: RelationKind, to: &str) -> Option<String> {
    evidence(parsed, from, kind, to).and_then(|t| t.module)
}

#[test]
fn typing_extensions_bases_decorators_and_annotations_are_indexed() {
    let parsed = parse("app/billing.py", SOURCE);
    relation(&parsed, "billing", Imports, "typing_extensions");
    // `TypedDict` and `Protocol` are bases, with the import's module.
    for (class, base) in [("Address", "TypedDict"), ("Repository", "Protocol")] {
        assert_eq!(
            module(&parsed, class, Extends, base).as_deref(),
            Some("typing_extensions")
        );
    }
    // Decorators reference the decorated symbol's decorator name.
    for (from, decorator) in [
        ("Repository", "runtime_checkable"),
        ("Invoice", "final"),
        ("save", "override"),
        ("parse", "overload"),
        ("old_parse", "deprecated"),
    ] {
        assert_eq!(
            module(&parsed, from, References, decorator).as_deref(),
            Some("typing_extensions"),
            "{from} -> {decorator}"
        );
    }
    // `@override` does not replace the overrides relation to the base.
    let overrides = evidence(&parsed, "save", Overrides, "save").expect("qualifier");
    assert_eq!(overrides.qualifier.as_deref(), Some("Base"));
    // Annotation names are references, also inside subscripts.
    for (from, name) in [
        ("Address", "NotRequired"),
        ("with_cache", "Self"),
        ("Invoice", "Literal"),
        ("tagged", "Annotated"),
    ] {
        assert_eq!(
            module(&parsed, from, References, name).as_deref(),
            Some("typing_extensions")
        );
    }
    // An import under `if TYPE_CHECKING:` is an import all the same.
    assert_eq!(
        module(&parsed, "get", References, "Order").as_deref(),
        Some("models")
    );
    // Each `@overload` stub and the implementation are functions of one name.
    let parses = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "parse" && s.kind == SymbolKind::Function)
        .count();
    assert_eq!(parses, 3);
    relation(&parsed, "old_parse", Calls, "parse");
    relation(&parsed, "check", References, "Repository");
    // TypedDict keys are fields of the class.
    let city = parsed
        .symbols
        .iter()
        .find(|s| s.name == "city")
        .expect("city");
    assert_eq!(
        (city.kind, city.parent.as_deref()),
        (SymbolKind::Field, Some("Address"))
    );
}
