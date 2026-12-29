//! Dependency-manifest detection: a best-effort parse of a handful of
//! well-known manifest file *names* (not extensions, and not routed through
//! `LanguageParser` — a manifest isn't source code to symbol-index) found
//! while walking a repo, recording what each declares in the `dependencies`
//! table.
//!
//! Deliberately narrow scope: the manifest formats of the languages this
//! workspace already has a `LanguageParser` for (Python has three,
//! `requirements.txt`, `pyproject.toml` and `Pipfile`). A manifest that is
//! code (a Gradle build script, `Package.swift`, a `Podfile`) is read for
//! the declarations it writes literally, never run; one that only code can
//! describe (`conanfile.py`, CMake's `FetchContent`) is left out.
//! A version can legitimately be absent (path/git dependencies, or a
//! `{ workspace = true }` entry whose real version lives in the workspace
//! root's own manifest, itself scanned as its own file) — recorded as
//! `None`, not skipped.

mod apple;
mod composer;
mod cpp;
mod csproj;
pub(crate) mod go;
mod godot;
mod gradle;
mod javascript;
pub(crate) mod lua;
mod maven;
mod python;
mod rust;
mod script;

pub(crate) use rust::{cargo_library_name, cargo_path_renames};

use apple::{parse_cartfile, parse_package_swift, parse_podfile};
use composer::parse_composer_json;
use cpp::{parse_conanfile_txt, parse_vcpkg_json};
use csproj::parse_csproj;
use go::parse_go_mod;
use gradle::{parse_build_script, parse_version_catalog};
use javascript::parse_package_json;
use lua::parse_rockspec;
use maven::parse_pom_xml;
use python::{parse_pipfile, parse_pyproject_toml, parse_requirements_txt};
use rust::parse_cargo_toml;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDependency {
    pub name: String,
    pub version: Option<String>,
}

/// The ecosystem a recognized manifest file name belongs to, or `None` if
/// `file_name` isn't one this module knows how to parse.
pub fn manifest_language(file_name: &str) -> Option<&'static str> {
    match file_name {
        "Cargo.toml" => Some("rust"),
        "package.json" => Some("javascript_typescript"),
        "requirements.txt" | "pyproject.toml" | "Pipfile" => Some("python"),
        "go.mod" => Some("go"),
        "project.godot" => Some("gdscript"),
        name if is_rockspec(name) => Some("lua"),
        "composer.json" => Some("php"),
        name if is_csproj(name) => Some("csharp"),
        "pom.xml" | "build.gradle" => Some("java"),
        name if is_version_catalog(name) => Some("java"),
        "build.gradle.kts" => Some("kotlin"),
        "vcpkg.json" | "conanfile.txt" => Some("cpp"),
        // CocoaPods and Carthage serve Objective-C too.
        "Package.swift" | "Podfile" | "Cartfile" | "Cartfile.private" => Some("swift"),
        _ => None,
    }
}

/// A LuaRocks manifest is named `<package>-<version>-<revision>.rockspec`, so
/// it is recognized by its extension rather than by an exact file name.
pub(crate) fn is_rockspec(file_name: &str) -> bool {
    file_name.ends_with(".rockspec") && file_name.len() > ".rockspec".len()
}

/// A Gradle version catalog is `<name>.versions.toml` (`libs.versions.toml`
/// by default).
fn is_version_catalog(file_name: &str) -> bool {
    file_name.ends_with(".versions.toml") && file_name.len() > ".versions.toml".len()
}

/// A .NET project file is named `<project>.csproj`, so it is recognized by its
/// extension rather than by an exact file name.
pub(crate) fn is_csproj(file_name: &str) -> bool {
    file_name.ends_with(".csproj") && file_name.len() > ".csproj".len()
}

/// One entry per dependency name: a name declared in several sections
/// (`[dependencies]` and `[dev-dependencies]`, `dependencies` and
/// `devDependencies`, a repeated `requirements.txt` line or `go.mod`
/// `require`) keeps its first occurrence, which is the primary section since
/// each parser reads those first. The `dependencies` table is
/// `UNIQUE(manifest_path, name)`, so a duplicate would otherwise fail the
/// whole reindex.
pub fn parse_manifest(file_name: &str, contents: &str) -> Vec<ManifestDependency> {
    let deps = match file_name {
        "Cargo.toml" => parse_cargo_toml(contents),
        "package.json" => parse_package_json(contents),
        "requirements.txt" => parse_requirements_txt(contents),
        "pyproject.toml" => parse_pyproject_toml(contents),
        "Pipfile" => parse_pipfile(contents),
        "go.mod" => parse_go_mod(contents),
        "project.godot" => godot::plugins(contents),
        name if is_rockspec(name) => parse_rockspec(contents),
        "composer.json" => parse_composer_json(contents),
        name if is_csproj(name) => parse_csproj(contents),
        "pom.xml" => parse_pom_xml(contents),
        "build.gradle" | "build.gradle.kts" => parse_build_script(contents),
        name if is_version_catalog(name) => parse_version_catalog(contents),
        "vcpkg.json" => parse_vcpkg_json(contents),
        "conanfile.txt" => parse_conanfile_txt(contents),
        "Package.swift" => parse_package_swift(contents),
        "Podfile" => parse_podfile(contents),
        "Cartfile" | "Cartfile.private" => parse_cartfile(contents),
        _ => Vec::new(),
    };
    dedupe_by_name(deps)
}

/// The first entry of each name, in order.
pub(crate) fn dedupe_by_name(deps: Vec<ManifestDependency>) -> Vec<ManifestDependency> {
    let mut seen = std::collections::HashSet::new();
    deps.into_iter()
        .filter(|d| seen.insert(d.name.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_toml_reads_plain_and_inline_table_versions() {
        let deps = parse_cargo_toml(
            r#"
            [package]
            name = "demo"

            [dependencies]
            thiserror = "2"
            serde = { version = "1.0.229", features = ["derive"] }
            mct-core = { path = "../mct-core" }

            [dev-dependencies]
            proptest = "1"
            "#,
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "thiserror" && d.version.as_deref() == Some("2")));
        assert!(deps
            .iter()
            .any(|d| d.name == "serde" && d.version.as_deref() == Some("1.0.229")));
        assert!(
            deps.iter()
                .any(|d| d.name == "mct-core" && d.version.is_none()),
            "path dependency has no version"
        );
        assert!(deps.iter().any(|d| d.name == "proptest"));
    }

    #[test]
    fn cargo_toml_reads_workspace_dependencies_table() {
        let deps = parse_cargo_toml(
            r#"
            [workspace]
            members = ["crates/a"]

            [workspace.dependencies]
            tree-sitter = "0.25"
            "#,
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "tree-sitter" && d.version.as_deref() == Some("0.25")));
    }

    #[test]
    fn package_json_reads_all_four_dependency_sections() {
        let deps = parse_package_json(
            r#"{
                "dependencies": { "react": "^18.3.1" },
                "devDependencies": { "typescript": "5.6.0" },
                "peerDependencies": { "react-dom": "^18.0.0" },
                "optionalDependencies": { "fsevents": "2.3.0" }
            }"#,
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "react" && d.version.as_deref() == Some("^18.3.1")));
        assert!(deps.iter().any(|d| d.name == "typescript"));
        assert!(deps.iter().any(|d| d.name == "react-dom"));
        assert!(deps.iter().any(|d| d.name == "fsevents"));
    }

    #[test]
    fn requirements_txt_skips_comments_options_and_markers() {
        let deps = parse_requirements_txt(
            "# a comment\nrequests==2.31.0\nflask>=2.0,<3.0\nnumpy\nclick[extras]~=8.1.3; python_version >= \"3.8\"\n-e git+https://example.com/foo#egg=foo\n--index-url https://example.com\n",
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "requests" && d.version.as_deref() == Some("==2.31.0")));
        assert!(deps
            .iter()
            .any(|d| d.name == "flask" && d.version.as_deref() == Some(">=2.0,<3.0")));
        assert!(deps
            .iter()
            .any(|d| d.name == "numpy" && d.version.is_none()));
        assert!(
            deps.iter()
                .any(|d| d.name == "click" && d.version.as_deref() == Some("~=8.1.3")),
            "extras and environment marker must be stripped"
        );
        assert_eq!(
            deps.len(),
            4,
            "pip options (-e, --index-url) must not become dependencies: {deps:?}"
        );
    }

    #[test]
    fn requirements_txt_reads_a_direct_reference_by_its_name() {
        let deps = parse_requirements_txt("demo @ git+https://example.com/demo.git@v1#egg=demo\n");
        assert_eq!(
            deps,
            [ManifestDependency {
                name: "demo".to_string(),
                version: None,
            }],
            "the URL of `name @ url` is no version"
        );
    }

    #[test]
    fn pyproject_toml_reads_pep_621_dependencies_extras_and_groups() {
        let deps = parse_manifest(
            "pyproject.toml",
            r#"
            [project]
            name = "demo"
            requires-python = ">=3.10"
            dependencies = [
                "requests>=2.31",
                "click[colors]~=8.1; python_version >= '3.10'",
                "demo-lib @ https://example.com/demo_lib-1.0.tar.gz",
            ]

            [project.optional-dependencies]
            docs = ["sphinx==7.2.6"]

            [dependency-groups]
            test = ["pytest>=8", { include-group = "lint" }]
            lint = ["ruff", "requests"]

            [build-system]
            requires = ["hatchling"]
            "#,
        );
        let mut found: Vec<(&str, Option<&str>)> = deps
            .iter()
            .map(|d| (d.name.as_str(), d.version.as_deref()))
            .collect();
        // TOML tables keep no key order; arrays do.
        found.sort_unstable();
        assert_eq!(
            found,
            [
                ("click", Some("~=8.1")),
                ("demo-lib", None),
                ("pytest", Some(">=8")),
                ("requests", Some(">=2.31")),
                ("ruff", None),
                ("sphinx", Some("==7.2.6")),
            ],
            "the build backend is no dependency, and a repeated name keeps its first version"
        );
    }

    #[test]
    fn pyproject_toml_reads_poetry_tables_and_skips_python() {
        let deps = parse_manifest(
            "pyproject.toml",
            r#"
            [tool.poetry.dependencies]
            python = "^3.11"
            django = "^5.0"
            celery = { version = "^5.3", extras = ["redis"] }
            internal = { path = "../internal", develop = true }

            [tool.poetry.group.dev.dependencies]
            pytest = "^8.0"

            [tool.poetry.dev-dependencies]
            black = "^24.1"
            "#,
        );
        let mut found: Vec<(&str, Option<&str>)> = deps
            .iter()
            .map(|d| (d.name.as_str(), d.version.as_deref()))
            .collect();
        // TOML tables keep no key order; arrays do.
        found.sort_unstable();
        assert_eq!(
            found,
            [
                ("black", Some("^24.1")),
                ("celery", Some("^5.3")),
                ("django", Some("^5.0")),
                ("internal", None),
                ("pytest", Some("^8.0")),
            ]
        );
        assert_eq!(manifest_language("pyproject.toml"), Some("python"));
    }

    #[test]
    fn a_pyproject_toml_without_dependencies_or_malformed_gives_none() {
        assert!(parse_manifest("pyproject.toml", "[tool.ruff]\nline-length = 100\n").is_empty());
        assert!(parse_manifest("pyproject.toml", "[project\ndependencies = [").is_empty());
    }

    #[test]
    fn pipfile_reads_packages_and_dev_packages() {
        let deps = parse_manifest(
            "Pipfile",
            r#"
            [[source]]
            url = "https://pypi.org/simple"
            name = "pypi"

            [packages]
            flask = "==3.0.2"
            gunicorn = "*"
            records = { version = ">=0.5", extras = ["pandas"] }
            mylib = { git = "https://example.com/mylib.git", ref = "v1" }

            [dev-packages]
            pytest = "*"

            [requires]
            python_version = "3.12"
            "#,
        );
        let mut found: Vec<(&str, Option<&str>)> = deps
            .iter()
            .map(|d| (d.name.as_str(), d.version.as_deref()))
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                ("flask", Some("==3.0.2")),
                ("gunicorn", None),
                ("mylib", None),
                ("pytest", None),
                ("records", Some(">=0.5")),
            ],
            "`*` is no constraint, and `[requires]` is the interpreter"
        );
        assert_eq!(manifest_language("Pipfile"), Some("python"));
    }

    #[test]
    fn go_mod_reads_block_and_single_line_require() {
        let deps = parse_go_mod(
            "module example.com/app\n\ngo 1.21\n\nrequire (\n\tgithub.com/foo/bar v1.2.3\n\tgithub.com/baz/qux v0.5.0 // indirect\n)\n\nrequire github.com/single/dep v2.0.0\n",
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "github.com/foo/bar" && d.version.as_deref() == Some("v1.2.3")));
        assert!(
            deps.iter()
                .any(|d| d.name == "github.com/baz/qux" && d.version.as_deref() == Some("v0.5.0")),
            "trailing // indirect comment must be stripped"
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "github.com/single/dep" && d.version.as_deref() == Some("v2.0.0")));
        assert_eq!(deps.len(), 3);
    }

    #[test]
    fn rockspec_reads_dependency_tables_and_skips_the_interpreter() {
        let deps = parse_manifest(
            "demo-1.0-1.rockspec",
            r#"
package = "demo"
version = "1.0-1"
external_dependencies = {
   OPENSSL = { header = "openssl/ssl.h" },
}
dependencies = {
   "lua >= 5.1, < 5.5",
   "luasocket ~> 3.0",  -- network
   'lpeg',
}
build_dependencies = { "luarocks-build-rust-mlua >= 0.2" }
test_dependencies = {
   "busted 2.1.1",
}
"#,
        );
        assert!(deps
            .iter()
            .any(|d| d.name == "luasocket" && d.version.as_deref() == Some("~> 3.0")));
        assert!(deps.iter().any(|d| d.name == "lpeg" && d.version.is_none()));
        assert!(deps.iter().any(
            |d| d.name == "luarocks-build-rust-mlua" && d.version.as_deref() == Some(">= 0.2")
        ));
        assert!(deps
            .iter()
            .any(|d| d.name == "busted" && d.version.as_deref() == Some("2.1.1")));
        assert_eq!(
            deps.len(),
            4,
            "`lua` and external headers are not packages: {deps:?}"
        );
        assert_eq!(manifest_language("demo-1.0-1.rockspec"), Some("lua"));
        assert_eq!(manifest_language(".rockspec"), None);
    }

    #[test]
    fn malformed_rockspec_returns_empty_not_panic() {
        assert!(parse_manifest("x-1-1.rockspec", "dependencies = { \"unterminated").is_empty());
        assert!(parse_manifest("x-1-1.rockspec", "dependencies = ").is_empty());
        assert!(parse_manifest("x-1-1.rockspec", "").is_empty());
    }

    #[test]
    fn a_name_in_several_sections_is_kept_once_with_its_first_version() {
        let cargo = parse_manifest(
            "Cargo.toml",
            "[dependencies]\ntokio = { version = \"1.53.1\", features = [\"rt\"] }\n\n[dev-dependencies]\ntokio = { version = \"1.53.1\", features = [\"io-util\"] }\nproptest = \"1\"\n\n[build-dependencies]\ntokio = \"1\"\n",
        );
        assert_eq!(
            cargo.iter().filter(|d| d.name == "tokio").count(),
            1,
            "{cargo:?}"
        );
        assert!(cargo
            .iter()
            .any(|d| d.name == "tokio" && d.version.as_deref() == Some("1.53.1")));
        assert_eq!(cargo.len(), 2);

        let npm = parse_manifest(
            "package.json",
            r#"{"dependencies": {"react": "^18.3.1"}, "devDependencies": {"react": "18.0.0"}}"#,
        );
        assert_eq!(
            npm,
            vec![ManifestDependency {
                name: "react".into(),
                version: Some("^18.3.1".into())
            }]
        );

        assert_eq!(
            parse_manifest("requirements.txt", "flask==2.3.0\nflask==2.3.0\n").len(),
            1
        );
        assert_eq!(
            parse_manifest(
                "go.mod",
                "module m\n\nrequire a.com/b v1.0.0\nrequire a.com/b v1.0.0\n"
            )
            .len(),
            1
        );
    }

    #[test]
    fn composer_json_reads_packages_and_skips_platform_requirements() {
        let deps = parse_manifest(
            "composer.json",
            r#"{
                "require": {
                    "php": "^8.2",
                    "ext-mbstring": "*",
                    "laravel/framework": "^12.0",
                    "laravel/tinker": "^2.10"
                },
                "require-dev": { "phpunit/phpunit": "^11.5", "laravel/framework": "^11.0" },
                "autoload": { "psr-4": { "App\\": "app/" } }
            }"#,
        );
        let names: Vec<_> = deps.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            ["laravel/framework", "laravel/tinker", "phpunit/phpunit"]
        );
        // The primary section wins for a name declared twice.
        assert_eq!(deps[0].version.as_deref(), Some("^12.0"));
        assert_eq!(manifest_language("composer.json"), Some("php"));
    }

    #[test]
    fn csproj_reads_package_references_with_attribute_or_element_versions() {
        let deps = parse_manifest(
            "App.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Newtonsoft.Json" Version="13.0.3" />
    <PackageReference
        Include="Serilog"
        Version="3.1.1">
      <PrivateAssets>all</PrivateAssets>
    </PackageReference>
    <PackageReference Include="Dapper">
      <Version>2.1.35</Version>
    </PackageReference>
    <PackageReference Include="Central.Managed" />
    <!-- <PackageReference Include="Commented.Out" Version="1.0.0" /> -->
    <ProjectReference Include="..\Lib\Lib.csproj" />
  </ItemGroup>
</Project>"#,
        );
        let got: Vec<_> = deps
            .iter()
            .map(|d| (d.name.as_str(), d.version.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("Newtonsoft.Json", Some("13.0.3")),
                ("Serilog", Some("3.1.1")),
                ("Dapper", Some("2.1.35")),
                ("Central.Managed", None),
            ]
        );
        assert_eq!(manifest_language("App.csproj"), Some("csharp"));
        assert_eq!(manifest_language(".csproj"), None);
    }

    #[test]
    fn malformed_csproj_returns_empty_not_panic() {
        assert!(parse_csproj("<PackageReference Include=\"x").is_empty());
        assert!(parse_csproj("<<<>>>").is_empty());
    }

    #[test]
    fn composer_lock_is_not_a_manifest() {
        assert_eq!(manifest_language("composer.lock"), None);
    }

    #[test]
    fn unrecognized_file_name_is_not_parsed() {
        assert_eq!(manifest_language("setup.py"), None);
        assert!(parse_manifest("setup.py", "anything").is_empty());
    }

    #[test]
    fn malformed_manifest_returns_empty_not_panic() {
        assert!(parse_cargo_toml("not [ valid toml").is_empty());
        assert!(parse_package_json("not json").is_empty());
    }
}
