from flask import Blueprint, abort, redirect, render_template, request, url_for

from ..db import get_db, transaction
from ..errors import StoreError
from ..services import advance_shipment, approve_return, reject_return
from ..services.inventory import move_stock
from ..services.shipping import allowed_next
from ..validation import quantity_error
from ..web import flash_message, invalid, role_required

admin = Blueprint("admin", __name__, url_prefix="/admin", template_folder="../templates")
STATUSES = ("placed", "shipped", "delivered", "cancelled")


@admin.get("/")
@role_required("support", "manager")
def dashboard(errors=None, restock_product_id=None):
    db = get_db()
    query, status = request.args.get("query", "").strip(), request.args.get("status", "")
    where, args = ["1 = 1"], []
    if query:
        where.append("(o.number LIKE ? OR u.email LIKE ?)")
        args += [f"%{query}%", f"%{query}%"]
    if status in STATUSES:
        where.append("o.status = ?")
        args.append(status)
    orders = db.execute(
        "SELECT o.*, u.email, s.status AS shipment_status FROM orders o JOIN users u ON u.id = "
        "o.user_id JOIN shipments s ON s.order_id = o.id WHERE "
        + " AND ".join(where)
        + " ORDER BY o.id DESC",
        args,
    ).fetchall()
    context = dict(
        orders=orders,
        statuses=STATUSES,
        query=query,
        filter_status=status,
        next_steps={o["id"]: allowed_next(o["shipment_status"]) for o in orders},
        products=db.execute("SELECT * FROM products ORDER BY name").fetchall(),
        returns=db.execute(
            "SELECT r.*, o.number FROM return_requests r JOIN orders o ON o.id = r.order_id "
            "WHERE r.status = 'requested' ORDER BY r.id"
        ).fetchall(),
        coupons=db.execute("SELECT * FROM coupons ORDER BY code").fetchall(),
        policies=db.execute("SELECT * FROM return_policies ORDER BY version").fetchall(),
        restock_product_id=restock_product_id,
    )
    if errors:
        return invalid("admin/dashboard.html", errors, **context)
    return render_template("admin/dashboard.html", errors={}, values={}, **context)


@admin.post("/orders/<int:order_id>/shipment")
@role_required("support", "manager")
def move_shipment(order_id):
    try:
        with transaction():
            advance_shipment(get_db(), order_id, request.form.get("status", ""), "Updated by staff")
    except StoreError as error:
        return invalid("admin/error.html", {"form": error.message}, error.status)
    flash_message("Shipment updated.")
    return redirect(url_for("admin.dashboard"))


@admin.post("/products/<int:product_id>/restock")
@role_required("manager")
def restock(product_id):
    message = quantity_error(request.form.get("quantity", ""), maximum=1000)
    if message:
        return dashboard(errors={"quantity": message}, restock_product_id=product_id)
    try:
        with transaction():
            move_stock(get_db(), product_id, int(request.form["quantity"]), "restock", "admin")
    except StoreError as error:
        return invalid("admin/error.html", {"quantity": error.message}, 404)
    flash_message("Stock updated.")
    return redirect(url_for("admin.dashboard"))


@admin.post("/returns/<int:request_id>/<decision>")
@role_required("manager")
def decide_return(request_id, decision):
    if decision not in ("approve", "reject"):
        abort(404)
    try:
        with transaction():
            if decision == "approve":
                approve_return(get_db(), request_id)
            else:
                reject_return(get_db(), request_id)
    except StoreError as error:
        return invalid("admin/error.html", {"form": error.message}, error.status)
    flash_message(f"Return {decision}d.")
    return redirect(url_for("admin.dashboard"))


@admin.post("/coupons/<int:coupon_id>/toggle")
@role_required("manager")
def toggle_coupon(coupon_id):
    with transaction():
        get_db().execute("UPDATE coupons SET is_active = 1 - is_active WHERE id = ?", (coupon_id,))
    return redirect(url_for("admin.dashboard"))


@admin.post("/policies/<int:version>/activate")
@role_required("manager")
def activate_policy(version):
    db = get_db()
    with transaction():
        if (
            db.execute("SELECT 1 FROM return_policies WHERE version = ?", (version,)).fetchone()
            is None
        ):
            abort(404)
        db.execute("UPDATE return_policies SET is_active = (version = ?)", (version,))
    flash_message(f"Return policy v{version} is now active.")
    return redirect(url_for("admin.dashboard"))
