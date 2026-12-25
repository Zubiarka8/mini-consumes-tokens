"""Checkout and cancellation. Each runs in one transaction so stock, payment and order agree."""

import hashlib
from dataclasses import dataclass

from django.core.mail import send_mail
from django.db import (
    IntegrityError,
    transaction,
)
from django.utils import timezone

from accounts.models import Address
from products.inventory import (
    lock_products,
    release_stock,
    reserve_stock,
)
from promotions.models import CouponRedemption
from promotions.rules import (
    check_coupon,
    price_quote,
)

from .cart import (
    empty_cart,
    summarize,
)
from .models import (
    Cart,
    Order,
    OrderLine,
    Payment,
    Refund,
    ReturnPolicy,
    Shipment,
)
from .payments import SimulatedGateway
from .payments import gateway as default_gateway
from .shipping import (
    advance_shipment,
    open_shipment,
)


class CheckoutError(Exception):
    pass


@dataclass(frozen=True)
class CheckoutRequest:
    address: Address
    card_number: str
    idempotency_key: str
    coupon_code: str = ""


def order_number(user_id: int, idempotency_key: str) -> str:
    digest = hashlib.sha256(f"{user_id}:{idempotency_key}".encode()).hexdigest()
    return f"SF-{digest[:8].upper()}"


def place_order(
    user, cart: Cart, checkout: CheckoutRequest, gateway: SimulatedGateway | None = None
) -> tuple[Order, bool]:
    """Create a paid order from `cart`. Returns (order, created); a retried key returns the first order."""
    gateway = gateway or default_gateway
    existing = Order.objects.filter(user=user, idempotency_key=checkout.idempotency_key).first()
    if existing:
        return existing, False
    if checkout.address.user_id != user.pk:
        raise CheckoutError("Choose one of your own addresses.")
    try:
        with transaction.atomic():
            order = _create_paid_order(user, cart, checkout, gateway)
    except IntegrityError:
        # A concurrent retry with the same key won the race; hand back its order.
        return Order.objects.get(user=user, idempotency_key=checkout.idempotency_key), False
    transaction.on_commit(lambda: _send_confirmation(order))
    return order, True


def _create_paid_order(
    user, cart: Cart, checkout: CheckoutRequest, gateway: SimulatedGateway
) -> Order:
    summary = summarize(cart)
    if not summary.items:
        raise CheckoutError("Your cart is empty.")
    products = lock_products([item.product_id for item in summary.items])
    coupon = (
        check_coupon(checkout.coupon_code, user, summary.subtotal) if checkout.coupon_code else None
    )
    quote = price_quote(summary.subtotal, user, coupon)
    order = Order.objects.create(
        user=user,
        number=order_number(user.pk, checkout.idempotency_key),
        idempotency_key=checkout.idempotency_key,
        shipping_address=checkout.address.as_text(),
        subtotal=quote.subtotal,
        discount=quote.discount,
        shipping_fee=quote.shipping,
        total=quote.total,
        coupon=coupon,
        return_policy=ReturnPolicy.objects.filter(is_active=True).first(),
    )
    for item in summary.items:
        product = products[item.product_id]
        reserve_stock(product, item.quantity, reference=order.number)
        OrderLine.objects.create(
            order=order,
            product=product,
            product_name=product.name,
            unit_price=product.price,
            quantity=item.quantity,
        )
    # Charging last means a decline rolls back the stock reservation with everything else.
    charge = gateway.charge(quote.total, checkout.card_number, checkout.idempotency_key)
    Payment.objects.create(
        order=order,
        idempotency_key=checkout.idempotency_key,
        amount=charge.amount,
        reference=charge.reference,
        card_last4=charge.card_last4,
    )
    if coupon:
        CouponRedemption.objects.create(coupon=coupon, user=user, order=order)
    open_shipment(order)
    empty_cart(cart)
    return order


def cancel_order(order: Order, gateway: SimulatedGateway | None = None) -> Refund:
    gateway = gateway or default_gateway
    with transaction.atomic():
        order = Order.objects.select_for_update().get(pk=order.pk)
        if not order.can_cancel:
            raise CheckoutError("This order can no longer be cancelled.")
        products = lock_products(list(order.lines.values_list("product_id", flat=True)))
        for line in order.lines.all():
            release_stock(products[line.product_id], line.quantity, reference=order.number)
        advance_shipment(order.shipment, Shipment.Status.CANCELLED, note="Cancelled by request")
        order.status = Order.Status.CANCELLED
        order.save(update_fields=["status"])
        payment = order.payments.get()
        return Refund.objects.create(
            order=order,
            amount=order.total,
            reference=gateway.refund(payment.reference, order.total, "cancellation"),
        )


def _send_confirmation(order: Order) -> None:
    if order.user.email:
        send_mail(
            f"Order {order.number} confirmed",
            f"Total paid: {order.total}. Placed {timezone.now():%Y-%m-%d}.",
            None,
            [order.user.email],
        )
