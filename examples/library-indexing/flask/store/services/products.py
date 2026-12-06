from decimal import Decimal
from store.models import Product

PRODUCTS = (
    Product(id=1, name="Notebook", price=Decimal("5.00")),
    Product(id=2, name="Pencil", price=Decimal("2.00")),
)

def list_products(query=""):
    term = query.strip().casefold()
    return [product for product in PRODUCTS if term in product.name.casefold()]

def find_product(product_id):
    return next((product for product in PRODUCTS if product.id == product_id), None)
