"""Partial returns under the policy version stored on the order, and pro-rata refunds."""

from datetime import timedelta

from .. import clock
from ..errors import ReturnRejected
from . import payments
from .inventory import lock_products, move_stock
from .shipping import delivered_at


def return_deadline(db, order):
    delivered = delivered_at(db, order["id"])
    if delivered is None:
        return None
    policy = db.execute(
        "SELECT window_days FROM return_policies WHERE version = ?", (order["policy_version"],)
    ).fetchone()
    return delivered + timedelta(days=policy["window_days"])


def returnable_quantity(line) -> int:
    return line["quantity"] - line["returned_quantity"]


def refund_amount(order, goods_cents: int, fee_percent: int) -> int:
    """Goods are refunded net of the order's discounts and the restocking fee, never above
    what is still unrefunded. Shipping is kept."""
    if not order["subtotal_cents"]:
        return 0
    paid = order["subtotal_cents"] - order["member_discount_cents"] - order["coupon_discount_cents"]
    numerator = goods_cents * paid * (100 - fee_percent)
    denominator = order["subtotal_cents"] * 100
    amount = (2 * numerator + denominator) // (2 * denominator)  # round half up
    return min(amount, order["total_cents"] - order["refunded_cents"])


def request_return(db, order_id: int, quantities: dict[int, int], reason: str, at=None) -> int:
    """`quantities` maps order line ids to units; lines at zero stay with the customer."""
    order = db.execute("SELECT * FROM orders WHERE id = ?", (order_id,)).fetchone()
    if order is None or order["status"] != "delivered":
        raise ReturnRejected("Only delivered orders can be returned.")
    deadline = return_deadline(db, order)
    if deadline is None or (at or clock.now()) > deadline:
        raise ReturnRejected(f"The return window of policy v{order['policy_version']} has closed.")
    if not reason.strip():
        raise ReturnRejected("Tell us why you are returning the items.", field="reason")
    chosen = []
    for line in db.execute("SELECT * FROM order_lines WHERE order_id = ?", (order_id,)):
        quantity = quantities.get(line["id"], 0)
        if quantity < 0 or quantity > returnable_quantity(line):
            raise ReturnRejected(
                f"You can return at most {returnable_quantity(line)} of {line['product_name']}.",
                field=f"qty_{line['id']}",
            )
        if quantity:
            chosen.append((line, quantity))
    if not chosen:
        raise ReturnRejected("Choose at least one item to return.", field="items")
    request_id = db.execute(
        "INSERT INTO return_requests (order_id, policy_version, reason, created_at) "
        "VALUES (?, ?, ?, ?)",
        (order_id, order["policy_version"], reason.strip(), clock.stamp()),
    ).lastrowid
    for line, quantity in chosen:
        # Reserved immediately so two open requests cannot return the same unit.
        db.execute(
            "UPDATE order_lines SET returned_quantity = returned_quantity + ? WHERE id = ?",
            (quantity, line["id"]),
        )
        db.execute("INSERT INTO return_lines VALUES (?, ?, ?)", (request_id, line["id"], quantity))
    return request_id


def approve_return(db, request_id: int, gateway=None) -> int:
    gateway = gateway or payments.gateway
    request = db.execute("SELECT * FROM return_requests WHERE id = ?", (request_id,)).fetchone()
    if request is None or request["status"] != "requested":
        raise ReturnRejected("This return was already processed.", status=409)
    order = db.execute("SELECT * FROM orders WHERE id = ?", (request["order_id"],)).fetchone()
    policy = db.execute(
        "SELECT * FROM return_policies WHERE version = ?", (request["policy_version"],)
    ).fetchone()
    lines = db.execute(
        "SELECT l.*, r.quantity AS returned_now FROM return_lines r "
        "JOIN order_lines l ON l.id = r.order_line_id WHERE r.request_id = ?",
        (request_id,),
    ).fetchall()
    goods = sum(line["unit_price_cents"] * line["returned_now"] for line in lines)
    amount = refund_amount(order, goods, policy["restocking_fee_percent"])
    lock_products(db, [line["product_id"] for line in lines])
    for line in sorted(lines, key=lambda line: line["product_id"]):
        move_stock(db, line["product_id"], line["returned_now"], "return", order["number"])
    payment = db.execute(
        "SELECT reference FROM payments WHERE order_id = ?", (order["id"],)
    ).fetchone()
    reference = gateway.refund(payment["reference"], amount, f"return-{request_id}")
    db.execute(
        "INSERT INTO refunds (order_id, request_id, amount_cents, reference) VALUES (?, ?, ?, ?)",
        (order["id"], request_id, amount, reference),
    )
    db.execute(
        "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?", (amount, order["id"])
    )
    db.execute("UPDATE return_requests SET status = 'refunded' WHERE id = ?", (request_id,))
    return amount


def reject_return(db, request_id: int) -> None:
    request = db.execute("SELECT * FROM return_requests WHERE id = ?", (request_id,)).fetchone()
    if request is None or request["status"] != "requested":
        raise ReturnRejected("This return was already processed.", status=409)
    for line in db.execute("SELECT * FROM return_lines WHERE request_id = ?", (request_id,)):
        db.execute(
            "UPDATE order_lines SET returned_quantity = returned_quantity - ? WHERE id = ?",
            (line["quantity"], line["order_line_id"]),
        )
    db.execute("UPDATE return_requests SET status = 'rejected' WHERE id = ?", (request_id,))
