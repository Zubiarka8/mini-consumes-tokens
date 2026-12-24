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

/// The `find_callers` and `find_references` rows of `function`.
fn links(root: &Path, function: &str) -> [String; 2] {
    [
        call(
            root,
            "find_callers",
            &format!("{{\"function\":\"{function}\"}}"),
        ),
        call(
            root,
            "find_references",
            &format!("{{\"symbol\":\"{function}\"}}"),
        ),
    ]
}

/// Every case is valid Swift where `swiftc` selects the overload that is not
/// the caller's own method, which no single file shows.
#[test]
fn swift_overloads_stay_ambiguous_with_every_candidate() {
    let own = "func redeem(value: Int) {}\n    func tap() { self.redeem(value: \"text\") }";
    let parent = "class Parent { func redeem(value: String) {} }\n";
    let child = format!("class Child: Parent {{\n    {own}\n}}\n");
    let kind = format!("struct Kind {{\n    {own}\n}}\n");
    let proto = "protocol Redeeming {}\nextension Redeeming { func redeem(value: String) {} }\n";
    let cases: [&[(&str, String)]; 5] = [
        &[("One.swift", format!("{parent}{child}"))],
        &[("Parent.swift", parent.into()), ("Child.swift", child.clone())],
        // Protocol default, the conformance declared in another file.
        &[
            ("Kind.swift", kind.clone()),
            ("Redeeming.swift", format!("{proto}extension Kind: Redeeming {{}}\n")),
        ],
        // Overload added by an extension elsewhere.
        &[
            ("Kind.swift", kind.clone()),
            ("More.swift", "extension Kind { func redeem(value: String) {} }\n".into()),
        ],
        // Static and instance methods of one name.
        &[(
            "Both.swift",
            "struct Both {\n    static func redeem() {}\n    func redeem() {}\n    func tap() { Self.redeem() }\n}\n"
                .into(),
        )],
    ];
    for files in cases {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for (path, contents) in files {
            write(&root, path, contents);
        }
        run(&root, &["init"]);
        for out in links(&root, "redeem") {
            assert!(out.contains(",ambiguous,candidates,2,"), "{files:?}\n{out}");
            assert!(!out.contains(",resolved,"), "{files:?}\n{out}");
        }
    }
}

#[test]
fn a_swift_call_to_the_only_definition_of_a_name_resolves() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write(
        &root,
        "Kind.swift",
        "struct Kind {\n    func only() {}\n}\n",
    );
    write(&root, "Use.swift", "func use(k: Kind) { k.only() }\n");
    run(&root, &["init"]);
    for out in links(&root, "only") {
        assert!(out.contains(",resolved,name,1,"), "{out}");
    }
}

/// Valid Swift with an SDK module outside the index: the call reaches the
/// inherited `ExternalParent.redeem`. Dropping the inaccessible private
/// homonym would leave one unrelated candidate, which would read as resolved.
#[test]
fn an_external_inherited_target_leaves_swift_homonyms_ambiguous() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    write(
        &root,
        "Use.swift",
        "import SDK\nclass Child: ExternalParent { func tap() { self.redeem() } }\n",
    );
    write(&root, "Other.swift", "class Other { func redeem() {} }\n");
    write(
        &root,
        "Hidden.swift",
        "class Hidden {\n    private func redeem() {}\n    func run() { redeem() }\n}\n",
    );
    run(&root, &["init"]);
    for out in links(&root, "redeem") {
        for at in ["Use.swift,2,", "Hidden.swift,3,"] {
            let row = out
                .lines()
                .find(|l| l.trim_start().starts_with(at))
                .unwrap_or_else(|| panic!("no row {at} in {out}"));
            assert!(row.contains(",ambiguous,candidates,2,"), "{out}");
        }
        assert!(!out.contains(",resolved,"), "{out}");
    }
}
