from flask import Blueprint, abort, current_app, redirect, render_template, request, url_for

from ..db import get_db, transaction
from ..errors import StoreError
from ..services import favorite_ids, find_product, search_products, set_favorite
from ..services.favorites import favorite_products
from ..services.products import cover_images, list_categories, list_images
from ..web import current_user, invalid, login_required, safe_next

products = Blueprint("products", __name__, template_folder="../templates")


@products.get("/")
def home():
    return redirect(url_for("products.product_list"))


@products.get("/products")
def product_list():
    db = get_db()
    query = request.args.get("query", "")
    page = search_products(
        db,
        query=query,
        category=request.args.get("category", ""),
        in_stock=request.args.get("in_stock") == "1",
        sort=request.args.get("sort", "name"),
        page=request.args.get("page", 1, type=int),
        page_size=current_app.config["PAGE_SIZE"],
    )
    user = current_user()
    return render_template(
        "products/list.html",
        page=page,
        query=query,
        categories=list_categories(db),
        covers=cover_images(db, [p.id for p in page.items]),
        favorites=favorite_ids(db, user.id if user else None),
    )


@products.get("/products/<int:product_id>")
def product_detail(product_id):
    return detail_page(product_id)


def detail_page(product_id, errors=None, status=200):
    db = get_db()
    product = find_product(db, product_id)
    if product is None:
        abort(404)
    user = current_user()
    context = {
        "product": product,
        "images": list_images(db, product_id),
        "favorites": favorite_ids(db, user.id if user else None),
    }
    if errors:
        return invalid("products/detail.html", errors, status, **context)
    return render_template("products/detail.html", errors={}, values={}, **context)


@products.post("/products/<int:product_id>/favorite")
@login_required
def toggle_favorite(product_id):
    db = get_db()
    try:
        with transaction():
            set_favorite(db, current_user().id, product_id, request.form.get("action") == "add")
    except StoreError as error:
        abort(404, error.message)
    return redirect(safe_next(request.form.get("next")))


@products.get("/favorites")
@login_required
def favorites():
    db = get_db()
    rows = favorite_products(db, current_user().id)
    return render_template(
        "products/favorites.html",
        rows=rows,
        covers=cover_images(db, [row["id"] for row in rows]),
    )
