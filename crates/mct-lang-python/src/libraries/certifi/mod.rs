//! certifi (Mozilla's CA bundle as a package) application patterns through
//! the shared Python parser: the bundle is reached through `certifi.where()`
//! and handed to a TLS consumer as a path string.

use mct_core::RelationKind::{Calls, Imports, References};

use crate::libraries::{count_with_module, evidence, has_relation, module, parse, relation};

const SOURCE: &str = r#"import ssl

import certifi
from certifi import where


def tls_context():
    context = ssl.create_default_context(cafile=certifi.where())
    context.load_verify_locations(cafile=where())
    return context


def bundle_text():
    return certifi.contents()
"#;

#[test]
fn certifi_bundle_path_is_a_module_call() {
    let parsed = parse("app/tls.py", SOURCE);
    relation(&parsed, "tls", Imports, "certifi");
    relation(&parsed, "tls", Imports, "where");
    // `certifi.where()` and the from-imported `where()` both name certifi.
    assert_eq!(count_with_module(&parsed, Calls, "where", "certifi"), 2);
    assert_eq!(
        module(&parsed, "bundle_text", Calls, "contents").as_deref(),
        Some("certifi")
    );
    // The stdlib consumer keeps its own module, and the bundle path is a
    // keyword argument value, not a reference to anything.
    assert_eq!(
        module(&parsed, "tls_context", Calls, "create_default_context").as_deref(),
        Some("ssl")
    );
    let verify = evidence(&parsed, "tls_context", Calls, "load_verify_locations").expect("member");
    assert!(verify.member);
    assert!(!has_relation(&parsed, References, "cafile"));
}
