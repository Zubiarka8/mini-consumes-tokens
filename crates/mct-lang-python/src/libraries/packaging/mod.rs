//! packaging (PyPA version, specifier, marker and requirement parsing)
//! application patterns through the shared Python parser. The library is
//! plain classes and functions, so its uses are ordinary imports, calls,
//! annotations, function values and caught exceptions.

use mct_core::RelationKind::{Calls, Imports, References};

use crate::libraries::{evidence, parse, relation};

const SOURCE: &str = r#"from packaging.markers import default_environment
from packaging.requirements import InvalidRequirement, Requirement
from packaging.specifiers import SpecifierSet
from packaging.utils import canonicalize_name
from packaging.version import InvalidVersion, Version


class PluginSpec:
    def __init__(self, line: str):
        self.requirement = Requirement(line)
        self.name = canonicalize_name(self.requirement.name)

    def accepts(self, version: str) -> bool:
        try:
            candidate = Version(version)
        except InvalidVersion:
            return False
        return self.requirement.specifier.contains(candidate, prereleases=False)

    def applies(self, environment=None) -> bool:
        marker = self.requirement.marker
        return marker is None or marker.evaluate(environment or default_environment())


def newest(versions: list[str]) -> Version:
    return max(map(Version, versions))


def compatible(installed: Version, spec: SpecifierSet) -> bool:
    return installed in spec


def parse_lines(lines):
    specs = []
    for line in lines:
        try:
            specs.append(PluginSpec(line))
        except InvalidRequirement:
            continue
    return specs
"#;

/// The module evidence on `from -kind-> to`.
fn module(
    parsed: &mct_core::ParsedFile,
    from: &str,
    kind: mct_core::RelationKind,
    to: &str,
) -> Option<String> {
    evidence(parsed, from, kind, to).and_then(|t| t.module)
}

#[test]
fn packaging_versions_specifiers_and_markers_are_indexed() {
    let parsed = parse("app/plugins.py", SOURCE);
    // Each `from packaging.<module> import name` names its submodule.
    for (name, submodule) in [
        ("default_environment", "markers"),
        ("Requirement", "requirements"),
        ("SpecifierSet", "specifiers"),
        ("canonicalize_name", "utils"),
        ("Version", "version"),
    ] {
        relation(&parsed, "plugins", Imports, name);
        assert_eq!(
            module(&parsed, "plugins", Imports, name).as_deref(),
            Some(submodule)
        );
    }
    // Constructors and helpers are calls that keep the import's module.
    for (from, to, submodule) in [
        ("__init__", "Requirement", "requirements"),
        ("__init__", "canonicalize_name", "utils"),
        ("accepts", "Version", "version"),
        ("applies", "default_environment", "markers"),
    ] {
        assert_eq!(
            module(&parsed, from, Calls, to).as_deref(),
            Some(submodule),
            "{from} -> {to}"
        );
    }
    // `Version` used as a value and in annotations is a reference.
    relation(&parsed, "newest", References, "Version");
    relation(&parsed, "compatible", References, "Version");
    relation(&parsed, "compatible", References, "SpecifierSet");
    // A caught parse error is a use of the exception class.
    assert_eq!(
        module(&parsed, "accepts", References, "InvalidVersion").as_deref(),
        Some("version")
    );
    assert_eq!(
        module(&parsed, "parse_lines", References, "InvalidRequirement").as_deref(),
        Some("requirements")
    );
    // Methods on parsed objects carry no type claim.
    relation(&parsed, "accepts", Calls, "contains");
    let marker = evidence(&parsed, "applies", Calls, "evaluate").expect("member evidence");
    assert!(marker.member && marker.module.is_none());
}
