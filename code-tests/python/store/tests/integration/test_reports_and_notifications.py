import asyncio
import io
import tempfile
import unittest
from pathlib import Path

from store.notifications.channels import ConsoleChannel, FileChannel, Notification
from store.reporting.tables import CsvFormatter, ReportTable, TextFormatter, formatter_for
from tests.support import StoreTestCase


class ReportTests(StoreTestCase):
    def test_sales_report_reflects_orders(self) -> None:
        self.deliver(self.place_order(("HOM-1001", 2)))
        table = self.app.sales_report.by_product()
        self.assertTrue(any("HOM-1001" in row for row in table.rows))

    def test_revenue_is_positive_after_a_sale(self) -> None:
        self.place_order(("HOM-1001", 1))
        self.assertGreater(self.app.sales_report.revenue().amount, 0)

    def test_stock_report_covers_physical_products(self) -> None:
        table = self.app.inventory_report.stock_levels()
        self.assertGreaterEqual(len(table.rows), 3)

    def test_formatters(self) -> None:
        table = ReportTable(title="Demo", headers=["a", "b"], rows=[["1", "x,y"]])
        self.assertIn("Demo", TextFormatter().format(table))
        csv_text = CsvFormatter().format(table)
        self.assertEqual(csv_text.splitlines()[0], "a,b")
        self.assertIn('"x,y"', csv_text)

    def test_formatter_lookup(self) -> None:
        self.assertIsInstance(formatter_for("csv"), CsvFormatter)
        with self.assertRaises(Exception):
            formatter_for("pdf")


class ChannelTests(unittest.TestCase):
    def notification(self) -> Notification:
        return Notification(recipient="ana@example.com", subject="Hello", body="Body text")

    def test_console_channel_writes_to_stream(self) -> None:
        stream = io.StringIO()
        ConsoleChannel(stream).send(self.notification())
        self.assertIn("Hello", stream.getvalue())

    def test_file_channel_appends(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            channel = FileChannel(Path(folder) / "out.log")
            channel.send(self.notification())
            channel.send(self.notification())
            self.assertEqual(channel.read_all().count("Hello"), 2)

    def test_async_send(self) -> None:
        stream = io.StringIO()
        asyncio.run(ConsoleChannel(stream).send_async(self.notification()))
        self.assertIn("Body text", stream.getvalue())


if __name__ == "__main__":
    unittest.main()
