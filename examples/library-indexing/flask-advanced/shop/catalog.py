"""Server-rendered product pages."""
from flask import Blueprint, abort, flash, redirect, render_template, request, url_for

from .auth import login_required
from .db import get_db
from .repository import ProductRepository

bp = Blueprint("catalog", __name__)


@bp.get("/")
def index():
    min_price = request.args.get("min_price", default=0, type=int)
    return render_template("catalog/index.html", products=ProductRepository(get_db()).all(min_price))


@bp.route("/products/<int:product_id>")
def detail(product_id):
    product = ProductRepository(get_db()).by_id(product_id)
    if product is None:
        abort(404)
    return render_template("catalog/detail.html", product=product)


@bp.route("/products/new", methods=("GET", "POST"))
@login_required
def create():
    if request.method == "POST":
        name = request.form["name"].strip()
        price_cents = request.form.get("price_cents", type=int)
        if not name or price_cents is None or price_cents < 0:
            flash("Name and a non-negative price are required.")
        else:
            product = ProductRepository(get_db()).insert(name, price_cents)
            return redirect(url_for("catalog.detail", product_id=product["id"]))
    return render_template("catalog/new.html")
