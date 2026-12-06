"""A JSON API as a class-based view: one `MethodView`, two URL rules."""
from flask import abort, request
from flask.views import MethodView

from .db import get_db
from .repository import ProductRepository


class ProductApi(MethodView):
    init_every_request = False

    def get(self, product_id=None):
        products = ProductRepository(get_db())
        if product_id is None:
            return products.all()
        product = products.by_id(product_id)
        if product is None:
            abort(404)
        return product

    def post(self):
        body = request.get_json(silent=True) or {}
        if not isinstance(body.get("name"), str) or not isinstance(body.get("price_cents"), int):
            abort(422)
        return ProductRepository(get_db()).insert(body["name"], body["price_cents"]), 201


def register_api(app):
    view = ProductApi.as_view("product_api")
    app.add_url_rule("/api/products", view_func=view, methods=["GET", "POST"])
    app.add_url_rule("/api/products/<int:product_id>", view_func=view, methods=["GET"])
