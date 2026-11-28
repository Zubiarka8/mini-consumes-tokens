//! cryptography (Fernet recipes and the `hazmat` primitives) application
//! patterns through the shared Python parser: imported classes, caught
//! errors, and module-or-class receivers that carry no module claim.

use mct_core::RelationKind::{Calls, Imports, References};

use crate::libraries::{evidence, module, parse, relation};

const SOURCE: &str = r#"from cryptography.exceptions import InvalidSignature
from cryptography.fernet import Fernet, InvalidToken
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.kdf.pbkdf2 import PBKDF2HMAC


class Vault:
    def __init__(self, key: bytes):
        self.fernet = Fernet(key)

    def seal(self, data: bytes) -> bytes:
        return self.fernet.encrypt(data)

    def open(self, token: bytes):
        try:
            return self.fernet.decrypt(token)
        except InvalidToken:
            return None


def derive_key(password: bytes, salt: bytes) -> bytes:
    kdf = PBKDF2HMAC(algorithm=hashes.SHA256(), length=32, salt=salt, iterations=600_000)
    return kdf.derive(password)


def sign(message: bytes):
    private_key = ec.generate_private_key(ec.SECP256R1())
    signature = private_key.sign(message, ec.ECDSA(hashes.SHA256()))
    pem = private_key.public_key().public_bytes(
        serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo
    )
    return signature, pem


def verify(public_key, signature, message):
    try:
        public_key.verify(signature, message, ec.ECDSA(hashes.SHA256()))
    except InvalidSignature:
        return False
    return True
"#;

#[test]
fn cryptography_recipes_and_hazmat_calls_are_indexed() {
    let parsed = parse("app/vault.py", SOURCE);
    // Classes imported from their submodule keep it.
    assert_eq!(
        module(&parsed, "__init__", Calls, "Fernet").as_deref(),
        Some("fernet")
    );
    assert_eq!(
        module(&parsed, "derive_key", Calls, "PBKDF2HMAC").as_deref(),
        Some("pbkdf2")
    );
    // Caught errors are references.
    assert_eq!(
        module(&parsed, "open", References, "InvalidToken").as_deref(),
        Some("fernet")
    );
    assert_eq!(
        module(&parsed, "verify", References, "InvalidSignature").as_deref(),
        Some("exceptions")
    );
    // `from …primitives import hashes` may bind a module or a class, so
    // `hashes.SHA256()` and `ec.generate_private_key()` carry no module
    // claim; the call is still recorded.
    for (from, to) in [
        ("derive_key", "SHA256"),
        ("sign", "generate_private_key"),
        ("sign", "SECP256R1"),
        ("sign", "ECDSA"),
        ("verify", "ECDSA"),
    ] {
        relation(&parsed, from, Calls, to);
        assert_eq!(module(&parsed, from, Calls, to), None, "{from} -> {to}");
    }
    for name in ["hashes", "serialization", "ec"] {
        relation(&parsed, "vault", Imports, name);
    }
    // Key objects are untyped values: member calls.
    for (from, to) in [
        ("derive_key", "derive"),
        ("sign", "public_bytes"),
        ("verify", "verify"),
    ] {
        assert!(
            evidence(&parsed, from, Calls, to).is_some_and(|t| t.member),
            "{from} -> {to}"
        );
    }
}
