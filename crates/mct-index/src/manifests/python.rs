//! Python dependency declarations: `requirements.txt`, `pyproject.toml` and
//! Pipenv's `Pipfile`.

use super::ManifestDependency;

/// One requirement per non-comment, non-option line. The version field
/// keeps the constraint as written (`">=2.0,<3.0"`), not a single resolved
/// version — pip itself doesn't resolve to one without a lockfile either.
pub(super) fn parse_requirements_txt(contents: &str) -> Vec<ManifestDependency> {
    contents
        .lines()
        .map(|raw_line| raw_line.split('#').next().unwrap_or("").trim())
        // blank, comment-only, or a pip option (-r, -e, --index-url, ...)
        .filter(|line| !line.is_empty() && !line.starts_with('-'))
        .filter_map(parse_requirement)
        .collect()
}

/// The dependencies a `pyproject.toml` declares, in this order:
///
/// - PEP 621 `[project] dependencies` and each list of
///   `[project.optional-dependencies]`;
/// - each list of PEP 735 `[dependency-groups]` (an `{ include-group = … }`
///   entry names a group, not a package);
/// - Poetry's `[tool.poetry.dependencies]`, each
///   `[tool.poetry.group.<name>.dependencies]` and the legacy
///   `[tool.poetry.dev-dependencies]`, without the `python` entry (the
///   interpreter constraint).
///
/// `[build-system] requires` is the build backend, not a dependency of the
/// project, so it is not read.
pub(super) fn parse_pyproject_toml(contents: &str) -> Vec<ManifestDependency> {
    let Ok(doc) = contents.parse::<toml::Table>() else {
        return Vec::new();
    };
    let mut deps = Vec::new();
    if let Some(project) = table(doc.get("project")) {
        deps.extend(requirement_list(project.get("dependencies")));
        if let Some(extras) = table(project.get("optional-dependencies")) {
            deps.extend(
                extras
                    .values()
                    .flat_map(|list| requirement_list(Some(list))),
            );
        }
    }
    if let Some(groups) = table(doc.get("dependency-groups")) {
        deps.extend(
            groups
                .values()
                .flat_map(|list| requirement_list(Some(list))),
        );
    }
    let poetry = table(doc.get("tool")).and_then(|tool| table(tool.get("poetry")));
    if let Some(poetry) = poetry {
        let groups = table(poetry.get("group"))
            .into_iter()
            .flat_map(|groups| groups.values())
            .filter_map(|group| table(group.get("dependencies")));
        let tables = table(poetry.get("dependencies"))
            .into_iter()
            .chain(groups)
            .chain(table(poetry.get("dev-dependencies")));
        let entries = tables
            .flat_map(|t| t.iter())
            .filter(|(name, _)| *name != "python");
        deps.extend(entries.map(|(name, spec)| named_dependency(name, spec)));
    }
    deps
}

/// The `[packages]` and `[dev-packages]` of a Pipenv `Pipfile`. `[requires]`
/// is the interpreter, and `[[source]]` the package indexes.
pub(super) fn parse_pipfile(contents: &str) -> Vec<ManifestDependency> {
    let Ok(doc) = contents.parse::<toml::Table>() else {
        return Vec::new();
    };
    ["packages", "dev-packages"]
        .into_iter()
        .filter_map(|section| table(doc.get(section)))
        .flat_map(|t| t.iter())
        .map(|(name, spec)| named_dependency(name, spec))
        .collect()
}

/// A `name = spec` entry of a Poetry or Pipenv table: `spec` is a version
/// string or a table with a `version` key (a `path` or `git` table has
/// none). `"*"` is any version, so no constraint.
fn named_dependency(name: &str, spec: &toml::Value) -> ManifestDependency {
    let version = spec
        .as_str()
        .or_else(|| spec.get("version").and_then(toml::Value::as_str))
        .filter(|version| *version != "*");
    ManifestDependency {
        name: name.to_string(),
        version: version.map(str::to_string),
    }
}

fn table(value: Option<&toml::Value>) -> Option<&toml::Table> {
    value.and_then(toml::Value::as_table)
}

/// Each PEP 508 string of a TOML array; other entries are skipped.
fn requirement_list(value: Option<&toml::Value>) -> Vec<ManifestDependency> {
    value
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .filter_map(parse_requirement)
        .collect()
}

/// One PEP 508 requirement (`click[colors]~=8.1; python_version >= "3.10"`):
/// its name without extras, and its version constraint without the
/// environment marker. A direct reference (`name @ url`) has no version.
fn parse_requirement(spec: &str) -> Option<ManifestDependency> {
    let spec = spec.split(';').next().unwrap_or(spec).trim();
    let (name_part, version) = match spec.split_once('@') {
        Some((name, _)) if !name.contains(OPERATORS) => (name, None),
        _ => split_requirement(spec),
    };
    let name = name_part.split('[').next().unwrap_or(name_part).trim();
    (!name.is_empty()).then(|| ManifestDependency {
        name: name.to_string(),
        version,
    })
}

const OPERATORS: [char; 5] = ['=', '>', '<', '!', '~'];

fn split_requirement(spec: &str) -> (&str, Option<String>) {
    match spec.find(OPERATORS) {
        Some(idx) if idx > 0 => (spec[..idx].trim(), Some(spec[idx..].trim().to_string())),
        _ => (spec.trim(), None),
    }
}
