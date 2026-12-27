# cryptography advanced indexing example

A small secret vault built with cryptography 44, next to the basic
[`cryptography`](../cryptography) example:

- `vault/keys.py` derives a key with `Scrypt` and builds a `MultiFernet`
  key ring for rotation.
- `vault/signing.py` signs with `Ed25519PrivateKey`, exports the public key as
  PEM with `serialization`, and verifies with `load_pem_public_key`,
  handling `InvalidSignature`.
- `vault/store.py` encrypts, decrypts with a `ttl`, rotates tokens with
  `MultiFernet.rotate`, and handles `InvalidToken`.
- `vault/encoding.py` holds the pure envelope encoding.

The code follows the cryptography 44.0.0 docs for
[Fernet and MultiFernet](https://cryptography.io/en/44.0.0/fernet/),
[key derivation (Scrypt)](https://cryptography.io/en/44.0.0/hazmat/primitives/key-derivation-functions/#scrypt),
[Ed25519 signing](https://cryptography.io/en/44.0.0/hazmat/primitives/asymmetric/ed25519/)
and [key serialization](https://cryptography.io/en/44.0.0/hazmat/primitives/asymmetric/serialization/).
The cryptography repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/cryptography-advanced/tests
```

The encoding tests run without cryptography installed.

## What the index shows

- `Vault` reaches `new_salt`, `derive_key`, `keyring`, `Signer`, `pack`,
  `b64`, `unpack`, `unb64` and `verify` across modules.
- Negative cases: `Scrypt`, `Fernet`/`MultiFernet`, `encrypt`/`decrypt`,
  `load_pem_public_key`, `public_bytes`, `InvalidToken` and
  `InvalidSignature` are unresolved. `public_key.verify(...)` never links to
  the project's own `verify`.
- Limitation: attributes that hold library objects borrow project methods by
  name. `self.fernet.rotate(...)` is `resolved,name` to `Vault.rotate`, and
  `self.private_key.sign(...)` to `Signer.sign`. A `name` resolution is
  evidence, not proof.
