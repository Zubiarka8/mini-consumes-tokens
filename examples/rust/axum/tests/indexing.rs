//! Indexes a disposable copy of this example with `mct-cli` and checks exact rows.
//!
//! Set `MCT_CLI` to a compatible binary (0.4.0 or later with Rust, HTML and the `call` command); the
//! default is `target/debug/mct-cli` at the repository root. The project is copied to a temporary
//! directory first, so no index is ever written into the checkout. Unsupported cases are asserted as
//! they behave today: a product fix makes them fail and prompts moving them into the supported rows.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A global, a parameter and a local with one name, and a use of the global.
const SCOPE_FIXTURE: &str = "#![allow(non_upper_case_globals, dead_code)]

pub const scope_limit: u32 = 5;

pub fn param_shadows(scope_limit: u32) -> u32 {
    scope_limit + 1
}

pub fn local_shadows() -> u32 {
    let scope_limit = 2;
    scope_limit * 2
}

pub fn global_used() -> u32 {
    scope_limit
}
";

struct Copy(PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli() -> PathBuf {
    let path = std::env::var_os("MCT_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug/mct-cli")
        });
    assert!(
        path.is_file(),
        "mct-cli not found at {}: set MCT_CLI to a compatible binary",
        path.display()
    );
    path
}

/// Copies the project without build output, databases or photos (the photos carry no symbols).
fn copy_project(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let skip = matches!(name.as_str(), "target" | ".mct-index")
            || name.contains(".sqlite")
            || name.ends_with(".jpg");
        if skip {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        if source.is_dir() {
            copy_project(&source, &target);
        } else {
            fs::copy(&source, &target).unwrap();
        }
    }
}

#[test]
fn the_isolated_index_returns_the_expected_rows() {
    let root = std::env::temp_dir().join(format!("axum-indexing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let project = root.join("axum");
    let guard = Copy(root);
    copy_project(Path::new(env!("CARGO_MANIFEST_DIR")), &project);
    // Production code has no lowercase global that a parameter or local shadows (Rust constants are
    // upper case), so the temporary copy gets a minimal fixture. It is never written to the checkout.
    fs::write(project.join("src/scope_fixture.rs"), SCOPE_FIXTURE).unwrap();
    let cli = cli();
    let run = |args: &[&str]| {
        let out = Command::new(&cli)
            .arg("--root")
            .arg(&project)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "mct-cli {args:?} failed");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    let init = run(&["init"]);
    let call = |tool: &str, args: &str| run(&["call", "--tool", tool, "--args", args]);

    let mut missing = Vec::new();
    let mut expect = |what: &str, output: &str, rows: &[&str]| {
        for row in rows {
            if !output.contains(row) {
                missing.push(format!("{what}: no row `{row}` in\n{output}"));
            }
        }
    };

    // Definitions with location, signature and return type.
    expect(
        "function definitions",
        &call("find_symbol", r#"{"name":"find_by_id"}"#),
        &[
            "src/accounts.rs,29,1,rust,function,find_by_id,,,\"pub fn find_by_id(conn: &Connection, id: i64) -> Result<Option<User>, StoreError>\"",
        ],
    );
    expect(
        "long signature is cut by the tool",
        &call("find_symbol", r#"{"name":"adjust"}"#),
        &[
            "src/inventory.rs,5,1,rust,function,adjust,,,\"pub fn adjust( conn: &Connection, product_id: i64, delta: i64, reason: &str, reference: &str, ) -> Result<(), StoreError…\"",
        ],
    );
    expect(
        "method with its owner type",
        &call("find_symbol", r#"{"name":"tx"}"#),
        &[
            "src/db.rs,98,5,rust,method,tx,Db,,\"pub fn tx<T>( &self, f: impl FnOnce(&Connection) -> Result<T, StoreError>, ) -> Result<T, StoreError>\"",
        ],
    );

    // The same name in different scopes: a parameter is a variable owned by its function, and a
    // module, a seed helper and a handler share the name `catalog`.
    expect(
        "parameters named conn",
        &call("find_symbol", r#"{"name":"conn","limit":10}"#),
        &[
            "src/accounts.rs,29,19,rust,variable,conn,find_by_id,,",
            "src/accounts.rs,38,22,rust,variable,conn,find_by_email,,",
        ],
    );
    // A global and the parameter and local that shadow it. The tool gives the global an empty parent
    // and each shadowing name the function that owns it, so the scopes are told apart by the parent and
    // the coordinates. A parameter and a local are both kind `variable` (not told apart by kind, only
    // by column), and a plain use of the global is not a reference row (see the next expectation).
    expect(
        "global constant, shadowing parameter and shadowing local",
        &call("find_symbol", r#"{"name":"scope_limit"}"#),
        &[
            "3 definition(s) of `scope_limit`",
            "src/scope_fixture.rs,3,1,rust,constant,scope_limit,,,pub const scope_limit: u32",
            "src/scope_fixture.rs,5,22,rust,variable,scope_limit,param_shadows,,",
            "src/scope_fixture.rs,10,9,rust,variable,scope_limit,local_shadows,,",
        ],
    );
    expect(
        "uses of the global are not indexed as references (unsupported; intended: a row from global_used)",
        &call("find_references", r#"{"symbol":"scope_limit"}"#),
        &["No reference(s) found for `scope_limit`."],
    );
    // The same case in production code: a struct field and a local variable named `limit`.
    expect(
        "field and local named limit",
        &call("find_symbol", r#"{"name":"limit","limit":20}"#),
        &[
            "src/promotions.rs,16,5,rust,field,limit,CouponRow,,",
            "src/promotions.rs,107,9,rust,variable,limit,create_coupon,,",
        ],
    );
    expect(
        "module, seed function and handler named catalog",
        &call("find_symbol", r#"{"name":"catalog"}"#),
        &[
            "src/catalog.rs,1,1,rust,module,catalog,,,",
            "src/lib.rs,4,1,rust,module,catalog,,,",
            "src/seed.rs,177,1,rust,function,catalog,,,\"fn catalog(conn: &Connection) -> Result<(), StoreError>\"",
            "src/web/shop.rs,49,1,rust,function,catalog,,,\"pub async fn catalog(ctx: Ctx, Query(query): Query<Fields>) -> Response\"",
        ],
    );

    // Calls resolved inside one file and across files.
    let callers = call("find_callers", r#"{"function":"adjust"}"#);
    expect(
        "callers of adjust",
        &callers,
        &[
            "src/inventory.rs,36,5,rust,restock,calls,adjust,1,resolved,declared,1,L5",
            "src/checkout.rs,79,20,rust,place_in,calls,adjust,1,resolved,declared,1,src/inventory.rs:5",
            "src/orders.rs,117,20,rust,cancel,calls,adjust,1,resolved,declared,1,src/inventory.rs:5",
            "src/returns.rs,106,20,rust,approve,calls,adjust,1,resolved,declared,1,src/inventory.rs:5",
            "src/seed.rs,217,28,rust,catalog,calls,adjust,1,resolved,declared,1,src/inventory.rs:5",
        ],
    );
    expect(
        "calls made by place_order",
        &call("find_calls", r#"{"function":"place_order"}"#),
        &[
            "src/checkout.rs,26,8,rust,place_order,calls,tx,1,resolved,declared,1,src/db.rs:98 in Db",
            "src/checkout.rs,26,18,rust,place_order,calls,place_in,1,resolved,declared,1,L29",
        ],
    );
    expect(
        "call inside confirmation.rs",
        &call("find_references", r#"{"symbol":"publish"}"#),
        &["src/confirmation.rs,106,11,rust,deliver_with,calls,publish,1,resolved,declared,1,L55"],
    );

    // Type hierarchy: trait implementations are recorded, the traits themselves are external.
    expect(
        "StoreError implements",
        &call("type_hierarchy", r#"{"symbol":"StoreError"}"#),
        &[
            "1,src/db.rs,32,rust,StoreError,implements,Display,external,",
            "1,src/db.rs,38,rust,StoreError,implements,Error,external,",
            "1,src/db.rs,40,rust,StoreError,implements,From,external,",
            "`StoreError` is extended or implemented by nothing in the index.",
        ],
    );

    // Import edges: `use` inside a handler module, and the crate root (`mod` plus `pub use`
    // re-exports) reaching every module.
    let shop = call("get_dependency_graph", r#"{"module":"src/web/shop.rs"}"#);
    expect(
        "imports of the shop handlers",
        &shop,
        &[
            "src/web/shop.rs,src/catalog.rs,1",
            "src/web/shop.rs,src/db.rs,1",
            "src/web/shop.rs,src/web/mod.rs,1",
            "circular dependencies: 1",
            "src/web/mod.rs -> src/web/shop.rs -> src/web/mod.rs",
        ],
    );
    expect(
        "crate root and re-exports",
        &call("get_dependency_graph", r#"{"module":"src/lib.rs"}"#),
        &[
            "nodes[18]{path,depth}:",
            "src/lib.rs,src/accounts.rs,1",
            "src/lib.rs,src/db.rs,1",
            "src/lib.rs,src/models.rs,1",
            "src/lib.rs,src/web/mod.rs,1",
        ],
    );

    // Template links are unsupported today. The layout parses, but it has no edge to the pages that
    // extend it or to the handlers that render them (intended: one edge per `extends`/`include` and
    // per template name rendered by a handler). Six templates that use Jinja control tags in
    // attribute positions fail the HTML parser and are not indexed.
    expect(
        "layout template has no template edges, only assets",
        &call(
            "get_dependency_graph",
            r#"{"module":"templates/layout.html"}"#,
        ),
        &["edges[0]{from,to,depth}:", "/css/store.css", "/js/store.js"],
    );
    for template in [
        "admin-promotions.html",
        "catalog.html",
        "macros.html",
        "checkout.html",
        "admin-orders.html",
        "membership.html",
    ] {
        expect(
            "template that fails the HTML parser",
            &init,
            &[&format!("templates/{template}")],
        );
    }
    let failures = init.matches("syntax error").count();
    if failures != 6 {
        missing.push(format!(
            "expected 6 template syntax errors, got {failures}\n{init}"
        ));
    }

    drop(guard);
    assert!(missing.is_empty(), "{}", missing.join("\n\n"));
}
