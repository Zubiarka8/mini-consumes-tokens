from flask import Blueprint, abort, render_template, request
from store.services.products import find_product, list_products

products = Blueprint("products", __name__, template_folder="templates", static_folder="static")

@products.get("/products")
def product_list():
    query = request.args.get("query", "")
    return render_template("products/list.html", products=list_products(query), query=query)

@products.get("/products/<int:product_id>")
def product_detail(product_id):
    product = find_product(product_id)
    if product is None:
        abort(404)
    return render_template("products/detail.html", product=product)
