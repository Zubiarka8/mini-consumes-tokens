import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from tlscheck.bundle import BEGIN, count_certificates, pick_cafile  # noqa: E402


class BundleTests(unittest.TestCase):
    def test_certificates_are_counted_by_header(self):
        self.assertEqual(count_certificates(f"{BEGIN}\nA\n{BEGIN}\nB\n"), 2)

    def test_environment_overrides_the_bundle(self):
        self.assertEqual(pick_cafile({"SSL_CERT_FILE": "/etc/ca.pem"}, "/b.pem"), "/etc/ca.pem")
        self.assertEqual(pick_cafile({}, "/b.pem"), "/b.pem")


if __name__ == "__main__":
    unittest.main()
