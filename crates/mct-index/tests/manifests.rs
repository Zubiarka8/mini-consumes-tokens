//! End-to-end test of manifest-based dependency detection through the real
//! `reindex`/`status` pipeline — `crates/mct-index/src/manifests.rs` already
//! has unit tests for each format's parsing; this file only exercises how
//! detected dependencies flow into the database and `IndexStatus`.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-index/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;

use mct_core::LanguageRegistry;
use mct_index::{ExcludeSet, Index};

#[path = "common/unique.rs"]
mod unique;
use unique::uuid_like;

/// No `LanguageParser` needed — manifest detection runs independently of the
/// registry, before any extension/parser lookup.
fn empty_registry() -> LanguageRegistry {
    LanguageRegistry::new()
}

#[test]
fn cargo_toml_dependencies_appear_in_status() {
    let dir = tempdir();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"demo\"\n\n[dependencies]\nthiserror = \"2\"\n",
    )
    .unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let status = index.status().unwrap();
    assert_eq!(status.dependencies.len(), 1);
    let manifest = &status.dependencies[0];
    assert_eq!(manifest.manifest_path, "Cargo.toml");
    assert_eq!(manifest.language, "rust");
    assert!(manifest
        .dependencies
        .iter()
        .any(|d| d.name == "thiserror" && d.version.as_deref() == Some("2")));
}

#[test]
fn composer_json_dependencies_appear_in_status_under_php() {
    let dir = tempdir();
    fs::write(
        dir.join("composer.json"),
        r#"{"require":{"php":"^8.2","laravel/framework":"^12.0"},"require-dev":{"phpunit/phpunit":"^11.5"}}"#,
    )
    .unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let status = index.status().unwrap();
    let [manifest] = status.dependencies.as_slice() else {
        panic!("one manifest expected: {:?}", status.dependencies);
    };
    assert_eq!(manifest.manifest_path, "composer.json");
    assert_eq!(manifest.language, "php");
    let names: Vec<_> = manifest
        .dependencies
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(names, ["laravel/framework", "phpunit/phpunit"]);
}

#[test]
fn csproj_package_references_appear_in_status_under_csharp() {
    let dir = tempdir();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("src/App.csproj"),
        r#"<Project><ItemGroup><PackageReference Include="Serilog" Version="3.1.1" /></ItemGroup></Project>"#,
    )
    .unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let status = index.status().unwrap();
    let [manifest] = status.dependencies.as_slice() else {
        panic!("one manifest expected: {:?}", status.dependencies);
    };
    assert_eq!(manifest.manifest_path, "src/App.csproj");
    assert_eq!(manifest.language, "csharp");
    assert_eq!(manifest.dependencies[0].name, "Serilog");
    assert_eq!(manifest.dependencies[0].version.as_deref(), Some("3.1.1"));
}

#[test]
fn pyproject_toml_dependencies_appear_in_status_under_python() {
    let dir = tempdir();
    fs::write(
        dir.join("pyproject.toml"),
        "[project]\nname = \"demo\"\ndependencies = [\"requests>=2.31\"]\n\n[dependency-groups]\ndev = [\"pytest\", \"requests\"]\n",
    )
    .unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let status = index.status().unwrap();
    let [manifest] = status.dependencies.as_slice() else {
        panic!("one manifest expected: {:?}", status.dependencies);
    };
    assert_eq!(manifest.manifest_path, "pyproject.toml");
    assert_eq!(manifest.language, "python");
    let names: Vec<_> = manifest
        .dependencies
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    // Status lists by name; `requests` is in two sections, listed once.
    assert_eq!(names, ["pytest", "requests"]);
}

#[test]
fn a_crate_in_both_dependencies_and_dev_dependencies_does_not_fail_the_reindex() {
    // A very common Cargo.toml shape (e.g. `tokio` with extra test features
    // under `[dev-dependencies]`). It used to hit the `dependencies` table's
    // UNIQUE(manifest_path, name) and abort the whole reindex — and with it
    // mct-mcp-server's startup.
    let dir = tempdir();
    fs::write(
        dir.join("Cargo.toml"),
        "[dependencies]\ntokio = \"1\"\n\n[dev-dependencies]\ntokio = { version = \"1\", features = [\"io-util\"] }\n",
    )
    .unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let status = index.status().unwrap();
    assert_eq!(
        status.dependencies[0].dependencies.len(),
        1,
        "{:?}",
        status.dependencies
    );
}

#[test]
fn multiple_manifests_are_grouped_separately() {
    let dir = tempdir();
    fs::write(
        dir.join("Cargo.toml"),
        "[dependencies]\nthiserror = \"2\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("package.json"),
        r#"{"dependencies": {"react": "18.3.1"}}"#,
    )
    .unwrap();
    fs::write(dir.join("requirements.txt"), "flask==2.3.0\n").unwrap();
    fs::write(
        dir.join("go.mod"),
        "module example.com/app\n\nrequire github.com/foo/bar v1.0.0\n",
    )
    .unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let status = index.status().unwrap();
    assert_eq!(
        status.dependencies.len(),
        4,
        "one group per manifest file: {:?}",
        status.dependencies
    );

    let languages: Vec<&str> = status
        .dependencies
        .iter()
        .map(|m| m.language.as_str())
        .collect();
    assert!(languages.contains(&"rust"));
    assert!(languages.contains(&"javascript_typescript"));
    assert!(languages.contains(&"python"));
    assert!(languages.contains(&"go"));
}

#[test]
fn removing_a_manifest_removes_its_dependencies_on_reindex() {
    let dir = tempdir();
    let manifest_path = dir.join("package.json");
    fs::write(&manifest_path, r#"{"dependencies": {"react": "18.3.1"}}"#).unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();
    assert_eq!(index.status().unwrap().dependencies.len(), 1);

    fs::remove_file(&manifest_path).unwrap();
    index.reindex(&empty_registry(), false).unwrap();
    assert!(index.status().unwrap().dependencies.is_empty());
}

#[test]
fn editing_a_manifest_updates_dependencies_on_reindex() {
    let dir = tempdir();
    let manifest_path = dir.join("requirements.txt");
    fs::write(&manifest_path, "flask==2.3.0\n").unwrap();

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();
    let first = index.status().unwrap();
    assert_eq!(first.dependencies[0].dependencies.len(), 1);

    fs::write(&manifest_path, "flask==2.3.0\nrequests==2.31.0\n").unwrap();
    index.reindex(&empty_registry(), false).unwrap();
    let second = index.status().unwrap();
    assert_eq!(
        second.dependencies[0].dependencies.len(),
        2,
        "manifests are re-parsed every reindex, not hash-skipped"
    );
}

#[test]
fn jvm_native_and_apple_manifests_appear_in_status_under_their_language() {
    let dir = tempdir();
    let files = [
        (
            "pom.xml",
            "<m:project xmlns:m=\"http://maven.apache.org/POM/4.0.0\"><m:dependencies><m:dependency ><m:groupId>org.slf4j</m:groupId><m:artifactId>slf4j-api</m:artifactId><m:version>2.0.13</m:version></m:dependency></m:dependencies></m:project>",
        ),
        (
            "build.gradle",
            "dependencies { implementation 'com.google.guava:guava:33.2.1-jre' }\n",
        ),
        (
            "app/build.gradle.kts",
            "dependencies {\n    implementation(\n        name = \"ktor-server-core\",\n        version = \"2.3.12\",\n        group = \"io.ktor\",\n    )\n}\n",
        ),
        (
            "gradle/libs.versions.toml",
            "[libraries]\nokio = \"com.squareup.okio:okio:3.9.0\"\n",
        ),
        ("vcpkg.json", r#"{"dependencies": [{"name": "fmt", "version>=": "11.1.0"}], "overrides": [{"name": "fmt", "version": "11.0.2"}]}"#),
        ("conanfile.txt", "[requires]\nzlib/1.3.1\n"),
        (
            "Package.swift",
            "// .package(url: \"https://example.com/ignored.git\", from: \"1.0.0\")\nlet package = Package(dependencies: [.package (url: \"https://github.com/apple/swift-nio.git\", from: \"2.65.0\")])\n",
        ),
        ("Podfile", "pod 'Alamofire', '>= 5.9, < 6.0'\n"),
        ("Cartfile", "github \"ReactiveX/RxSwift\" \"release#6.7\" # pinned\n"),
    ];
    for (path, contents) in files {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&empty_registry(), false).unwrap();

    let found: Vec<(String, String, String, Option<String>)> = index
        .status()
        .unwrap()
        .dependencies
        .into_iter()
        .flat_map(|m| {
            m.dependencies.into_iter().map(move |d| {
                (
                    m.manifest_path.clone(),
                    m.language.clone(),
                    d.name,
                    d.version,
                )
            })
        })
        .collect();
    let expected = [
        ("Cartfile", "swift", "ReactiveX/RxSwift", "release#6.7"),
        ("Package.swift", "swift", "swift-nio", "from 2.65.0"),
        ("Podfile", "swift", "Alamofire", ">= 5.9, < 6.0"),
        (
            "app/build.gradle.kts",
            "kotlin",
            "io.ktor:ktor-server-core",
            "2.3.12",
        ),
        (
            "build.gradle",
            "java",
            "com.google.guava:guava",
            "33.2.1-jre",
        ),
        ("conanfile.txt", "cpp", "zlib", "1.3.1"),
        (
            "gradle/libs.versions.toml",
            "java",
            "com.squareup.okio:okio",
            "3.9.0",
        ),
        ("pom.xml", "java", "org.slf4j:slf4j-api", "2.0.13"),
        ("vcpkg.json", "cpp", "fmt", "11.0.2"),
    ]
    .map(|(path, language, name, version)| {
        (
            path.to_string(),
            language.to_string(),
            name.to_string(),
            Some(version.to_string()),
        )
    });
    assert_eq!(found, expected);
}

/// A fresh temp directory, canonicalized so it matches what `Index::open_in_memory`
/// stores as `root` after its own canonicalization.
fn tempdir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mct-index-manifests-test-{}", uuid_like()));
    fs::create_dir_all(&dir).unwrap();
    dir
}
