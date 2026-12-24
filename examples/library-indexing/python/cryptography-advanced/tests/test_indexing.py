"""Integration test for the advanced cryptography project's indexing."""
import sys
from pathlib import Path
import unittest

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT.parent))
from indexing_test_helper import check_index, index_project  # noqa: E402


class IndexingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.call = staticmethod(index_project(PROJECT))

    def test_the_vault_derives_its_key_in_the_keys_module(self):
        check_index(PROJECT, "find_references", {"symbol": "derive_key"},
                    "vault/store.py,15,20,python,__init__,calls,derive_key,1,resolved,declared,1,vault/keys.py:8",
                    "vault/store.py", "vault/keys.py")

    def test_sealing_and_opening_reach_project_helpers(self):
        seal = self.call("find_calls", {"function": "seal"})
        self.assertIn("vault/store.py,21,16,python,seal,calls,pack,1,resolved,declared,1,vault/encoding.py:6", seal)
        self.assertIn("vault/store.py,21,68,python,seal,calls,b64,1,resolved,declared,1,vault/encoding.py:14", seal)
        opened = self.call("find_calls", {"function": "open"})
        self.assertIn("vault/store.py,26,16,python,open,calls,verify,1,resolved,declared,1,vault/signing.py:20", opened)
        self.assertIn("vault/store.py,26,35,python,open,calls,public_pem,1,resolved,name,1,vault/signing.py:13 in Signer", opened)
        self.assertIn("vault/store.py,16,23,python,__init__,calls,keyring,1,resolved,declared,1,vault/keys.py:17",
                      self.call("find_calls", {"function": "__init__"}))

    def test_cryptography_calls_stay_unresolved(self):
        # Negative cases: Fernet, KDF, key and serialization calls are cryptography's.
        self.assertIn("vault/keys.py,19,12,python,keyring,calls,MultiFernet,1,unresolved,,0,",
                      self.call("find_calls", {"function": "keyring"}))
        self.assertIn("vault/keys.py,9,11,python,derive_key,calls,Scrypt,1,unresolved,,0,",
                      self.call("find_calls", {"function": "derive_key"}))
        opened = self.call("find_calls", {"function": "open"})
        self.assertIn("vault/store.py,29,32,python,open,calls,decrypt,1,unresolved,,0,", opened)
        # `public_key.verify(...)` is the key's method, never the project's `verify`.
        self.assertIn("vault/signing.py,23,20,python,verify,calls,verify,1,unresolved,,0,",
                      self.call("find_calls", {"function": "verify"}))
        self.assertIn("vault/store.py,30,16,python,open,references,InvalidToken,1,unresolved,,0,",
                      self.call("find_references", {"symbol": "InvalidToken"}))

    def test_library_attributes_borrow_project_methods_by_name(self):
        # Limitations: `self.fernet` and `self.private_key` hold library objects,
        # but their `rotate`/`sign` calls match project methods by name only.
        self.assertIn("vault/store.py,35,29,python,rotate,calls,rotate,1,resolved,name,1,L33 in Vault",
                      self.call("find_calls", {"function": "rotate"}))
        self.assertIn("vault/signing.py,11,33,python,sign,calls,sign,1,resolved,name,1,L10 in Signer",
                      self.call("find_calls", {"function": "sign"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "vault"}))
        self.assertIn("circular dependencies: none", self.call("get_dependency_graph", {"module": "main.py"}))


if __name__ == "__main__":
    unittest.main()
