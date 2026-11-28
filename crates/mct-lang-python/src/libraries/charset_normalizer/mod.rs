//! charset-normalizer (`charset_normalizer`, encoding detection) application
//! patterns through the shared Python parser: detection entry points are
//! calls with the package module, and the match API is untyped member calls.

use mct_core::RelationKind::{Calls, Imports};

use crate::libraries::{evidence, module, parse, relation};

const SOURCE: &str = r#"from charset_normalizer import from_bytes, from_path, is_binary


def decode_upload(payload: bytes) -> str:
    best = from_bytes(payload).best()
    if best is None:
        return payload.decode("utf-8", errors="replace")
    return str(best)


def detect_file(path):
    match = from_path(path).best()
    return match.encoding if match else None


def skip_binary(path):
    return is_binary(path)
"#;

#[test]
fn charset_normalizer_detection_calls_keep_the_module() {
    let parsed = parse("app/uploads.py", SOURCE);
    for (from, to) in [
        ("decode_upload", "from_bytes"),
        ("detect_file", "from_path"),
        ("skip_binary", "is_binary"),
    ] {
        relation(&parsed, "uploads", Imports, to);
        assert_eq!(
            module(&parsed, from, Calls, to).as_deref(),
            Some("charset_normalizer")
        );
    }
    // `.best()` on the match list is a member call with no type claim.
    for from in ["decode_upload", "detect_file"] {
        let best = evidence(&parsed, from, Calls, "best").expect("member");
        assert!(best.member && best.module.is_none(), "{from}");
    }
}
