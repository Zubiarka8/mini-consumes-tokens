import io
import unittest
from unittest import mock

from store.interface.cli import build_parser, main
from store.interface.commands import ALL_COMMANDS


def run(*argv: str) -> tuple[int, str]:
    out = io.StringIO()
    with mock.patch.dict("os.environ", {"STORE_SEED": "1"}, clear=False):
        code = main(list(argv), out)
    return code, out.getvalue()


class CliTests(unittest.TestCase):
    def test_products_lists_the_catalog(self) -> None:
        code, text = run("products")
        self.assertEqual(code, 0)
        self.assertIn("HOM-1001", text)
        self.assertIn("SRV-5001", text)

    def test_demo_order_completes(self) -> None:
        code, text = run("demo-order", "--coupon", "WELCOME10")
        self.assertEqual(code, 0)
        self.assertIn("delivered", text.lower())

    def test_unknown_coupon_returns_error_code(self) -> None:
        code, text = run("demo-order", "--coupon", "BOGUS")
        self.assertEqual(code, 2)
        self.assertIn("error:", text)

    def test_stock_report_text_and_csv(self) -> None:
        _, text = run("report", "stock")
        _, csv_text = run("report", "stock", "--format", "csv")
        self.assertIn("HOM-1001", text)
        self.assertIn(",", csv_text.splitlines()[0])

    def test_unknown_command_exits(self) -> None:
        with self.assertRaises(SystemExit):
            run("nonsense")

    def test_every_command_has_a_parser(self) -> None:
        parser = build_parser([command() for command in ALL_COMMANDS])
        self.assertTrue(parser.format_help())

    def test_command_names_are_unique(self) -> None:
        names = [command.name for command in ALL_COMMANDS]
        self.assertEqual(len(names), len(set(names)))


if __name__ == "__main__":
    unittest.main()
