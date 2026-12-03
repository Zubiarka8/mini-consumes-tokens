//! Gradle dependency declarations: a build script (Groovy `build.gradle`
//! or Kotlin `build.gradle.kts`) and a version catalog
//! (`gradle/libs.versions.toml`).

use super::script::{tokens, Kind};
use super::ManifestDependency;

/// Calls inside a `dependencies { … }` block that configure a dependency
/// instead of declaring one.
const NOT_CONFIGURATIONS: &[&str] = &[
    "exclude",
    "because",
    "version",
    "strictly",
    "require",
    "prefer",
    "reject",
    "attributes",
    "capabilities",
];

/// The external modules a build script declares in its `dependencies`
/// blocks (the project's and `buildscript`'s), each named `group:name`:
/// - a string coordinate, `implementation("g:a:1.0")` or
///   `testImplementation 'g:a:1.0'`, also wrapped in `platform(…)` or
///   `enforcedPlatform(…)`; a classifier or `@ext` suffix is not part of
///   the version;
/// - the Groovy map form, `implementation group: 'g', name: 'a', version: '1.0'`,
///   or its Kotlin named-argument form.
///
/// A script is code, so this reads what is written: a version from a
/// variable (`"g:a:$v"`) stays as written, and a catalog reference
/// (`libs.x`), a `project(…)` or a `files(…)` is no external module.
pub(super) fn parse_build_script(contents: &str) -> Vec<ManifestDependency> {
    let mut deps = Vec::new();
    let mut depth = 0usize;
    let mut block = None;
    let mut parentheses = 0usize;
    let mut statement_start = 0;
    let source = strip_comments(contents);
    for token in tokens(&source, true) {
        if !matches!(token.kind, Kind::Code) {
            continue;
        }
        match token.text {
            "(" => parentheses += 1,
            ")" => parentheses = parentheses.saturating_sub(1),
            "{" | "}" | ";" | "\n" if parentheses == 0 => {
                let statement = source[statement_start..token.start].trim();
                if block.is_some() {
                    deps.extend(declaration(statement));
                }
                match token.text {
                    "{" => {
                        depth += 1;
                        if block.is_none() && statement == "dependencies" {
                            block = Some(depth);
                        }
                    }
                    "}" => {
                        if block == Some(depth) {
                            block = None;
                        }
                        depth = depth.saturating_sub(1);
                    }
                    _ => {}
                }
                statement_start = token.start + 1;
            }
            _ => {}
        }
    }
    deps
}

/// The module `line` declares, if it is a `configuration …` call.
fn declaration(line: &str) -> Option<ManifestDependency> {
    let name_len = line
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(line.len());
    let configuration = &line[..name_len];
    if configuration.is_empty() || NOT_CONFIGURATIONS.contains(&configuration) {
        return None;
    }
    let mut args = line[name_len..].trim_start();
    args = args.strip_prefix('(').unwrap_or(args).trim_start();
    for wrapper in ["enforcedPlatform(", "platform("] {
        if let Some(inner) = args.strip_prefix(wrapper) {
            args = inner.trim_start();
        }
    }
    let Some(coordinate) = leading_string(args) else {
        return map_form(args);
    };
    let mut parts = coordinate.splitn(3, ':');
    let (group, artifact) = (parts.next()?, parts.next()?);
    if group.is_empty()
        || artifact.is_empty()
        || [group, artifact]
            .iter()
            .any(|part| part.contains(char::is_whitespace))
    {
        return None;
    }
    let version = parts
        .next()
        .map(coordinate_version)
        .filter(|v| !v.is_empty());
    Some(ManifestDependency {
        name: format!("{group}:{artifact}"),
        version: version.map(str::to_string),
    })
}

/// The version before a classifier or extension, preserving interpolation.
fn coordinate_version(version: &str) -> &str {
    let mut depth = 0usize;
    for token in tokens(version, true) {
        if matches!(token.kind, Kind::Code) {
            match token.text {
                "{" => depth += 1,
                "}" => depth = depth.saturating_sub(1),
                ":" | "@" if depth == 0 => return &version[..token.start],
                _ => {}
            }
        }
    }
    version
}

/// `group: 'g', name: 'a', version: '1.0'` (Groovy) or
/// `group = "g", name = "a", version = "1.0"` (Kotlin).
fn map_form(args: &str) -> Option<ManifestDependency> {
    let value = |key: &str| {
        args.split(',').find_map(|entry| {
            let entry = entry.trim();
            let rest = entry.strip_prefix(key)?.trim_start();
            let rest = rest.strip_prefix([':', '='])?.trim_start();
            leading_string(rest)
        })
    };
    Some(ManifestDependency {
        name: format!("{}:{}", value("group")?, value("name")?),
        version: value("version").map(str::to_string),
    })
}

/// The text of the single- or double-quoted string `text` starts with.
fn leading_string(text: &str) -> Option<&str> {
    match tokens(text, true).next()?.kind {
        Kind::Quoted(body) => Some(body),
        _ => None,
    }
}

/// Preserve line breaks and token boundaries when dropping comments.
fn strip_comments(contents: &str) -> String {
    let mut out = String::with_capacity(contents.len());
    for token in tokens(contents, true) {
        if matches!(token.kind, Kind::Comment | Kind::Incomplete) {
            out.push(' ');
            out.extend(token.text.chars().filter(|&c| c == '\n'));
        } else {
            out.push_str(token.text);
        }
    }
    out
}

/// The `[libraries]` of a version catalog, in alias order, each named
/// `group:name`. An
/// entry is a `"g:a:1.0"` string, or a table with `module = "g:a"` (or
/// `group` and `name`) and a version: a string, a `version.ref` into
/// `[versions]`, or a rich version (`{ strictly, require, prefer }`, first
/// found). A library with no version (a BOM manages it) keeps `None`.
pub(super) fn parse_version_catalog(contents: &str) -> Vec<ManifestDependency> {
    let Ok(doc) = contents.parse::<toml::Table>() else {
        return Vec::new();
    };
    let versions = doc.get("versions").and_then(toml::Value::as_table);
    let Some(libraries) = doc.get("libraries").and_then(toml::Value::as_table) else {
        return Vec::new();
    };
    let mut deps = Vec::new();
    for entry in libraries.values() {
        let dep = match entry {
            toml::Value::String(coordinate) => {
                let mut parts = coordinate.splitn(3, ':');
                match (parts.next(), parts.next()) {
                    (Some(group), Some(artifact)) => Some(ManifestDependency {
                        name: format!("{group}:{artifact}"),
                        version: parts.next().map(str::to_string),
                    }),
                    _ => None,
                }
            }
            toml::Value::Table(table) => library(table, versions),
            _ => None,
        };
        deps.extend(dep);
    }
    deps
}

fn library(table: &toml::Table, versions: Option<&toml::Table>) -> Option<ManifestDependency> {
    let text = |key: &str| table.get(key).and_then(toml::Value::as_str);
    let name = match text("module") {
        Some(module) => module.to_string(),
        None => format!("{}:{}", text("group")?, text("name")?),
    };
    let version = table.get("version").and_then(|declared| match declared {
        toml::Value::Table(rich) => match rich.get("ref").and_then(toml::Value::as_str) {
            Some(reference) => versions
                .and_then(|versions| versions.get(reference))
                .and_then(version_of),
            None => rich_version(rich),
        },
        declared => version_of(declared),
    });
    Some(ManifestDependency { name, version })
}

/// A `[versions]` entry or a library's `version`: a string or a rich
/// version.
fn version_of(value: &toml::Value) -> Option<String> {
    match value {
        toml::Value::String(version) => Some(version.clone()),
        toml::Value::Table(rich) => rich_version(rich),
        _ => None,
    }
}

/// The first of `strictly`, `require` and `prefer` a rich version sets.
fn rich_version(rich: &toml::Table) -> Option<String> {
    ["strictly", "require", "prefer"]
        .iter()
        .find_map(|key| rich.get(*key)?.as_str().map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(deps: Vec<ManifestDependency>) -> Vec<(String, Option<String>)> {
        deps.into_iter().map(|d| (d.name, d.version)).collect()
    }

    #[test]
    fn a_kotlin_build_script_declares_its_string_coordinates() {
        let script = r#"
plugins { kotlin("jvm") version "2.0.0" }
val ktor = "2.3.12"
dependencies {
    implementation("io.ktor:ktor-server-core:$ktor")
    implementation(platform("org.jetbrains.kotlinx:kotlinx-coroutines-bom:1.8.1"))
    api("com.squareup.okio:okio:3.9.0@jar") // a comment "x:y:1"
    implementation(libs.kotlinx.serialization)
    implementation(project(":core"))
    testImplementation("org.junit.jupiter:junit-jupiter:5.10.2") {
        exclude(group = "org.hamcrest", module = "hamcrest")
    }
    /* implementation("commented:out:1.0") */
}
"#;
        assert_eq!(
            pairs(parse_build_script(script)),
            [
                ("io.ktor:ktor-server-core".into(), Some("$ktor".into())),
                (
                    "org.jetbrains.kotlinx:kotlinx-coroutines-bom".into(),
                    Some("1.8.1".into())
                ),
                ("com.squareup.okio:okio".into(), Some("3.9.0".into())),
                (
                    "org.junit.jupiter:junit-jupiter".into(),
                    Some("5.10.2".into())
                ),
            ]
        );
    }

    #[test]
    fn a_groovy_build_script_declares_strings_and_maps_in_every_dependencies_block() {
        let script = r#"
buildscript {
    dependencies {
        classpath 'com.android.tools.build:gradle:8.5.0'
    }
}
dependencies {
    implementation 'com.google.guava:guava:33.2.1-jre'
    runtimeOnly group: 'org.postgresql', name: 'postgresql', version: '42.7.3'
    compileOnly "org.projectlombok:lombok"
}
task hello { doLast { println 'implementation "not:a:dependency"' } }
"#;
        assert_eq!(
            pairs(parse_build_script(script)),
            [
                (
                    "com.android.tools.build:gradle".into(),
                    Some("8.5.0".into())
                ),
                ("com.google.guava:guava".into(), Some("33.2.1-jre".into())),
                ("org.postgresql:postgresql".into(), Some("42.7.3".into())),
                ("org.projectlombok:lombok".into(), None),
            ]
        );
    }

    #[test]
    fn a_version_catalog_resolves_references_and_rich_versions() {
        let catalog = r#"
[versions]
ktor = "2.3.12"
guava = { strictly = "33.2.1-jre" }

[libraries]
ktor-core = { module = "io.ktor:ktor-server-core", version.ref = "ktor" }
guava = { group = "com.google.guava", name = "guava", version.ref = "guava" }
okio = "com.squareup.okio:okio:3.9.0"
junit = { module = "org.junit.jupiter:junit-jupiter", version = { require = "5.10.2" } }
bom-managed = { module = "org.slf4j:slf4j-api" }
"#;
        assert_eq!(
            pairs(parse_version_catalog(catalog)),
            [
                ("org.slf4j:slf4j-api".into(), None),
                ("com.google.guava:guava".into(), Some("33.2.1-jre".into())),
                (
                    "org.junit.jupiter:junit-jupiter".into(),
                    Some("5.10.2".into())
                ),
                ("io.ktor:ktor-server-core".into(), Some("2.3.12".into())),
                ("com.squareup.okio:okio".into(), Some("3.9.0".into())),
            ]
        );
    }
    #[test]
    fn inline_and_multiline_declarations_respect_quoted_braces() {
        let script = r##"
buildscript { dependencies { classpath("acme:plugin:1") } }
dependencies {
    implementation(
        name = "mapped",
        version = "2",
        group = "acme",
    )
    implementation("acme:interpolated:${versions["release:stable"]}:tests@jar")
    because("closing brace } inside a string")
    api/* configuration */("acme:after:3"); runtimeOnly("acme:runtime:4")
    constraints { implementation("acme:constrained:5") }
}
println("outside:this:block")
"##;
        assert_eq!(
            pairs(parse_build_script(script)),
            [
                ("acme:plugin".into(), Some("1".into())),
                ("acme:mapped".into(), Some("2".into())),
                (
                    "acme:interpolated".into(),
                    Some(r#"${versions["release:stable"]}"#.into())
                ),
                ("acme:after".into(), Some("3".into())),
                ("acme:runtime".into(), Some("4".into())),
                ("acme:constrained".into(), Some("5".into())),
            ]
        );
    }
}
