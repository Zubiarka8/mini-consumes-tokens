from .accounts import accounts
from .admin import admin
from .cart import cart
from .catalog import products
from .membership import membership
from .orders import orders

BLUEPRINTS = (products, accounts, cart, membership, orders, admin)

__all__ = ["BLUEPRINTS", "accounts", "admin", "cart", "membership", "orders", "products"]
