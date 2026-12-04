//! File-level `Imports` evidence: a relative URI names the module of the
//! file next to the importing one; `package:p/a/b.dart` a `b.dart` under
//! `a`; `dart:x` is external.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Resolution;
use mct_lang_dart::DartParser;

#[test]
fn relative_imports_resolve_across_directories() {
    let index = mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(DartParser),
        3,
        "shop fixture",
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "main.dart", "cart"),
        [(Resolution::Resolved, Some("lib/cart.dart".to_string()))]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "lib/cart.dart", "logger"),
        [(Resolution::Resolved, Some("lib/logger.dart".to_string()))]
    );
}

#[test]
fn package_and_sdk_imports_carry_their_scope() {
    let parsed = mct_corpus::parse_source(
        &DartParser,
        "lib/main.dart",
        "dart",
        "import 'dart:async';\nimport 'package:shop/models/user.dart';\nimport 'package:shop/shop.dart';\n",
    );
    let imports: Vec<_> = parsed
        .relations
        .iter()
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["async", "user", "shop"]);
    let targets = &parsed.relation_targets;
    assert!(targets[0].external);
    assert_eq!(targets[1].module.as_deref(), Some("models"));
    assert_eq!(targets[2].module, None);
}
