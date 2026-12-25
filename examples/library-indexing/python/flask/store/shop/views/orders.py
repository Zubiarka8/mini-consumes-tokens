import uuid

from flask import Blueprint, abort, redirect, render_template, request, url_for

from ..db import get_db, transaction
from ..errors import StoreError
from ..services import cancel_order, place_order, quote_for, request_return
from ..services.returns import return_deadline, returnable_quantity
from ..services.shipping import allowed_next
from ..web import current_user, flash_message, invalid, login_required

orders = Blueprint("orders", __name__, template_folder="../templates")


def addresses():
    return (
        get_db()
        .execute(
            "SELECT * FROM addresses WHERE user_id = ? ORDER BY is_default DESC, id",
            (current_user().id,),
        )
        .fetchall()
    )


def checkout_page(errors: dict, status: int, coupon: str = ""):
    db, user = get_db(), current_user()
    items = db.execute("SELECT COUNT(*) FROM cart_items WHERE user_id = ?", (user.id,)).fetchone()[
        0
    ]
    context = {"addresses": addresses(), "has_items": bool(items)}
    try:
        _, _, quote = quote_for(db, user.id, coupon if not errors.get("coupon") else "")
    except StoreError:
        _, _, quote = quote_for(db, user.id, "")
    context["quote"] = quote
    key = request.form.get("idempotency_key") or uuid.uuid4().hex
    if errors:
        return invalid("orders/checkout.html", errors, status, key=key, **context)
    return render_template("orders/checkout.html", errors={}, values={}, key=key, **context)


@orders.get("/checkout")
@login_required
def checkout():
    return checkout_page({}, 200)


@orders.post("/checkout")
@login_required
def submit_checkout():
    form = request.form
    try:
        order_id, _ = place_order(
            get_db(),
            current_user().id,
            form.get("address_id", type=int) or 0,
            form.get("card_number", ""),
            form.get("idempotency_key", ""),
            form.get("coupon", ""),
        )
    except StoreError as error:
        return checkout_page(
            {error.field or "form": error.message}, error.status, form.get("coupon", "")
        )
    flash_message("Order placed. A confirmation email is on its way.")
    return redirect(url_for("orders.detail", order_id=order_id))


@orders.get("/orders")
@login_required
def history():
    rows = (
        get_db()
        .execute("SELECT * FROM orders WHERE user_id = ? ORDER BY id DESC", (current_user().id,))
        .fetchall()
    )
    return render_template("orders/list.html", orders=rows)


def own_order(order_id: int):
    """403 for another customer's order; staff may read any order."""
    order = get_db().execute("SELECT * FROM orders WHERE id = ?", (order_id,)).fetchone()
    if order is None:
        abort(404)
    user = current_user()
    if order["user_id"] != user.id and not user.is_staff:
        abort(403)
    return order


def detail_page(order, errors: dict | None = None, status: int = 200):
    db = get_db()
    shipment = db.execute("SELECT * FROM shipments WHERE order_id = ?", (order["id"],)).fetchone()
    context = {
        "order": order,
        "lines": db.execute(
            "SELECT * FROM order_lines WHERE order_id = ?", (order["id"],)
        ).fetchall(),
        "shipment": shipment,
        "events": db.execute(
            "SELECT * FROM shipment_events WHERE shipment_id = ? ORDER BY id", (shipment["id"],)
        ).fetchall(),
        "returns": db.execute(
            "SELECT * FROM return_requests WHERE order_id = ? ORDER BY id", (order["id"],)
        ).fetchall(),
        "can_cancel": "cancelled" in allowed_next(shipment["status"]),
        "deadline": return_deadline(db, order),
        "owner": order["user_id"] == current_user().id,
    }
    if errors:
        return invalid("orders/detail.html", errors, status, **context)
    return render_template("orders/detail.html", errors={}, values={}, **context)


@orders.get("/orders/<int:order_id>")
@login_required
def detail(order_id):
    return detail_page(own_order(order_id))


@orders.post("/orders/<int:order_id>/cancel")
@login_required
def cancel(order_id):
    order = own_order(order_id)
    if order["user_id"] != current_user().id:
        abort(403)
    try:
        with transaction():
            amount = cancel_order(get_db(), order_id)
    except StoreError as error:
        return detail_page(order, {"form": error.message}, error.status)
    flash_message(f"Order cancelled. {amount / 100:.2f} refunded.")
    return redirect(url_for("orders.detail", order_id=order_id))


@orders.route("/orders/<int:order_id>/return", methods=["GET", "POST"])
@login_required
def return_form(order_id):
    order = own_order(order_id)
    if order["user_id"] != current_user().id:
        abort(403)
    db = get_db()
    lines = [
        line for line in db.execute("SELECT * FROM order_lines WHERE order_id = ?", (order_id,))
    ]
    context = {
        "order": order,
        "lines": lines,
        "remaining": {l["id"]: returnable_quantity(l) for l in lines},
    }
    if request.method == "GET":
        return render_template("orders/return_form.html", errors={}, values={}, **context)
    quantities, errors = {}, {}
    for line in lines:
        raw = request.form.get(f"qty_{line['id']}", "0").strip() or "0"
        if not raw.isascii() or not raw.isdigit():
            errors[f"qty_{line['id']}"] = "Enter a whole number."
        else:
            quantities[line["id"]] = int(raw)
    if not errors:
        try:
            with transaction():
                request_return(db, order_id, quantities, request.form.get("reason", ""))
        except StoreError as error:
            errors = {error.field or "form": error.message}
    if errors:
        return invalid("orders/return_form.html", errors, **context)
    flash_message("Return requested. A manager will review it.")
    return redirect(url_for("orders.detail", order_id=order_id))
