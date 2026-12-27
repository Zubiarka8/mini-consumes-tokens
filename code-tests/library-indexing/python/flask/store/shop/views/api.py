"""A JSON API over the catalog: one class-based view behind two URL rules."""

from flask import abort, request
from flask.views import MethodView

from ..db import get_db, transaction
from ..errors import StoreError
from ..services.products import ProductRepository
from ..web import current_user


class ProductApi(MethodView):
    init_every_request = False

    def get(self, product_id: int | None = None):
        products = ProductRepository(get_db())
        if product_id is None:
            return products.all(request.args.get("min_price", default=0, type=int))
        product = products.by_id(product_id)
        if product is None:
            abort(404)
        return product

    def post(self):
        """Managers add a product with no stock; stock only changes through movements."""
        user = current_user()
        if user is None or user.role != "manager":
            abort(403)
        body = request.get_json(silent=True)
        body = body if isinstance(body, dict) else {}
        try:
            with transaction():
                product = ProductRepository(get_db()).insert(
                    body.get("name"), body.get("price_cents"), body.get("category")
                )
        except StoreError as error:
            return {"errors": {error.field: error.message}}, error.status
        return product, 201


def register_api(app) -> None:
    view = ProductApi.as_view("product_api")
    app.add_url_rule("/api/products", view_func=view, methods=["GET", "POST"])
    app.add_url_rule("/api/products/<int:product_id>", view_func=view, methods=["GET"])
