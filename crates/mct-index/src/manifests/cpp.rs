//! C and C++ dependency declarations: vcpkg and Conan.

use std::collections::HashMap;

use super::ManifestDependency;

/// The `dependencies` of a `vcpkg.json`: a port name, or an object with a
/// `name` and an optional `version>=` minimum. An override takes precedence
/// over the minimum. Otherwise the version can be absent (the baseline decides).
pub(super) fn parse_vcpkg_json(contents: &str) -> Vec<ManifestDependency> {
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(contents) else {
        return Vec::new();
    };
    let text = |value: &serde_json::Value, key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    };
    let overrides: HashMap<String, String> = doc
        .get("overrides")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| Some((text(o, "name")?, text(o, "version")?)))
        .collect();
    let Some(entries) = doc
        .get("dependencies")
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let (name, minimum) = match entry {
                serde_json::Value::String(name) => (name.clone(), None),
                object => (text(object, "name")?, text(object, "version>=")),
            };
            let version = overrides.get(&name).cloned().or(minimum);
            Some(ManifestDependency { name, version })
        })
        .collect()
}

/// The references of a `conanfile.txt`'s `[requires]`, `[tool_requires]`,
/// `[build_requires]` and `[test_requires]` sections:
/// `name/version[@user/channel][#revision]`, the version possibly a range
/// (`[>=1.2 <2]`). A `conanfile.py` is code and is not read.
pub(super) fn parse_conanfile_txt(contents: &str) -> Vec<ManifestDependency> {
    const SECTIONS: &[&str] = &[
        "requires",
        "tool_requires",
        "build_requires",
        "test_requires",
    ];
    let mut deps = Vec::new();
    let mut in_requires = false;
    for line in contents.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            // A version range is `name/[…]`, never a whole line in brackets.
            in_requires = SECTIONS.contains(&section.trim());
            continue;
        }
        if !in_requires || line.is_empty() {
            continue;
        }
        let reference = line.split('@').next().unwrap_or(line);
        let (name, version) = match reference.split_once('/') {
            Some((name, version)) => (name, Some(version.trim())),
            None => (reference, None),
        };
        deps.push(ManifestDependency {
            name: name.trim().to_string(),
            version: version.filter(|v| !v.is_empty()).map(str::to_string),
        });
    }
    deps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(deps: Vec<ManifestDependency>) -> Vec<(String, Option<String>)> {
        deps.into_iter().map(|d| (d.name, d.version)).collect()
    }

    #[test]
    fn vcpkg_ports_take_a_minimum_or_an_override() {
        let manifest = r#"{
            "name": "demo",
            "dependencies": [
                "fmt",
                { "name": "boost-asio", "version>=": "1.85.0" },
                { "name": "zlib", "host": true, "version>=": "1.4.0" }
            ],
            "overrides": [{ "name": "zlib", "version": "1.3.1" }]
        }"#;
        assert_eq!(
            pairs(parse_vcpkg_json(manifest)),
            [
                ("fmt".into(), None),
                ("boost-asio".into(), Some("1.85.0".into())),
                ("zlib".into(), Some("1.3.1".into())),
            ]
        );
    }

    #[test]
    fn conan_references_from_the_requires_sections_only() {
        let conanfile = "[requires]\nzlib/1.3.1\n# a comment\nboost/[>=1.80 <2]@demo/stable#rev1\n\n[generators]\nCMakeDeps\n\n[tool_requires]\ncmake/3.29.3\n";
        assert_eq!(
            pairs(parse_conanfile_txt(conanfile)),
            [
                ("zlib".into(), Some("1.3.1".into())),
                ("boost".into(), Some("[>=1.80 <2]".into())),
                ("cmake".into(), Some("3.29.3".into())),
            ]
        );
    }
}
