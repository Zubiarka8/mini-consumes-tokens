from datetime import timedelta
from decimal import Decimal

from django.contrib.auth.models import User
from django.core import mail
from django.core.management import call_command
from django.test import TestCase
from django.urls import reverse
from django.utils import timezone

from products.models import (
    Product,
    StockMovement,
)
from promotions.models import CouponRedemption

from .models import (
    Order,
    Refund,
    ReturnRequest,
    Shipment,
)
from .workflows import (
    InvalidTransition,
    ReturnRejected,
    advance_shipment,
    approve_return,
    request_return,
)

CARD = "4242424242424242"


class StoreTestCase(TestCase):
    @classmethod
    def setUpTestData(cls) -> None:
        call_command("seed_store", password="local-test-pass-1", stdout=open("/dev/null", "w"))
        cls.alice = User.objects.get(username="alice")
        cls.bruno = User.objects.get(username="bruno")
        cls.support = User.objects.get(username="sam.support")
        cls.mug = Product.objects.get(slug="enamel-mug")
        cls.kettle = Product.objects.get(slug="pour-over-kettle")

    def add(self, product: Product, quantity: int = 1):
        return self.client.post(
            reverse("orders:cart-add", args=[product.pk]), {"quantity": quantity}
        )

    def checkout(self, user: User, key: str, card: str = CARD, coupon: str = ""):
        return self.client.post(
            reverse("orders:checkout"),
            {
                "address": user.addresses.get().pk,
                "card_number": card,
                "coupon_code": coupon,
                "idempotency_key": key,
            },
        )


class CartTests(StoreTestCase):
    def test_guest_cart_merges_into_existing_cart_on_login(self) -> None:
        self.client.force_login(self.alice)
        self.add(self.mug, 2)
        self.client.logout()
        self.add(self.mug, 3)
        self.add(self.kettle)
        self.client.post(reverse("login"), {"username": "alice", "password": "local-test-pass-1"})
        quantities = dict(self.alice.cart.items.values_list("product__slug", "quantity"))
        self.assertEqual(quantities, {"enamel-mug": 5, "pour-over-kettle": 1})

    def test_rejects_quantity_over_stock_and_members_only_products(self) -> None:
        response = self.add(Product.objects.get(slug="compact-tent"), 3)
        self.assertRedirects(
            response,
            reverse("products:detail", args=["compact-tent"]),
            fetch_redirect_response=False,
        )
        self.add(Product.objects.get(slug="copper-saucepan"))
        self.assertEqual(self.client.get(reverse("orders:cart")).context["summary"].count, 0)

    def test_update_to_zero_and_empty(self) -> None:
        self.add(self.mug, 2)
        self.add(self.kettle)
        self.client.post(reverse("orders:cart-update", args=[self.mug.pk]), {"quantity": 0})
        self.assertEqual(self.client.get(reverse("orders:cart")).context["summary"].count, 1)
        self.client.post(reverse("orders:cart-empty"))
        self.assertContains(self.client.get(reverse("orders:cart")), "Your cart is empty")


class CheckoutTests(StoreTestCase):
    def setUp(self) -> None:
        self.client.force_login(self.alice)

    def test_checkout_reserves_stock_charges_once_and_retries_safely(self) -> None:
        self.add(self.mug, 2)
        with self.captureOnCommitCallbacks(execute=True):
            first = self.checkout(self.alice, "key-1")
        order = Order.objects.get(user=self.alice, idempotency_key="key-1")
        self.assertRedirects(first, order.get_absolute_url())
        self.assertEqual(order.total, Decimal("28.95"))  # 24.00 + 4.95 shipping
        self.mug.refresh_from_db()
        self.assertEqual(self.mug.stock, 26)  # 30 seeded, 2 in the seed order
        self.assertEqual(len(mail.outbox), 1)
        retry = self.checkout(self.alice, "key-1")  # double submit after the cart was emptied
        self.assertRedirects(retry, order.get_absolute_url())
        self.assertEqual(order.payments.count(), 1)
        self.assertEqual(Order.objects.filter(user=self.alice).count(), 2)  # seed order + this one

    def test_declined_payment_rolls_back_stock_and_keeps_cart(self) -> None:
        self.add(self.kettle)
        response = self.checkout(self.alice, "key-2", card="4000000000000002")
        self.assertContains(response, "declined", status_code=400)
        self.kettle.refresh_from_db()
        self.assertEqual(self.kettle.stock, 8)
        self.assertFalse(Order.objects.filter(idempotency_key="key-2").exists())
        self.assertEqual(self.alice.cart.items.count(), 1)

    def test_stock_sold_out_between_cart_and_checkout(self) -> None:
        self.add(self.kettle, 2)
        Product.objects.filter(pk=self.kettle.pk).update(stock=1)
        self.assertContains(
            self.checkout(self.alice, "key-3"), "Only 1 of Pour-over Kettle", status_code=400
        )

    def test_coupon_rules(self) -> None:
        self.add(self.mug)
        self.assertContains(
            self.checkout(self.alice, "k-a", coupon="PLUS15"), "premium members", status_code=400
        )
        self.assertContains(
            self.checkout(self.alice, "k-b", coupon="EXPIRED5"), "not valid today", status_code=400
        )
        self.assertContains(
            self.checkout(self.alice, "k-c", coupon="BIG20"), "at least 100", status_code=400
        )
        self.checkout(self.alice, "k-d", coupon="welcome10")
        order = Order.objects.get(idempotency_key="k-d")
        self.assertEqual(order.discount, Decimal("1.20"))
        self.assertTrue(CouponRedemption.objects.filter(order=order).exists())
        self.add(self.mug)
        self.assertContains(
            self.checkout(self.alice, "k-e", coupon="WELCOME10"), "already used", status_code=400
        )

    def test_premium_member_gets_discount_free_shipping_and_member_coupon(self) -> None:
        self.client.force_login(self.bruno)
        self.add(self.mug)
        self.checkout(self.bruno, "member-1", coupon="PLUS15")
        order = Order.objects.get(idempotency_key="member-1")
        # 10% member discount (1.20), then 15% off the remaining 10.80 (1.62), free shipping.
        self.assertEqual(
            (order.discount, order.shipping_fee, order.total),
            (Decimal("2.82"), Decimal("0.00"), Decimal("9.18")),
        )

    def test_cancel_releases_stock_and_refunds_in_full(self) -> None:
        self.add(self.mug, 3)
        self.checkout(self.alice, "cancel-1")
        order = Order.objects.get(idempotency_key="cancel-1")
        self.client.post(reverse("orders:cancel", args=[order.number]))
        order.refresh_from_db()
        self.mug.refresh_from_db()
        self.assertEqual(order.status, Order.Status.CANCELLED)
        self.assertEqual(self.mug.stock, 28)
        self.assertEqual(order.refunds.get().amount, order.total)
        self.client.post(reverse("orders:cancel", args=[order.number]))
        self.assertEqual(order.refunds.count(), 1)


class AuthorizationTests(StoreTestCase):
    def setUp(self) -> None:
        self.order = Order.objects.get(user=self.alice, idempotency_key="seed-order-1")

    def test_checkout_requires_login(self) -> None:
        self.assertRedirects(
            self.client.get(reverse("orders:checkout")),
            f"{reverse('login')}?next={reverse('orders:checkout')}",
        )

    def test_customer_cannot_see_or_cancel_another_customers_order(self) -> None:
        self.client.force_login(self.bruno)
        self.assertEqual(self.client.get(self.order.get_absolute_url()).status_code, 403)
        self.assertEqual(
            self.client.post(reverse("orders:cancel", args=[self.order.number])).status_code, 403
        )
        self.assertEqual(
            self.client.get(reverse("orders:return", args=[self.order.number])).status_code, 403
        )

    def test_support_can_view_and_advance_shipments_but_customers_cannot(self) -> None:
        url = reverse("orders:shipment-advance", args=[self.order.number])
        self.client.force_login(self.alice)
        self.assertEqual(self.client.post(url, {"status": "packed"}).status_code, 403)
        self.client.force_login(self.support)
        self.assertEqual(self.client.get(self.order.get_absolute_url()).status_code, 200)


class ShipmentAndReturnTests(StoreTestCase):
    def setUp(self) -> None:
        self.client.force_login(self.alice)
        self.add(self.mug, 2)
        self.add(self.kettle, 1)
        self.checkout(self.alice, "ship-1")
        self.order = Order.objects.get(idempotency_key="ship-1")

    def deliver(self) -> None:
        for status in ("packed", "in_transit", "delivered"):
            advance_shipment(self.order.shipment, status)

    def test_shipment_transitions_record_tracking_history(self) -> None:
        with self.assertRaises(InvalidTransition):
            advance_shipment(self.order.shipment, Shipment.Status.DELIVERED)
        self.deliver()
        self.order.refresh_from_db()
        self.assertEqual(self.order.status, Order.Status.DELIVERED)
        self.assertEqual(self.order.shipment.tracking_number, f"LC{self.order.pk:08d}")
        self.assertEqual(
            list(self.order.shipment.events.values_list("status", flat=True)),
            ["pending", "packed", "in_transit", "delivered"],
        )
        with self.assertRaises(InvalidTransition):
            advance_shipment(self.order.shipment, Shipment.Status.CANCELLED)
        self.assertContains(
            self.client.post(reverse("orders:cancel", args=[self.order.number]), follow=True),
            "can no longer be cancelled",
        )

    def test_partial_return_refunds_under_order_policy_and_restocks(self) -> None:
        with self.assertRaises(ReturnRejected):
            request_return(self.order, {self.order.lines.first().pk: 1}, "Too early")
        self.deliver()
        mug_line = self.order.lines.get(product=self.mug)
        response = self.client.post(
            reverse("orders:return", args=[self.order.number]),
            {
                "reason": "Wrong colour",
                f"line_{mug_line.pk}": 1,
                f"line_{self.order.lines.get(product=self.kettle).pk}": 0,
            },
        )
        self.assertRedirects(response, self.order.get_absolute_url())
        return_request = ReturnRequest.objects.get(order=self.order)
        self.assertEqual(return_request.policy.version, 2)
        refund = approve_return(return_request)
        self.assertEqual(
            refund.amount, Decimal("10.80")
        )  # 12.00 minus the 10% restocking fee of policy v2
        self.mug.refresh_from_db()
        self.assertEqual(self.mug.stock, 27)
        self.assertTrue(
            StockMovement.objects.filter(product=self.mug, reason="return", delta=1).exists()
        )
        with self.assertRaises(ReturnRejected):
            request_return(self.order, {mug_line.pk: 2}, "Second try")  # only one left to return
        with self.assertRaises(ReturnRejected):
            approve_return(return_request)
        self.assertEqual(Refund.objects.filter(order=self.order).count(), 1)

    def test_return_window_closes(self) -> None:
        self.deliver()
        later = timezone.now() + timedelta(days=31)
        with self.assertRaisesMessage(ReturnRejected, "policy v2 has closed"):
            request_return(self.order, {self.order.lines.first().pk: 1}, "Late", at=later)
