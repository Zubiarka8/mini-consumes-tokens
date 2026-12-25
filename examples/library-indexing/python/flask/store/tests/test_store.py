"""Functional tests through Flask's test client against a temporary SQLite database."""

import os
import sqlite3
import sys
import tempfile
import unittest
from datetime import timedelta
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from app import create_app
from shop import clock
from shop.db import connect
from shop.seed import make_password
from shop.errors import StoreError
from shop.services.pricing import percent_of
from shop.services.returns import refund_amount

PASSWORD = "12345678"
ALICE, BRUNO = "alice@storefront.example", "bruno@storefront.example"
MANAGER, SUPPORT = "maria.manager@storefront.example", "sam.support@storefront.example"
CARD = "4242 4242 4242 4242"


class StoreCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.app = create_app({"DATABASE": f"{self.tmp.name}/test.sqlite3", "TESTING": True})
        result = self.app.test_cli_runner().invoke(args=["seed", "--password", PASSWORD])
        self.assertEqual(result.exit_code, 0, result.output)
        self.addCleanup(self.tmp.cleanup)
        self.addCleanup(clock.freeze, None)
        self.db = connect(f"{self.tmp.name}/test.sqlite3")
        self.addCleanup(self.db.close)

    def client(self, email=None, password=PASSWORD):
        client = self.app.test_client()
        with client.session_transaction() as session:
            session["csrf"] = "token"
        if email:
            response = self.post(client, "/login", email=email, password=password)
            self.assertEqual(response.status_code, 302, response.get_data(as_text=True))
        return client

    def post(self, client, url, **data):
        return client.post(url, data={"csrf_token": "token", **data})

    def pid(self, slug):
        return self.db.execute("SELECT id FROM products WHERE slug = ?", (slug,)).fetchone()[0]

    def stock(self, slug):
        return self.db.execute("SELECT stock FROM products WHERE slug = ?", (slug,)).fetchone()[0]

    def address(self, email):
        return self.db.execute(
            "SELECT a.id FROM addresses a JOIN users u ON u.id = a.user_id WHERE u.email = ?",
            (email,),
        ).fetchone()[0]

    def checkout(self, client, email, key="key-1", **extra):
        return self.post(
            client,
            "/checkout",
            address_id=self.address(email),
            card_number=CARD,
            idempotency_key=key,
            **extra,
        )

    def add(self, client, slug, quantity="1"):
        return self.post(client, "/cart/add", product_id=self.pid(slug), quantity=quantity)

    def text(self, response):
        return response.get_data(as_text=True)


class CatalogTests(StoreCase):
    def test_search_filters_sort_and_pagination(self):
        client = self.client()
        self.assertIn(
            "Fountain Pen",
            self.text(client.get("/products?query=ink"))
            + self.text(client.get("/products?query=fountain")),
        )
        self.assertIn("No products found", self.text(client.get("/products?query=zzz")))
        body = self.text(client.get("/products?category=kitchen&in_stock=1"))
        self.assertIn("Enamel Mug", body)
        self.assertNotIn("Fountain Pen", body)
        self.assertNotIn(
            "Brass Pencil Case", self.text(client.get("/products?in_stock=1&page=1&sort=price_asc"))
        )
        first, second = (
            self.text(client.get("/products")),
            self.text(client.get("/products?page=2")),
        )
        self.assertIn("Archival Ink Set", first)
        self.assertNotIn("Archival Ink Set", second)
        self.assertEqual(client.get("/products?page=999").status_code, 200)

    def test_api_lists_and_shows_products_and_reports_errors_as_json(self):
        client = self.client()
        names = [p["name"] for p in client.get("/api/products?min_price=10000").get_json()]
        self.assertEqual(names, ["Compact Tent", "Copper Saucepan"])
        tent = self.pid("compact-tent")
        self.assertEqual(client.get(f"/api/products/{tent}").get_json()["name"], "Compact Tent")
        missing = client.get("/api/products/999")
        self.assertEqual(missing.status_code, 404)
        self.assertEqual(missing.get_json(), {"error": "Not Found", "status": 404})
        self.assertIn(b"We could not find that page", client.get("/nowhere").data)

    def test_api_creates_products_for_managers_only(self):
        body = {"name": "Desk Lamp", "price_cents": 3900, "category": "stationery"}

        def create(client, data):
            return client.post("/api/products", json=data, headers={"X-CSRF-Token": "token"})

        self.assertEqual(create(self.client(), body).status_code, 403)
        self.assertEqual(create(self.client(ALICE), body).status_code, 403)
        manager = self.client(MANAGER)
        self.assertEqual(manager.post("/api/products", json=body).status_code, 400)
        for field, bad in (("name", " "), ("price_cents", -1), ("price_cents", True), ("category", "x")):
            response = create(manager, {**body, field: bad})
            self.assertEqual(response.status_code, 422)
            self.assertEqual(list(response.get_json()["errors"]), [field])
        self.assertEqual(create(manager, []).status_code, 422)
        created = create(manager, body)
        self.assertEqual(created.status_code, 201)
        self.assertEqual(created.get_json()["stock"], 0)
        self.assertEqual(create(manager, body).status_code, 409)

    def test_schema_rejects_negative_price(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE products SET price_cents = -1")

    def test_environment_overrides_config_only_without_explicit_config(self):
        with mock.patch.dict(os.environ, {"FLASK_SECRET_KEY": "from-env"}):
            self.assertEqual(create_app().config["SECRET_KEY"], "from-env")
            self.assertNotEqual(create_app({}).config["SECRET_KEY"], "from-env")

    def test_detail_gallery_alt_text_and_missing_page(self):
        client = self.client()
        body = self.text(client.get(f"/products/{self.pid('fountain-pen')}"))
        self.assertIn('alt="Close-up of a two-tone fountain pen nib"', body)
        self.assertIn("/static/vendor/bootstrap-5.3.9/bootstrap.min.css", body)
        self.assertIn(
            'alt="No photo available"',
            self.text(client.get(f"/products/{self.pid('copper-saucepan')}")),
        )
        missing = client.get("/products/999")
        self.assertEqual(missing.status_code, 404)
        self.assertIn("We could not find that page.", self.text(missing))


class AccountTests(StoreCase):
    def test_registration_rejections_keep_input_and_write_nothing(self):
        client = self.client()
        cases = [
            (
                {"email": "bad", "password": PASSWORD, "password2": PASSWORD},
                "email",
                "Enter a valid email",
            ),
            (
                {"email": "new@x.org", "password": "abc12345", "password2": "abc12345"},
                "password",
                "digits",
            ),
            (
                {"email": "new@x.org", "password": "1234567", "password2": "1234567"},
                "password",
                "8 to 64",
            ),
            (
                {"email": "new@x.org", "password": "١٢٣٤٥٦٧٨", "password2": "١٢٣٤٥٦٧٨"},
                "password",
                "digits",
            ),
            (
                {"email": "new@x.org", "password": PASSWORD, "password2": "87654321"},
                "password2",
                "do not match",
            ),
            (
                {"email": ALICE, "password": PASSWORD, "password2": PASSWORD},
                "email",
                "already exists",
            ),
        ]
        for data, field, fragment in cases:
            response = self.post(client, "/register", name="New", **data)
            body = self.text(response)
            self.assertEqual(response.status_code, 422, data)
            self.assertIn(f'id="{field}-error"', body)
            self.assertIn(fragment, body)
            self.assertIn('role="alert"', body)
            self.assertIn('aria-invalid="true"', body)
            self.assertIn('value="New"', body)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM users").fetchone()[0], 4)

    def test_registration_keeps_leading_zeros_and_logs_in(self):
        client = self.client()
        response = self.post(
            client,
            "/register",
            name="Zed",
            email="zed@x.org",
            password="00000042",
            password2="00000042",
        )
        self.assertEqual(response.status_code, 302)
        self.assertEqual(self.client("zed@x.org", "00000042").get("/account").status_code, 200)

    def test_login_failures_share_one_message_and_status(self):
        client = self.client()
        wrong = self.post(client, "/login", email=ALICE, password="00000000")
        unknown = self.post(client, "/login", email="nobody@x.org", password=PASSWORD)
        for response in (wrong, unknown):
            self.assertEqual(response.status_code, 422)
            self.assertIn("Email or password is incorrect.", self.text(response))
        self.assertEqual(
            self.text(wrong).count("Email or password"),
            self.text(unknown).count("Email or password"),
        )
        self.assertIn(
            'id="email-error"', self.text(self.post(client, "/login", email="nope", password="1"))
        )
        self.assertNotIn('value="00000000"', self.text(wrong))

    def test_json_errors_are_structured(self):
        client = self.client()
        response = client.post(
            "/register",
            data={"csrf_token": "token", "name": "", "email": "x"},
            headers={"Accept": "application/json"},
        )
        self.assertEqual(response.status_code, 422)
        self.assertEqual(set(response.get_json()["errors"]), {"name", "email", "password"})

    def test_anonymous_redirects_and_open_redirect_is_blocked(self):
        client = self.client()
        for url in ("/orders", "/favorites", "/checkout", "/account", "/admin/"):
            response = client.get(url)
            self.assertEqual(response.status_code, 302)
            self.assertIn("/login", response.headers["Location"])
        # Browsers read "\\" as "/" and drop tabs and newlines, so these all leave the site.
        for target in (
            "//evil.example",
            "/\\evil.example",
            "/\t/evil.example",
            "/\n/evil.example",
            "https://evil.example/",
        ):
            with self.subTest(target=target):
                response = self.post(
                    self.client(), "/login", email=ALICE, password=PASSWORD, next=target
                )
                self.assertEqual(response.headers["Location"], "/products")
        local = "/products?sort=price_asc&page=2"
        response = self.post(self.client(), "/login", email=ALICE, password=PASSWORD, next=local)
        self.assertEqual(response.headers["Location"], local)

    def test_csrf_rejects_forged_post(self):
        client = self.app.test_client()
        self.assertEqual(
            client.post("/login", data={"email": ALICE, "password": PASSWORD}).status_code, 400
        )

    def test_addresses_have_exactly_one_default(self):
        client = self.client(BRUNO)
        self.post(
            client,
            "/account/addresses",
            label="Work",
            full_name="B",
            line1="2 St",
            city="Bilbao",
            postal_code="48002",
            country="ES",
        )
        rows = self.db.execute(
            "SELECT id, is_default FROM addresses WHERE user_id = (SELECT id FROM users WHERE email = ?) ORDER BY id",
            (BRUNO,),
        ).fetchall()
        self.assertEqual([r["is_default"] for r in rows], [1, 0])
        self.post(client, f"/account/addresses/{rows[1]['id']}/default")
        flags = [
            r[0]
            for r in self.db.execute(
                "SELECT is_default FROM addresses WHERE user_id = (SELECT id FROM users WHERE email = ?) ORDER BY id",
                (BRUNO,),
            )
        ]
        self.assertEqual(flags, [0, 1])
        bad = self.post(
            client,
            "/account/addresses",
            label="",
            full_name="",
            line1="",
            city="",
            postal_code="",
            country="",
        )
        self.assertEqual(bad.status_code, 422)
        other = self.db.execute(
            "SELECT id FROM addresses WHERE user_id = (SELECT id FROM users WHERE email = ?)",
            (ALICE,),
        ).fetchone()[0]
        self.assertEqual(self.post(client, f"/account/addresses/{other}/default").status_code, 404)

    def test_password_change_follows_policy(self):
        client = self.client(BRUNO)
        self.assertEqual(
            self.post(
                client, "/account/password", password="abcdefgh", password2="abcdefgh"
            ).status_code,
            422,
        )
        self.assertEqual(
            self.post(
                client, "/account/password", password="11112222", password2="11112222"
            ).status_code,
            302,
        )
        self.client(BRUNO, "11112222")

    def test_seed_refuses_non_digit_password_and_generates_digits(self):
        with self.assertRaises(StoreError):
            make_password("secret-pass")
        generated, flag = make_password(None)
        self.assertTrue(
            flag and generated.isascii() and generated.isdigit() and len(generated) == 12
        )
        result = self.app.test_cli_runner().invoke(args=["seed", "--password", "letters!"])
        self.assertNotEqual(result.exit_code, 0)
        self.assertEqual(
            self.client(ALICE).get("/account").status_code, 200
        )  # still the old password


class FavoritesAndCartTests(StoreCase):
    def test_favorites_per_account_and_guest_login_action(self):
        pen = self.pid("fountain-pen")
        guest = self.client()
        self.assertIn("Log in to save favorites", self.text(guest.get("/products")))
        alice = self.client(ALICE)
        self.post(alice, f"/products/{pen}/favorite", action="add", next=f"/products/{pen}")
        self.assertIn("Fountain Pen", self.text(alice.get("/favorites")))
        self.assertIn("No favorites yet", self.text(self.client(BRUNO).get("/favorites")))
        self.post(alice, f"/products/{pen}/favorite", action="remove")
        self.assertIn("No favorites yet", self.text(alice.get("/favorites")))
        self.assertEqual(self.post(alice, "/products/999/favorite", action="add").status_code, 404)

    def test_add_rejections_show_messages_and_change_nothing(self):
        client = self.client()
        for slug, quantity, fragment, status in [
            ("brass-pencil-case", "1", "Out of stock.", 409),
            ("compact-tent", "3", "Only 2 left in stock.", 409),
            ("archival-ink-set", "1", "for premium members", 409),
            ("enamel-mug", "abc", "Enter a whole number.", 422),
            ("enamel-mug", "0", "from 1 to 99", 422),
        ]:
            response = self.add(client, slug, quantity)
            self.assertEqual(response.status_code, status, (slug, quantity))
            self.assertIn(fragment, self.text(response))
        self.assertIn("Your cart is empty", self.text(client.get("/cart")))

    def test_update_remove_and_empty(self):
        client = self.client()
        self.add(client, "enamel-mug", "2")
        self.assertIn("Cart (2)", self.text(client.get("/cart")))
        bad = self.post(client, "/cart/update", product_id=self.pid("enamel-mug"), quantity="999")
        self.assertEqual(bad.status_code, 422)
        self.post(client, "/cart/update", product_id=self.pid("enamel-mug"), quantity="5")
        self.assertIn("Cart (5)", self.text(client.get("/cart")))
        self.post(client, "/cart/remove", product_id=self.pid("enamel-mug"))
        self.add(client, "wool-beanie")
        self.post(client, "/cart/empty")
        self.assertIn("Your cart is empty", self.text(client.get("/cart")))

    def test_guest_cart_merges_on_login_capped_at_stock(self):
        client = self.client()
        self.add(client, "compact-tent", "2")
        self.add(client, "enamel-mug", "1")
        alice = self.client(ALICE)
        self.post(alice, "/cart/add", product_id=self.pid("compact-tent"), quantity="1")
        self.post(alice, "/cart/empty")
        self.post(alice, "/cart/add", product_id=self.pid("compact-tent"), quantity="1")
        self.post(client, "/login", email=ALICE, password=PASSWORD)
        rows = dict(
            self.db.execute(
                "SELECT product_id, quantity FROM cart_items WHERE user_id = (SELECT id FROM users WHERE email = ?)",
                (ALICE,),
            ).fetchall()
        )
        self.assertEqual(rows[self.pid("compact-tent")], 2)  # 1 + 2 capped at stock 2
        self.assertEqual(rows[self.pid("enamel-mug")], 1)


class CheckoutTests(StoreCase):
    def test_quote_rules_and_coupon_rejections(self):
        alice = self.client(ALICE)
        self.add(alice, "enamel-mug")
        reasons = {
            "NOPE": "does not exist",
            "EXPIRED5": "not valid today",
            "BIG20": "at least 100.00",
            "PLUS15": "for premium members",
        }
        for code, fragment in reasons.items():
            response = self.checkout(alice, ALICE, coupon=code)
            self.assertEqual(response.status_code, 422, code)
            self.assertIn(fragment, self.text(response))
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM orders").fetchone()[0], 1)
        self.assertEqual(self.checkout(alice, ALICE, coupon="welcome10").status_code, 302)
        row = self.db.execute("SELECT * FROM orders ORDER BY id DESC").fetchone()
        self.assertEqual(
            (row["subtotal_cents"], row["coupon_discount_cents"], row["shipping_cents"]),
            (1200, 120, 495),
        )
        self.add(alice, "enamel-mug")
        used = self.checkout(alice, ALICE, key="key-2", coupon="WELCOME10")
        self.assertIn("already used", self.text(used))

    def test_member_pricing_and_members_only_products(self):
        bruno = self.client(BRUNO)
        self.assertEqual(self.add(bruno, "archival-ink-set").status_code, 302)
        self.checkout(bruno, BRUNO, coupon="PLUS15")
        row = self.db.execute("SELECT * FROM orders ORDER BY id DESC").fetchone()
        self.assertEqual(
            (row["member_discount_cents"], row["coupon_discount_cents"], row["shipping_cents"]),
            (340, 459, 0),
        )
        self.assertEqual(row["total_cents"], 3400 - 340 - 459)

    def test_idempotent_retry_charges_and_reserves_once(self):
        alice = self.client(ALICE)
        self.add(alice, "wool-beanie", "2")
        before = self.stock("wool-beanie")
        first = self.checkout(alice, ALICE, key="retry")
        again = self.checkout(alice, ALICE, key="retry")
        self.assertEqual(first.headers["Location"], again.headers["Location"])
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM orders WHERE idempotency_key = 'retry'"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute("SELECT COUNT(*) FROM payments").fetchone()[0], 2
        )  # seed order + this one
        self.assertEqual(self.stock("wool-beanie"), before - 2)
        self.assertEqual(
            self.db.execute("SELECT COUNT(*) FROM outbox WHERE recipient = ?", (ALICE,)).fetchone()[
                0
            ],
            2,
        )

    def test_declined_card_rolls_back_everything(self):
        alice = self.client(ALICE)
        self.add(alice, "wool-beanie", "2")
        before = self.stock("wool-beanie")
        response = self.post(
            alice,
            "/checkout",
            address_id=self.address(ALICE),
            card_number="4000 0000 0000 0002",
            idempotency_key="decline",
        )
        self.assertEqual(response.status_code, 402)
        self.assertIn("The card was declined.", self.text(response))
        self.assertEqual(self.stock("wool-beanie"), before)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM orders").fetchone()[0], 1)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM cart_items").fetchone()[0], 1)

    def test_checkout_validation_and_ownership(self):
        alice = self.client(ALICE)
        self.add(alice, "wool-beanie")
        bad_card = self.post(
            alice,
            "/checkout",
            address_id=self.address(ALICE),
            card_number="12",
            idempotency_key="k",
        )
        self.assertIn("16-digit", self.text(bad_card))
        foreign = self.post(
            alice,
            "/checkout",
            address_id=self.address(BRUNO),
            card_number=CARD,
            idempotency_key="k2",
        )
        self.assertEqual(foreign.status_code, 422)
        self.assertIn("saved addresses", self.text(foreign))

    def test_stock_never_goes_negative_and_every_change_has_a_movement(self):
        alice, bruno = self.client(ALICE), self.client(BRUNO)
        self.add(alice, "compact-tent", "2")
        self.add(bruno, "compact-tent", "2")
        self.assertEqual(self.checkout(alice, ALICE).status_code, 302)
        response = self.checkout(bruno, BRUNO, key="late")
        self.assertEqual(response.status_code, 409)
        self.assertIn("Only 0 of Compact Tent left.", self.text(response))
        self.assertEqual(self.stock("compact-tent"), 0)
        reasons = [
            r[0]
            for r in self.db.execute(
                "SELECT reason FROM stock_movements WHERE product_id = ? ORDER BY id",
                (self.pid("compact-tent"),),
            )
        ]
        self.assertEqual(reasons, ["restock", "sale"])
        with self.assertRaises(Exception):
            self.db.execute("UPDATE products SET stock = -1 WHERE id = 1")


class OrderFlowTests(StoreCase):
    def place(self, slug="enamel-mug", quantity="2"):
        alice = self.client(ALICE)
        self.add(alice, slug, quantity)
        location = self.checkout(alice, ALICE, key=f"flow-{slug}").headers["Location"]
        return alice, int(location.rsplit("/", 1)[1])

    def test_authorization_on_orders_and_admin(self):
        alice, order_id = self.place()
        bruno = self.client(BRUNO)
        self.assertEqual(bruno.get(f"/orders/{order_id}").status_code, 403)
        self.assertEqual(self.post(bruno, f"/orders/{order_id}/cancel").status_code, 403)
        self.assertEqual(alice.get("/admin/").status_code, 403)
        self.assertEqual(self.client(SUPPORT).get(f"/orders/{order_id}").status_code, 200)
        self.assertEqual(self.client(SUPPORT).get("/admin/").status_code, 200)
        self.assertEqual(alice.get("/orders/999").status_code, 404)
        support = self.client(SUPPORT)
        self.assertEqual(
            self.post(
                support, f"/admin/products/{self.pid('enamel-mug')}/restock", quantity="5"
            ).status_code,
            403,
        )

    def test_cancel_before_dispatch_releases_stock_and_refunds(self):
        alice, order_id = self.place()
        before = self.stock("enamel-mug")
        self.post(alice, f"/orders/{order_id}/cancel")
        self.assertEqual(self.stock("enamel-mug"), before + 2)
        order = self.db.execute("SELECT * FROM orders WHERE id = ?", (order_id,)).fetchone()
        self.assertEqual(
            (order["status"], order["refunded_cents"]), ("cancelled", order["total_cents"])
        )
        self.assertEqual(self.post(alice, f"/orders/{order_id}/cancel").status_code, 409)

    def test_shipment_transitions_tracking_and_late_cancel(self):
        alice, order_id = self.place()
        support = self.client(SUPPORT)
        url = f"/admin/orders/{order_id}/shipment"
        self.assertEqual(self.post(support, url, status="delivered").status_code, 409)
        self.assertEqual(self.post(support, url, status="packed").status_code, 302)
        self.assertEqual(self.post(support, url, status="in_transit").status_code, 302)
        self.assertIn(f"LC{order_id:08d}", self.text(alice.get(f"/orders/{order_id}")))
        self.assertEqual(self.post(support, url, status="cancelled").status_code, 409)
        self.assertEqual(self.post(alice, f"/orders/{order_id}/cancel").status_code, 409)
        self.post(support, url, status="delivered")
        events = [
            r[0]
            for r in self.db.execute(
                "SELECT e.status FROM shipment_events e JOIN shipments s ON s.id = e.shipment_id WHERE s.order_id = ? ORDER BY e.id",
                (order_id,),
            )
        ]
        self.assertEqual(events, ["pending", "packed", "in_transit", "delivered"])

    def test_partial_return_refund_restocks_and_respects_window(self):
        alice = self.client(ALICE)
        order_id = self.db.execute(
            "SELECT id FROM orders WHERE idempotency_key = 'seed-order-1'"
        ).fetchone()[0]
        lines = {
            r["product_name"]: r["id"]
            for r in self.db.execute("SELECT * FROM order_lines WHERE order_id = ?", (order_id,))
        }
        url = f"/orders/{order_id}/return"
        for data, fragment in [
            ({"reason": "", f"qty_{lines['Enamel Mug']}": "1"}, "why you are returning"),
            ({"reason": "x"}, "at least one item"),
            ({"reason": "x", f"qty_{lines['Enamel Mug']}": "3"}, "at most 2 of Enamel Mug"),
            ({"reason": "x", f"qty_{lines['Enamel Mug']}": "one"}, "whole number"),
        ]:
            response = self.post(alice, url, **data)
            self.assertEqual(response.status_code, 422, data)
            self.assertIn(fragment, self.text(response))
        mug_stock = self.stock("enamel-mug")
        self.assertEqual(
            self.post(
                alice, url, reason="Cracked", **{f"qty_{lines['Enamel Mug']}": "1"}
            ).status_code,
            302,
        )
        manager = self.client(MANAGER)
        request_id = self.db.execute("SELECT id FROM return_requests").fetchone()[0]
        self.assertEqual(self.post(alice, f"/admin/returns/{request_id}/approve").status_code, 403)
        self.assertEqual(
            self.post(manager, f"/admin/returns/{request_id}/approve").status_code, 302
        )
        order = self.db.execute("SELECT * FROM orders WHERE id = ?", (order_id,)).fetchone()
        # policy v2: 1200 goods, no discounts, 10% restocking fee
        self.assertEqual(order["refunded_cents"], 1080)
        self.assertEqual(self.stock("enamel-mug"), mug_stock + 1)
        self.assertEqual(
            self.post(manager, f"/admin/returns/{request_id}/approve").status_code, 409
        )
        self.assertEqual(
            self.post(
                alice, url, reason="again", **{f"qty_{lines['Enamel Mug']}": "2"}
            ).status_code,
            422,
        )
        clock.freeze(clock.now() + timedelta(days=31))
        late = self.post(alice, url, reason="late", **{f"qty_{lines['Dot Grid Notebook']}": "1"})
        self.assertIn("return window of policy v2 has closed", self.text(late))

    def test_return_that_repeats_an_order_line_counts_it_once(self):
        alice, manager = self.client(ALICE), self.client(MANAGER)
        order = self.db.execute(
            "SELECT * FROM orders WHERE idempotency_key = 'seed-order-1'"
        ).fetchone()
        mug = self.db.execute(
            "SELECT id FROM order_lines WHERE order_id = ? AND product_name = 'Enamel Mug'",
            (order["id"],),
        ).fetchone()[0]
        url = f"/orders/{order['id']}/return"
        # Both values are the whole line: adding them up would return 4 of 2 bought.
        response = self.post(alice, url, reason="Twice", **{f"qty_{mug}": ["2", "2"]})
        self.assertEqual(response.status_code, 302)
        rows = self.db.execute("SELECT * FROM return_lines").fetchall()
        self.assertEqual([(r["order_line_id"], r["quantity"]) for r in rows], [(mug, 2)])
        self.assertEqual(
            self.post(alice, url, reason="Again", **{f"qty_{mug}": "1"}).status_code, 422
        )
        request_id = rows[0]["request_id"]
        self.post(manager, f"/admin/returns/{request_id}/approve")
        refunded = self.db.execute(
            "SELECT refunded_cents FROM orders WHERE id = ?", (order["id"],)
        ).fetchone()[0]
        self.assertEqual(refunded, 2160)  # two mugs at 12.00, less the 10% restocking fee

    def test_return_window_uses_policy_stored_on_order(self):
        manager = self.client(MANAGER)
        self.post(manager, "/admin/policies/1/activate")
        alice = self.client(ALICE)
        order_id = self.db.execute(
            "SELECT id FROM orders WHERE idempotency_key = 'seed-order-1'"
        ).fetchone()[0]
        clock.freeze(clock.now() + timedelta(days=20))  # v2 allows 30 days, v1 only 14
        line = self.db.execute(
            "SELECT id FROM order_lines WHERE order_id = ?", (order_id,)
        ).fetchone()[0]
        self.assertEqual(
            self.post(
                alice, f"/orders/{order_id}/return", reason="ok", **{f"qty_{line}": "1"}
            ).status_code,
            302,
        )

    def test_refund_math_is_pro_rata_and_capped(self):
        order = {
            "subtotal_cents": 10000,
            "member_discount_cents": 1000,
            "coupon_discount_cents": 1000,
            "total_cents": 8495,
            "refunded_cents": 0,
        }
        self.assertEqual(refund_amount(order, 5000, 10), 3600)
        self.assertEqual(refund_amount(order, 10000, 0), 8000)
        self.assertEqual(refund_amount({**order, "refunded_cents": 8000}, 10000, 0), 495)
        self.assertEqual(percent_of(1005, 10), 101)

    def test_admin_filters_and_manager_actions(self):
        self.place()
        manager = self.client(MANAGER)
        body = self.text(manager.get("/admin/?status=placed&query=SF-000002"))
        self.assertIn("SF-000002", body)
        self.assertNotIn("SF-000001", body)
        self.assertEqual(
            self.post(
                manager, f"/admin/products/{self.pid('wool-beanie')}/restock", quantity="7"
            ).status_code,
            302,
        )
        self.assertEqual(
            self.post(
                manager, f"/admin/products/{self.pid('wool-beanie')}/restock", quantity="-1"
            ).status_code,
            422,
        )
        self.assertEqual(self.stock("wool-beanie"), 25)
        self.post(manager, "/admin/coupons/1/toggle")
        self.assertEqual(
            self.db.execute("SELECT is_active FROM coupons WHERE id = 1").fetchone()[0], 0
        )

    def test_restock_validation_preserves_form_and_valid_submission_updates_stock(self):
        manager = self.client(MANAGER)
        product_id = self.pid("wool-beanie")
        other_id = self.pid("enamel-mug")
        url = f"/admin/products/{product_id}/restock"
        before = self.stock("wool-beanie")

        invalid = self.post(manager, url, quantity="-1")
        body = self.text(invalid)
        self.assertEqual(invalid.status_code, 422)
        self.assertIn(f'action="{url}"', body)
        self.assertIn(f'id="restock-{product_id}" name="quantity" inputmode="numeric" value="-1"', body)
        self.assertIn(f'aria-describedby="restock-{product_id}-error"', body)
        self.assertIn(f'id="restock-{product_id}-error">Enter a whole number.</div>', body)
        self.assertIn(f'id="restock-{other_id}" name="quantity" inputmode="numeric" value="5"', body)
        self.assertEqual(self.stock("wool-beanie"), before)

        response = manager.post(
            url, data={"csrf_token": "token", "quantity": "-1"},
            headers={"Accept": "application/json"},
        )
        self.assertEqual(response.status_code, 422)
        self.assertEqual(response.get_json(), {"errors": {"quantity": "Enter a whole number."}})

        valid = self.post(manager, url, quantity="7")
        self.assertEqual(valid.status_code, 302)
        self.assertEqual(self.stock("wool-beanie"), before + 7)


class MembershipTests(StoreCase):
    def test_join_with_simulated_payment(self):
        alice = self.client(ALICE)
        self.assertEqual(
            self.post(alice, "/membership", plan="plus", card_number="1").status_code, 422
        )
        self.assertEqual(
            self.post(
                alice, "/membership", plan="plus", card_number="4000 0000 0000 0002"
            ).status_code,
            402,
        )
        self.assertEqual(
            self.post(alice, "/membership", plan="gold", card_number=CARD).status_code, 422
        )
        self.assertEqual(
            self.post(alice, "/membership", plan="plus", card_number=CARD).status_code, 302
        )
        self.assertEqual(self.add(alice, "archival-ink-set").status_code, 302)
        self.assertEqual(self.client().get("/membership").status_code, 200)


if __name__ == "__main__":
    unittest.main()
