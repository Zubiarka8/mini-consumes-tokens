"""Index a disposable copy of the storefront with mct-cli and check exact results.

Set MCT_CLI to the binary (default: target/debug/mct-cli at the repository root).
Unsupported cases are listed in KnownGapTests and asserted as they behave today, so a
product fix makes the test fail and prompts moving the case into the supported set.
The generic fixture assertions stay in test_indexing.py.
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
        ignore=shutil.ignore_patterns(".mct-index", "__pycache__", "*.sqlite3", ".venv", "*.jpg"),
    )
    subprocess.run(
        [str(CLI), "--root", str(ROOT), "init"], check=True, capture_output=True, text=True
    )


def tearDownModule() -> None:
    _tmp.cleanup()


def run(*args: str) -> str:
    return subprocess.run(
        [str(CLI), "--root", str(ROOT), *args], check=True, capture_output=True, text=True
    ).stdout


def call(tool: str, **arguments) -> str:
    return run("call", "--tool", tool, "--args", json.dumps(arguments))


class SymbolTests(unittest.TestCase):
    def test_function_definition_defaults_and_return_annotation(self) -> None:
        self.assertIn(
            'store/services/pricing.py,63,1,python,function,price_quote,,,"def price_quote( db, '
            "subtotal: int, user_id: int | None, coupon=None, shipping_fee: int = SHIPPING_FEE ) "
            '-> Quote"',
            call("find_symbol", name="price_quote"),
        )
        self.assertIn(
            'store/services/returns.py,75,1,python,function,approve_return,,,"def approve_return(db, '
            'request_id: int, gateway=None) -> int"',
            call("find_symbol", name="approve_return"),
        )

    def test_route_function_and_blueprint_variable(self) -> None:
        self.assertIn(
            "store/views/catalog.py,65,1,python,function,toggle_favorite,,,def toggle_favorite(product_id)",
            call("find_symbol", name="toggle_favorite"),
        )
        self.assertIn(
            "store/views/catalog.py,10,1,python,variable,products,,,products",
            call("find_symbol", name="products"),
        )

    def test_module_global_and_shadowing_parameters_have_their_own_scopes(self) -> None:
        output = call("find_symbol", name="gateway")
        for row in (
            "store/services/payments.py,20,1,python,variable,gateway,,,gateway",
            "store/services/checkout.py,31,5,python,variable,gateway,place_order,,",
            "store/services/returns.py,75,41,python,variable,gateway,approve_return,,",
            "store/services/shipping.py,60,37,python,variable,gateway,cancel_order,,",
        ):
            self.assertIn(row, output)

    def test_methods_with_the_same_name_in_a_class_family(self) -> None:
        output = call("find_symbol", name="quantities")
        for parent, line in (("Cart", 9), ("GuestCart", 26), ("UserCart", 45)):
            self.assertIn(
                f"store/services/cart.py,{line},5,python,method,quantities,{parent},,"
                '"def quantities(self) -> dict[int, int]"',
                output,
            )


class RelationTests(unittest.TestCase):
    def test_callers_resolve_across_files_through_the_reexport_module(self) -> None:
        output = call("find_callers", function="place_order")
        for row in (
            "store/seed.py,199,19,python,seed_sample_order,calls,place_order,1,resolved,declared,1,"
            "store/services/checkout.py:24",
            "store/views/orders.py,54,23,python,submit_checkout,calls,place_order,1,resolved,declared,1,"
            "store/services/checkout.py:24",
        ):
            self.assertIn(row, output)

    def test_calls_resolve_within_a_file_and_across_files(self) -> None:
        output = call("find_calls", function="product_list")
        self.assertIn(
            "store/views/catalog.py,22,12,python,product_list,calls,search_products,1,resolved,declared,1,"
            "store/services/products.py:22",
            output,
        )
        self.assertIn(
            "store/views/catalog.py,31,12,python,product_list,calls,current_user,1,resolved,declared,1,"
            "store/web.py:13",
            output,
        )
        self.assertIn(
            "store/views/cart.py,52,16,python,failed,calls,detail_page,1,resolved,declared,1,store/views/catalog.py:47",
            call("find_references", symbol="detail_page"),
        )

    def test_class_hierarchy(self) -> None:
        cart = call("type_hierarchy", symbol="Cart")
        self.assertIn("1,store/services/cart.py,22,python,GuestCart,extends,Cart,resolved,L8", cart)
        self.assertIn("1,store/services/cart.py,41,python,UserCart,extends,Cart,resolved,L8", cart)
        errors = call("type_hierarchy", symbol="StoreError")
        self.assertIn("1,store/errors.py,1,python,StoreError,extends,Exception,external,", errors)
        for name, line in (("OutOfStock", 13), ("PaymentDeclined", 22), ("InvalidTransition", 29)):
            self.assertIn(
                f"1,store/errors.py,{line},python,{name},extends,StoreError,resolved,L1", errors
            )

    def test_imports_blueprints_and_reexport_module_graph(self) -> None:
        services = call("get_dependency_graph", module="store/services/__init__.py")
        for target in (
            "accounts",
            "cart",
            "checkout",
            "favorites",
            "pricing",
            "products",
            "returns",
            "shipping",
        ):
            self.assertIn(f"store/services/__init__.py,store/services/{target}.py,1", services)
        views = call("get_dependency_graph", module="store/views/__init__.py")
        for target in ("accounts", "admin", "cart", "catalog", "membership", "orders"):
            self.assertIn(f"store/views/__init__.py,store/views/{target}.py,1", views)
        self.assertIn(
            "store/views/__init__.py,8,15,python,__init__,references,products,1,resolved,declared,1,"
            "store/views/catalog.py:10",
            call("find_references", symbol="products"),
        )
        self.assertIn("wsgi.py,app.py,1", call("get_dependency_graph", module="wsgi.py"))


class KnownGapTests(unittest.TestCase):
    """Current behavior of unsupported cases; the intended result is in each docstring."""

    def test_flask_framework_calls_are_unresolved(self) -> None:
        """Intended: Flask() and app.register_blueprint() resolve to Flask's own definitions."""
        output = call("find_calls", function="create_app")
        self.assertIn("app.py,12,11,python,create_app,calls,Flask,1,unresolved,,0,", output)
        self.assertIn(
            "app.py,18,13,python,create_app,calls,register_blueprint,1,unresolved,,0,", output
        )

    def test_module_attribute_call_is_ambiguous(self) -> None:
        """Intended: cli.register(app) resolves to store/cli.py:38, not to the register view."""
        self.assertIn(
            "app.py,19,9,python,create_app,calls,register,1,ambiguous,candidates,2,"
            '"store/cli.py:38, store/views/accounts.py:25"',
            call("find_calls", function="create_app"),
        )

    def test_url_for_links_are_unresolved(self) -> None:
        """Intended: url_for('accounts.login') links a view or template to accounts.login."""
        self.assertIn(
            "store/views/accounts.py,47,21,python,register,calls,url_for,1,unresolved,,0,",
            call("find_references", symbol="url_for"),
        )

    def test_views_have_no_template_edges(self) -> None:
        """Intended: store/views/catalog.py depends on store/templates/products/list.html."""
        self.assertNotIn(
            "templates/products/list.html",
            call("get_dependency_graph", module="store/views/catalog.py"),
        )

    def test_jinja_templates_expose_one_module_symbol_and_some_fail_to_parse(self) -> None:
        """Intended: Jinja blocks, includes and url_for links in templates are indexed."""
        self.assertIn(
            "module,login,1,17,", call("list_symbols", path="store/templates/accounts/login.html")
        )
        status = run("status")
        for template in (
            "products/list.html",
            "products/detail.html",
            "_forms.html",
            "admin/dashboard.html",
            "orders/return_form.html",
            "orders/checkout.html",
        ):
            self.assertIn(f"store/templates/{template}", status)
        self.assertIn("file(s) failed to parse", status)


if __name__ == "__main__":
    unittest.main()
