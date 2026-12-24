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

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(root)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn write(root: &Path, path: &str, contents: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn only_untracked_build_output_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    git(&root, &["init", "-q"]);
    write(&root, "tool/package.json", "{}\n");
    write(&root, "tool/dist/cli.js", "function committed() {}\n");
    git(&root, &["add", "tool"]);
    write(
        &root,
        "website/.astro/types.d.ts",
        "declare function astro(): void;\n",
    );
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
    assert!(found("committed"));
    assert!(!found("astro"));

    write(&root, ".mctignore", "!dist/\n");
    run(&root, &["init"]);
    assert!(found("bundled"));
    assert!(!found("swiftpm"));

    write(&root, ".mctignore", "dist/\n");
    run(&root, &["init"]);
    assert!(!found("bundled"));
    assert!(!found("committed"));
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
fn swift_calls_narrow_on_evidence_without_losing_callers_or_references() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write(
        &root,
        "Popover.swift",
        "struct Popover {\n    func redeem() {}\n    func retry(id: Int) {}\n    func tap() {\n        redeem()\n        Connector.redeem()\n        retry(id: 1)\n    }\n    func other(host: Host, redeem: () -> Void) {\n        host.redeem()\n        redeem()\n    }\n}\n",
    );
    write(
        &root,
        "Retry.swift",
        "extension Popover {\n    func retry(id: String) {}\n}\n",
    );
    write(
        &root,
        "Connector.swift",
        "enum Real {\n    static func redeem() {}\n}\ntypealias Connector = Real\n",
    );
    write(
        &root,
        "Host.swift",
        "struct Host {\n    func redeem() {}\n}\n",
    );
    run(&root, &["init"]);
    for (tool, args) in [
        ("find_callers", r#"{"function":"redeem"}"#),
        ("find_references", r#"{"symbol":"redeem"}"#),
    ] {
        let out = call(&root, tool, args);
        let row = |line: u32| {
            let at = format!("Popover.swift,{line},");
            out.lines()
                .find(|l| l.trim_start().starts_with(&at))
                .unwrap_or_else(|| panic!("no {tool} row {at} in {out}"))
        };
        assert!(row(5).contains(",resolved,"), "{out}");
        // Alias, variable receiver and shadowed name keep every candidate
        // (the last two also see the parameter of that name).
        for (line, candidates) in [(6, 3), (10, 4), (11, 4)] {
            let expected = format!(",ambiguous,candidates,{candidates},");
            assert!(row(line).contains(&expected), "{out}");
        }
    }
    // An overload in an extension elsewhere remains a candidate.
    let out = call(&root, "find_callers", r#"{"function":"retry"}"#);
    assert!(out.contains(",ambiguous,candidates,2,"), "{out}");
}
