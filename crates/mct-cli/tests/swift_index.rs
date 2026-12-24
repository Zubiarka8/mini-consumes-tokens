//! Swift indexing through the real CLI: build output, stale language
//! diagnostics and call resolution.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(root: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_mct-cli"))
        .arg("--root")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn call(root: &Path, tool: &str, args: &str) -> String {
    run(root, &["call", "--tool", tool, "--args", args])
}

fn write(root: &Path, path: &str, contents: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn build_output_is_not_indexed_and_dist_can_be_re_included() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write(&root, ".build/debug/Gen.swift", "func swiftpm() {}\n");
    write(&root, "website/package.json", "{}\n");
    write(&root, "website/dist/app.js", "function bundled() {}\n");
    write(&root, "lib/dist/Source.swift", "func handwritten() {}\n");
    run(&root, &["init"]);
    let found = |name: &str| {
        let args = format!("{{\"name\":\"{name}\"}}");
        call(&root, "find_symbol", &args).contains("definition(s)")
    };
    assert!(!found("swiftpm"));
    assert!(!found("bundled"));
    assert!(found("handwritten"));

    write(&root, ".mctignore", "!dist/\n");
    run(&root, &["init"]);
    assert!(found("bundled"));
    assert!(!found("swiftpm"));
}

#[test]
fn a_parser_added_later_clears_the_unsupported_language_issue() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write(&root, "Broken.swift", "func f( {\n");
    write(&root, "lib.rb", "def f; end\n");
    {
        let mut index = mct_index::Index::open(
            &root,
            &root.join(".mct-index/index.sqlite3"),
            mct_index::ExcludeSet::for_project(&root),
        )
        .unwrap();
        let without_parsers = mct_core::LanguageRegistry::new();
        index.reindex(&without_parsers, false).unwrap();
        let status = index.status().unwrap();
        assert!(status.unsupported_languages.contains(&"swift".to_string()));
    }
    run(&root, &["init"]);
    let status = run(&root, &["status"]);
    assert!(!status.contains("not yet supported: swift"), "{status}");
    assert!(status.contains("Broken.swift"), "{status}");
}

#[test]
fn swift_calls_resolve_only_on_explicit_receiver_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write(
        &root,
        "Connector.swift",
        "enum Connector {\n    static func redeem() {}\n}\n",
    );
    write(
        &root,
        "Popover.swift",
        "struct Popover {\n    func redeem() {}\n    func tap() {\n        redeem()\n        Connector.redeem()\n    }\n    func other(host: Host) {\n        host.redeem()\n    }\n}\n",
    );
    write(
        &root,
        "Host.swift",
        "struct Host {\n    func redeem() {}\n}\n",
    );
    run(&root, &["init"]);
    let out = call(&root, "find_callers", r#"{"function":"redeem"}"#);
    let row = |line: &str| {
        out.lines()
            .find(|l| l.trim_start().starts_with(line))
            .unwrap_or_else(|| panic!("no caller at {line} in {out}"))
    };
    assert!(!row("Popover.swift,4,").contains("ambiguous"), "{out}");
    assert!(!row("Popover.swift,5,").contains("ambiguous"), "{out}");
    assert!(row("Popover.swift,8,").contains("ambiguous"), "{out}");
}
