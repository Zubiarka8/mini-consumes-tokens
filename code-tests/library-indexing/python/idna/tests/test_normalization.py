import unittest
import idna
from domains.normalization import display_host, normalize_host

class DomainTests(unittest.TestCase):
    def test_round_trip_unicode_domain(self):
        self.assertEqual(normalize_host("bücher.example"), "xn--bcher-kva.example")
        self.assertEqual(display_host("xn--bcher-kva.example"), "bücher.example")
    def test_rejects_invalid_hostname(self):
        with self.assertRaises(idna.IDNAError):
            normalize_host("bad host")
