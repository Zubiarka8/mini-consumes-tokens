//! idna (IDNA 2008 / UTS #46 host-name codec) application patterns through
//! the shared Python parser: module functions, the codec class and the
//! error class are ordinary imports, calls and caught types.

use mct_core::RelationKind::{Calls, Imports, References};

use crate::libraries::{count_with_module, evidence, module, parse, relation};

const SOURCE: &str = r#"import idna
from idna import IDNAError, decode, encode


def to_ascii(host: str) -> str:
    try:
        return idna.encode(host, uts46=True).decode("ascii")
    except IDNAError:
        return host


def to_unicode(host: bytes) -> str:
    return decode(host)


def labels(host):
    return [encode(label) for label in host.split(".")]


CODEC = idna.codec.Codec()
"#;

#[test]
fn idna_codec_calls_keep_the_module() {
    let parsed = parse("app/hosts.py", SOURCE);
    for name in ["idna", "IDNAError", "decode", "encode"] {
        relation(&parsed, "hosts", Imports, name);
    }
    // `idna.encode(…)` and the from-imported `encode(…)` both name idna.
    assert_eq!(count_with_module(&parsed, Calls, "encode", "idna"), 2);
    assert_eq!(
        module(&parsed, "to_unicode", Calls, "decode").as_deref(),
        Some("idna")
    );
    // `bytes.decode("ascii")` on the result is a member call, not idna's.
    let decode = evidence(&parsed, "to_ascii", Calls, "decode").expect("member");
    assert!(decode.member && decode.module.is_none());
    assert_eq!(
        module(&parsed, "to_ascii", References, "IDNAError").as_deref(),
        Some("idna")
    );
    // `idna.codec.Codec()` names the last module of the path.
    assert_eq!(
        module(&parsed, "hosts", Calls, "Codec").as_deref(),
        Some("codec")
    );
}
