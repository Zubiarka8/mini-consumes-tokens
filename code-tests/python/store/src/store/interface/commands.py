"""Command objects behind the command-line interface."""

from __future__ import annotations

import argparse
from abc import ABC, abstractmethod
from typing import TextIO

from store.application import StoreApplication
from store.catalog.services.search_service import ProductFilter, SortOrder
from store.common.money import Money
from store.interface.output import order_summary, product_rows, write_line
from store.orders.checkout import CheckoutRequest
from store.reporting.tables import formatter_for


class Command(ABC):
    """One CLI sub-command; ``name`` is what the user types."""

    name: str = "abstract"
    help: str = ""

    def configure(self, parser: argparse.ArgumentParser) -> None:
        """Add the command's arguments; the default adds none."""

    @abstractmethod
    def run(self, app: StoreApplication, args: argparse.Namespace, out: TextIO) -> int:
        """Execute the command and return a process exit code."""


class ListProductsCommand(Command):
    name = "products"
    help = "List or search the catalog"

    def configure(self, parser: argparse.ArgumentParser) -> None:
        parser.add_argument("--text", default=None)
        parser.add_argument("--sort", choices=[order.value for order in SortOrder], default="name")

    def run(self, app: StoreApplication, args: argparse.Namespace, out: TextIO) -> int:
        order = SortOrder(args.sort)
        found = app.search.search(ProductFilter(text=args.text), order)
        write_line(out, product_rows(found))
        return 0


class DemoOrderCommand(Command):
    name = "demo-order"
    help = "Place, ship and deliver an order for the sample customer"

    def configure(self, parser: argparse.ArgumentParser) -> None:
        parser.add_argument("--coupon", default=None)
        parser.add_argument("--payment", choices=["card", "balance"], default="card")

    def run(self, app: StoreApplication, args: argparse.Namespace, out: TextIO) -> int:
        customer = app.customers.search_by_name("Ana")[0]
        cart = app.carts.get_or_create(customer.id)
        lamp = app.catalog.get_by_sku("HOM-1001")
        book = app.catalog.get_by_sku("BOK-3001")
        assert lamp is not None and book is not None
        app.carts.add_item(cart.id, lamp.id, 2)
        app.carts.add_item(cart.id, book.id, 1)
        if args.coupon:
            app.carts.apply_coupon(cart.id, args.coupon)
        details = {"card_number": "4242424242424242"}
        order = app.checkout.checkout(CheckoutRequest(cart.id, args.payment,
                                                      payment_details=details))
        app.orders.pack(order.id)
        app.orders.ship(order.id)
        order = app.orders.deliver(order.id)
        write_line(out, order_summary(order))
        return 0


class ReportCommand(Command):
    name = "report"
    help = "Print a sales, inventory or customer report"

    def configure(self, parser: argparse.ArgumentParser) -> None:
        parser.add_argument("kind", choices=["sales", "stock", "customers"])
        parser.add_argument("--format", choices=["text", "csv"], default="text")

    def run(self, app: StoreApplication, args: argparse.Namespace, out: TextIO) -> int:
        tables = {
            "sales": app.sales_report.by_product,
            "stock": app.inventory_report.stock_levels,
            "customers": app.customer_report.top_customers,
        }
        out.write(formatter_for(args.format).format(tables[args.kind]()))
        return 0


class BalanceCommand(Command):
    name = "deposit"
    help = "Add funds to a customer account"

    def configure(self, parser: argparse.ArgumentParser) -> None:
        parser.add_argument("email")
        parser.add_argument("amount")

    def run(self, app: StoreApplication, args: argparse.Namespace, out: TextIO) -> int:
        found = app.customers.search_by_name(args.email.split("@")[0])
        if not found:
            write_line(out, f"no customer matches {args.email}")
            return 1
        balance = app.customers.deposit(found[0].id, Money.of(args.amount))
        write_line(out, f"new balance: {balance}")
        return 0


ALL_COMMANDS: tuple[type[Command], ...] = (
    ListProductsCommand, DemoOrderCommand, ReportCommand, BalanceCommand,
)
