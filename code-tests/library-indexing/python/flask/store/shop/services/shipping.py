"""Shipment state machine, tracking history and order cancellation."""

from .. import clock
from ..errors import InvalidTransition, StoreError
from . import payments
from .inventory import lock_products, move_stock

PENDING, PACKED, IN_TRANSIT, DELIVERED, CANCELLED = (
    "pending",
    "packed",
    "in_transit",
    "delivered",
    "cancelled",
)
TRANSITIONS = {
    PENDING: frozenset({PACKED, CANCELLED}),
    PACKED: frozenset({IN_TRANSIT, CANCELLED}),
    IN_TRANSIT: frozenset({DELIVERED}),
    DELIVERED: frozenset(),
    CANCELLED: frozenset(),
}
ORDER_STATUS_AFTER = {IN_TRANSIT: "shipped", DELIVERED: "delivered", CANCELLED: "cancelled"}


def allowed_next(status: str) -> list[str]:
    return sorted(TRANSITIONS[status])


def record_event(db, shipment_id: int, status: str, note: str = "", at=None) -> None:
    db.execute(
        "INSERT INTO shipment_events (shipment_id, status, note, occurred_at) VALUES (?, ?, ?, ?)",
        (shipment_id, status, note, clock.stamp(at)),
    )


def advance_shipment(db, order_id: int, status: str, note: str = "", at=None) -> None:
    shipment = db.execute("SELECT * FROM shipments WHERE order_id = ?", (order_id,)).fetchone()
    if shipment is None:
        raise StoreError("Shipment not found.")
    if status not in TRANSITIONS.get(shipment["status"], frozenset()):
        raise InvalidTransition(
            f"A {shipment['status'].replace('_', ' ')} shipment cannot become "
            f"{status.replace('_', ' ')}.",
            field="status",
        )
    tracking = shipment["tracking_number"]
    if status == IN_TRANSIT and not tracking:
        tracking = f"LC{order_id:08d}"
    db.execute(
        "UPDATE shipments SET status = ?, tracking_number = ? WHERE id = ?",
        (status, tracking, shipment["id"]),
    )
    if status in ORDER_STATUS_AFTER:
        db.execute(
            "UPDATE orders SET status = ? WHERE id = ?", (ORDER_STATUS_AFTER[status], order_id)
        )
    record_event(db, shipment["id"], status, note, at)


def cancel_order(db, order_id: int, gateway=None) -> int:
    """Cancel before dispatch: release stock and refund the full total. Returns the refund."""
    gateway = gateway or payments.gateway
    order = db.execute("SELECT * FROM orders WHERE id = ?", (order_id,)).fetchone()
    shipment = db.execute("SELECT * FROM shipments WHERE order_id = ?", (order_id,)).fetchone()
    if order is None or CANCELLED not in TRANSITIONS.get(shipment["status"], frozenset()):
        raise InvalidTransition("This order has been dispatched and can no longer be cancelled.")
    lines = db.execute("SELECT * FROM order_lines WHERE order_id = ?", (order_id,)).fetchall()
    lock_products(db, [line["product_id"] for line in lines])
    for line in sorted(lines, key=lambda line: line["product_id"]):
        move_stock(db, line["product_id"], line["quantity"], "cancellation", order["number"])
    amount = order["total_cents"] - order["refunded_cents"]
    payment = db.execute(
        "SELECT reference FROM payments WHERE order_id = ?", (order_id,)
    ).fetchone()
    reference = gateway.refund(payment["reference"], amount, f"cancel-{order_id}")
    db.execute(
        "INSERT INTO refunds (order_id, amount_cents, reference) VALUES (?, ?, ?)",
        (order_id, amount, reference),
    )
    db.execute("UPDATE orders SET refunded_cents = total_cents WHERE id = ?", (order_id,))
    advance_shipment(db, order_id, CANCELLED, "Cancelled by customer")
    return amount


def delivered_at(db, order_id: int):
    row = db.execute(
        "SELECT e.occurred_at FROM shipment_events e JOIN shipments s ON s.id = e.shipment_id "
        "WHERE s.order_id = ? AND e.status = 'delivered' ORDER BY e.id DESC",
        (order_id,),
    ).fetchone()
    return clock.parse(row["occurred_at"]) if row else None
