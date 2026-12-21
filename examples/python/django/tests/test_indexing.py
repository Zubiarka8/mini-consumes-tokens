"""Index a disposable copy of this project with mct-cli and check exact results.

Set MCT_CLI to the binary (default: target/debug/mct-cli at the repository root).
Unsupported cases are listed in KNOWN_GAPS and asserted as they behave today, so a
product fix makes the test fail and prompts moving the case into the supported set.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]
CLI = Path(os.environ.get("MCT_CLI", PROJECT.parents[2] / "target/debug/mct-cli")).resolve()


def setUpModule() -> None:
    global ROOT, _tmp
    _tmp = tempfile.TemporaryDirectory()
    ROOT = Path(_tmp.name) / "storefront"
    shutil.copytree(
        PROJECT,
        ROOT,
        ignore=shutil.ignore_patterns(".mct-index", "__pycache__", "*.sqlite3", ".venv"),
    )
    subprocess.run(
        [str(CLI), "--root", str(ROOT), "init"], check=True, capture_output=True, text=True
    )


def tearDownModule() -> None:
    _tmp.cleanup()


def call(tool: str, **arguments) -> str:
    return subprocess.run(
        [str(CLI), "--root", str(ROOT), "call", "--tool", tool, "--args", json.dumps(arguments)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout


class SymbolTests(unittest.TestCase):
    def test_function_definition_signature_and_location(self) -> None:
        self.assertIn(
            'orders/checkout.py,62,1,python,function,place_order,,,"def place_order( user, cart: Cart, '
            "checkout: CheckoutRequest, gateway: SimulatedGateway | None = None ) -> tuple[Order, ",
            call("find_symbol", name="place_order"),
        )

    def test_defaults_and_return_annotation(self) -> None:
        self.assertIn(
            'promotions/rules.py,79,1,python,function,price_quote,,,"def price_quote( subtotal: Decimal, user, '
            'coupon: Coupon | None = None, shipping_fee: Decimal = SHIPPING_FEE ) -> Quote"',
            call("find_symbol", name="price_quote"),
        )

    def test_global_and_shadowing_parameters_have_their_own_scopes(self) -> None:
        output = call("find_symbol", name="gateway")
        self.assertIn("orders/payments.py,49,1,python,variable,gateway,,,gateway", output)
        for location in (
            "checkout.py,63,50",
            "checkout.py,83,50",
            "checkout.py,131,32",
            "returns.py,95,36",
        ):
            self.assertIn(f"orders/{location},python,variable,gateway,", output)
        self.assertIn("orders/checkout.py,63,50,python,variable,gateway,place_order,,", output)

    def test_method_and_same_named_fields(self) -> None:
        output = call("find_symbol", name="is_active")
        self.assertIn(
            "promotions/models.py,35,5,python,method,is_active,Membership,,"
            '"def is_active(self, at: datetime | None = None) -> bool"',
            output,
        )
        self.assertIn("products/models.py,35,5,python,field,is_active,Product,,is_active", output)

    def test_dataclass_fields_and_locals(self) -> None:
        output = call("list_symbols", path="orders/checkout.py")
        for row in (
            "class,CheckoutRequest,50,54,",
            "field,idempotency_key,53,53,",
            "function,order_number,57,59,",
            "variable,digest,58,58,",
        ):
            self.assertIn(row, output)


class RelationTests(unittest.TestCase):
    def test_calls_resolve_within_a_file(self) -> None:
        output = call("find_calls", function="place_order")
        self.assertIn(
            "orders/checkout.py,74,21,python,place_order,calls,_create_paid_order,1,resolved,declared,1,L82",
            output,
        )

    def test_cross_file_callers_resolve_through_imports(self) -> None:
        output = call("find_callers", function="price_quote")
        for caller in (
            "orders/checkout.py,92,13,python,_create_paid_order",
            "orders/views.py,58,39,python,cart_detail",
        ):
            self.assertIn(
                f"{caller},calls,price_quote,1,resolved,declared,1,promotions/rules.py:79", output
            )

    def test_class_hierarchy(self) -> None:
        self.assertIn(
            "1,products/models.py,20,python,ProductQuerySet,extends,QuerySet,unresolved,",
            call("type_hierarchy", symbol="ProductQuerySet"),
        )

    def test_imports_and_reexport_module_graph(self) -> None:
        views = call("get_dependency_graph", module="orders/views.py")
        self.assertIn("orders/views.py,orders/workflows.py,1", views)
        self.assertIn("orders/views.py,accounts/permissions.py,1", views)
        workflows = call("get_dependency_graph", module="orders/workflows.py")
        for target in ("cart", "checkout", "returns", "shipping"):
            self.assertIn(f"orders/workflows.py,orders/{target}.py,1", workflows)


class KnownGapTests(unittest.TestCase):
    """Current behavior of unsupported cases; the intended result is in each docstring."""

    def test_reexported_function_callers_stay_unresolved(self) -> None:
        """Intended: views.checkout -> place_order resolves to orders/checkout.py:62 via orders/workflows.py."""
        self.assertIn(
            "orders/views.py,127,34,python,checkout,calls,place_order,1,unresolved,,0,",
            call("find_callers", function="place_order"),
        )

    def test_reexports_are_not_symbols(self) -> None:
        """Intended: orders/workflows.py lists place_order and friends as re-exported names."""
        output = call("list_symbols", path="orders/workflows.py")
        self.assertIn("variable,__all__,31,31,", output)
        self.assertNotIn("place_order", output)

    def test_views_have_no_template_edges(self) -> None:
        """Intended: products/views.py depends on products/templates/products/list.html."""
        self.assertNotIn(
            "templates/products/list.html", call("get_dependency_graph", module="products/views.py")
        )

    def test_django_save_receiver_is_guessed(self) -> None:
        """Intended: CartItem.save() in merge_carts is Django's Model.save, not promotions Coupon.save."""
        self.assertIn(
            "orders/cart.py,85,18,python,merge_carts,calls,save,1,ambiguous,receiver,1,"
            "promotions/models.py:64 in Coupon",
            call("find_calls", function="merge_carts"),
        )


if __name__ == "__main__":
    unittest.main()
