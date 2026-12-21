from flask import Blueprint, abort, redirect, render_template, request, url_for

from ..db import get_db, transaction
from ..errors import StoreError
from ..services import add_item, cart_lines, update_item
from ..services.pricing import price_quote
from .catalog import detail_page
from ..web import active_cart, current_user, flash_message, invalid, safe_next

cart = Blueprint("cart", __name__, template_folder="../templates")


def user_id():
    user = current_user()
    return user.id if user else None


def show_cart(errors: dict | None = None, status: int = 200):
    db, items = get_db(), active_cart()
    lines = cart_lines(db, items)
    quote = price_quote(db, sum(line["total"] for line in lines), user_id())
    if errors:
        return invalid("cart/cart.html", errors, status, lines=lines, quote=quote)
    return render_template("cart/cart.html", lines=lines, quote=quote, errors={}, values={})


@cart.get("/cart")
def view_cart():
    return show_cart()


def apply(change, error_page):
    try:
        with transaction():
            change()
    except StoreError as error:
        return error_page({error.field or "form": error.message}, error.status)
    return None


@cart.post("/cart/add")
def add():
    product_id = request.form.get("product_id", type=int)
    if product_id is None:
        abort(400)
    db = get_db()

    def change():
        add_item(db, active_cart(), user_id(), product_id, request.form.get("quantity", "1"))

    def failed(errors, status):
        return detail_page(product_id, errors, status)

    result = apply(change, failed)
    if result:
        return result
    flash_message("Added to your cart.")
    return redirect(safe_next(request.form.get("next") or url_for("cart.view_cart")))


@cart.post("/cart/update")
def update():
    product_id = request.form.get("product_id", type=int)
    if product_id is None:
        abort(400)
    db = get_db()
    result = apply(
        lambda: update_item(
            db, active_cart(), user_id(), product_id, request.form.get("quantity", "")
        ),
        lambda errors, status: show_cart(
            {f"quantity_{product_id}": next(iter(errors.values()))}, status
        ),
    )
    return result or redirect(url_for("cart.view_cart"))


@cart.post("/cart/remove")
def remove():
    product_id = request.form.get("product_id", type=int)
    if product_id is None:
        abort(400)
    active_cart().set(product_id, 0)
    return redirect(url_for("cart.view_cart"))


@cart.post("/cart/empty")
def empty():
    active_cart().clear()
    flash_message("Your cart is empty.")
    return redirect(url_for("cart.view_cart"))
