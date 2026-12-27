"""Guest and signed-in carts. Guest carts are referenced by id from the session."""

from dataclasses import dataclass
from decimal import Decimal

from django.db import transaction

from products.models import Product
from promotions.rules import active_membership

from .models import (
    Cart,
    CartItem,
)

SESSION_KEY = "cart_id"
MAX_QUANTITY = 10


class CartError(Exception):
    pass


@dataclass(frozen=True)
class CartSummary:
    items: list[CartItem]
    subtotal: Decimal

    @property
    def count(self) -> int:
        return sum(item.quantity for item in self.items)


def get_cart(request, create: bool = True) -> Cart | None:
    if request.user.is_authenticated:
        if create:
            return Cart.objects.get_or_create(user=request.user)[0]
        return Cart.objects.filter(user=request.user).first()
    cart = Cart.objects.filter(pk=request.session.get(SESSION_KEY), user=None).first()
    if cart is None and create:
        cart = Cart.objects.create()
        request.session[SESSION_KEY] = cart.pk
    return cart


def summarize(cart: Cart | None) -> CartSummary:
    items = list(cart.items.select_related("product").order_by("product__name")) if cart else []
    return CartSummary(items=items, subtotal=sum((item.line_total for item in items), Decimal("0")))


def add_item(cart: Cart, product: Product, quantity: int = 1, user=None) -> CartItem:
    if not product.is_active:
        raise CartError(f"{product.name} is no longer sold.")
    if product.members_only and active_membership(user or cart.user) is None:
        raise CartError(f"{product.name} is available to premium members only.")
    item, _ = CartItem.objects.get_or_create(cart=cart, product=product, defaults={"quantity": 0})
    return set_quantity(item, item.quantity + quantity)


def set_quantity(item: CartItem, quantity: int) -> CartItem:
    if quantity <= 0:
        item.delete()
        return item
    quantity = min(quantity, MAX_QUANTITY)
    if quantity > item.product.stock:
        raise CartError(f"Only {item.product.stock} of {item.product.name} in stock.")
    item.quantity = quantity
    item.save(update_fields=["quantity"])
    return item


def empty_cart(cart: Cart) -> int:
    deleted, _ = cart.items.all().delete()
    return deleted


@transaction.atomic
def merge_carts(source: Cart, target: Cart) -> Cart:
    """Move every guest line into `target`, capping each quantity at stock and MAX_QUANTITY."""
    for item in source.items.select_related("product"):
        line, _ = CartItem.objects.get_or_create(
            cart=target, product=item.product, defaults={"quantity": 0}
        )
        line.quantity = min(line.quantity + item.quantity, MAX_QUANTITY, item.product.stock)
        if line.quantity:
            line.save(update_fields=["quantity"])
        else:
            line.delete()
    source.delete()
    return target


def merge_session_cart(request, user) -> Cart | None:
    guest = Cart.objects.filter(pk=request.session.pop(SESSION_KEY, None), user=None).first()
    if guest is None:
        return None
    target, _ = Cart.objects.get_or_create(user=user)
    return merge_carts(guest, target)
