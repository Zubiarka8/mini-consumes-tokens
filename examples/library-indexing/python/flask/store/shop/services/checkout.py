"""One-transaction checkout: reserve stock, charge last, retry-safe through the idempotency key."""

from .. import clock
from ..db import transaction
from ..errors import OutOfStock, StoreError
from ..validation import card_error
from . import payments
from .cart import UserCart
from .inventory import lock_products, move_stock
from .pricing import active_membership, check_coupon, price_quote
from .shipping import PENDING, record_event


def quote_for(db, user_id: int, coupon_code: str = ""):
    """Quote for the signed-in cart. Returns (lines, coupon row or None, Quote)."""
    cart = UserCart(db, user_id)
    items = cart.quantities()
    rows = lock_products(db, items)
    subtotal = sum(rows[pid]["price_cents"] * qty for pid, qty in items.items())
    coupon = check_coupon(db, coupon_code, user_id, subtotal) if coupon_code.strip() else None
    return items, coupon, price_quote(db, subtotal, user_id, coupon)


def place_order(
    db,
    user_id: int,
    address_id: int,
    card_number: str,
    key: str,
    coupon_code: str = "",
    gateway=None,
) -> tuple[int, bool]:
    """Returns (order id, created). A retried key returns the first order and charges nothing."""
    gateway = gateway or payments.gateway
    if not key:
        raise StoreError(
            "This form expired. Reload the page and try again.", field="idempotency_key"
        )
    message = card_error(card_number)
    if message:
        raise StoreError(message, field="card_number")
    with transaction():
        first = db.execute(
            "SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?", (user_id, key)
        ).fetchone()
        if first:
            return first["id"], False
        address = db.execute(
            "SELECT * FROM addresses WHERE id = ? AND user_id = ?", (address_id, user_id)
        ).fetchone()
        if address is None:
            raise StoreError("Choose one of your saved addresses.", field="address_id")
        items = UserCart(db, user_id).quantities()
        if not items:
            raise StoreError("Your cart is empty.")
        rows = lock_products(db, items)
        member = active_membership(db, user_id) is not None
        for pid, quantity in items.items():
            product = rows[pid]
            if product["members_only"] and not member:
                raise StoreError(f"{product['name']} is for premium members.")
            if quantity > product["stock"]:
                raise OutOfStock(f"Only {product['stock']} of {product['name']} left.")
        subtotal = sum(rows[pid]["price_cents"] * qty for pid, qty in items.items())
        coupon = check_coupon(db, coupon_code, user_id, subtotal) if coupon_code.strip() else None
        quote = price_quote(db, subtotal, user_id, coupon)
        policy = db.execute("SELECT version FROM return_policies WHERE is_active = 1").fetchone()
        number = f"SF-{db.execute('SELECT COALESCE(MAX(id), 0) + 1 FROM orders').fetchone()[0]:06d}"
        ship_to = ", ".join(
            [
                address["full_name"],
                address["line1"],
                f"{address['postal_code']} {address['city']}",
                address["country"],
            ]
        )
        order_id = db.execute(
            "INSERT INTO orders (number, user_id, status, subtotal_cents, member_discount_cents, "
            "coupon_discount_cents, shipping_cents, total_cents, coupon_id, policy_version, ship_to, "
            "idempotency_key, created_at) VALUES (?, ?, 'placed', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (
                number,
                user_id,
                quote.subtotal,
                quote.member_discount,
                quote.coupon_discount,
                quote.shipping,
                quote.total,
                coupon["id"] if coupon else None,
                policy["version"],
                ship_to,
                key,
                clock.stamp(),
            ),
        ).lastrowid
        for pid in sorted(items):
            move_stock(db, pid, -items[pid], "sale", number)
            db.execute(
                "INSERT INTO order_lines (order_id, product_id, product_name, unit_price_cents, "
                "quantity) VALUES (?, ?, ?, ?, ?)",
                (order_id, pid, rows[pid]["name"], rows[pid]["price_cents"], items[pid]),
            )
        if coupon:
            db.execute(
                "INSERT INTO coupon_redemptions VALUES (?, ?, ?)", (coupon["id"], user_id, order_id)
            )
        shipment_id = db.execute(
            "INSERT INTO shipments (order_id, status) VALUES (?, ?)", (order_id, PENDING)
        ).lastrowid
        record_event(db, shipment_id, PENDING, "Order received")
        # Charging last means a decline rolls back everything above.
        reference = gateway.charge(card_number, quote.total, key)
        db.execute(
            "INSERT INTO payments (order_id, reference, amount_cents) VALUES (?, ?, ?)",
            (order_id, reference, quote.total),
        )
        UserCart(db, user_id).clear()
    send_confirmation(db, order_id)
    return order_id, True


def send_confirmation(db, order_id: int) -> None:
    """Runs after commit: a mail failure must not undo a paid order."""
    order = db.execute(
        "SELECT o.number, o.total_cents, u.email FROM orders o JOIN users u ON u.id = o.user_id "
        "WHERE o.id = ?",
        (order_id,),
    ).fetchone()
    db.execute(
        "INSERT INTO outbox (recipient, subject, body, created_at) VALUES (?, ?, ?, ?)",
        (
            order["email"],
            f"Order {order['number']} confirmed",
            f"Thank you. Your order total was {order['total_cents'] / 100:.2f}.",
            clock.stamp(),
        ),
    )
