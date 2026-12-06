"""Cart operations with availability validation."""

from __future__ import annotations

from store.carts.models import Cart, CartItem, CartStatus
from store.catalog.models.product import Product
from store.catalog.services.catalog_service import CatalogService
from store.common.clock import Clock
from store.common.errors import InsufficientStockError, InvalidStateError, ValidationError
from store.common.identifiers import IdGenerator
from store.constants import MAX_CART_LINE_QUANTITY
from store.inventory.inventory_service import InventoryService
from store.persistence.repository import InMemoryRepository
from store.pricing.discounts import PricingContext, PricingLine
from store.pricing.pricing_engine import PriceBreakdown, PricingEngine


class CartRepository(InMemoryRepository[Cart]):
    entity_name = "cart"

    def open_cart_of(self, customer_id: str) -> Cart | None:
        return self.first_where(
            lambda cart: cart.customer_id == customer_id and cart.status is CartStatus.OPEN
        )


class CartService:
    def __init__(self, carts: CartRepository, catalog: CatalogService, inventory: InventoryService,
                 pricing: PricingEngine, ids: IdGenerator, clock: Clock) -> None:
        self._carts = carts
        self._catalog = catalog
        self._inventory = inventory
        self._pricing = pricing
        self._ids = ids
        self._clock = clock

    def get_or_create(self, customer_id: str) -> Cart:
        existing = self._carts.open_cart_of(customer_id)
        if existing is not None:
            return existing
        cart = Cart(id=self._ids.next_id("crt"), customer_id=customer_id,
                    created_at=self._clock.now())
        return self._carts.add(cart)

    def get(self, cart_id: str) -> Cart:
        return self._carts.get(cart_id)

    def add_item(self, cart_id: str, product_id: str, quantity: int = 1,
                 *, variant_id: str | None = None) -> Cart:
        cart = self._carts.get(cart_id)
        cart.ensure_open()
        product = self._catalog.get_product(product_id)
        if not product.is_sellable:
            raise InvalidStateError(f"{product.name} is not on sale")
        current = cart.find_item(product_id, variant_id)
        wanted = quantity + (current.quantity if current else 0)
        self._validate_quantity(product, wanted)
        if current is not None:
            current.quantity = wanted
        else:
            cart.items.append(self._build_item(product, quantity, variant_id))
        return self._save(cart)

    def set_quantity(self, cart_id: str, product_id: str, quantity: int,
                     *, variant_id: str | None = None) -> Cart:
        cart = self._carts.get(cart_id)
        cart.ensure_open()
        item = cart.get_item(product_id, variant_id)
        if quantity == 0:
            cart.items.remove(item)
        else:
            self._validate_quantity(self._catalog.get_product(product_id), quantity)
            item.quantity = quantity
        return self._save(cart)

    def remove_item(self, cart_id: str, product_id: str, variant_id: str | None = None) -> Cart:
        cart = self._carts.get(cart_id)
        cart.ensure_open()
        cart.items.remove(cart.get_item(product_id, variant_id))
        return self._save(cart)

    def clear(self, cart_id: str) -> Cart:
        cart = self._carts.get(cart_id)
        cart.items.clear()
        cart.coupon_codes.clear()
        return self._save(cart)

    def apply_coupon(self, cart_id: str, code: str) -> PriceBreakdown:
        cart = self._carts.get(cart_id)
        cart.ensure_open()
        code = code.upper()
        if code not in cart.coupon_codes:
            cart.coupon_codes.append(code)
        try:
            return self.totals(cart_id)
        except Exception:
            cart.coupon_codes.remove(code)
            raise

    def totals(self, cart_id: str) -> PriceBreakdown:
        cart = self._carts.get(cart_id)
        return self._pricing.price(self.pricing_context(cart))

    def pricing_context(self, cart: Cart) -> PricingContext:
        lines = [PricingLine(item.sku, item.unit_price, item.quantity, item.category_id,
                             self._catalog.get_product(item.product_id).default_tax_rate)
                 for item in cart.items]
        return PricingContext(lines, list(cart.coupon_codes), cart.customer_id)

    def mark_checked_out(self, cart_id: str) -> Cart:
        cart = self._carts.get(cart_id)
        cart.status = CartStatus.CHECKED_OUT
        return self._carts.update(cart)

    def _validate_quantity(self, product: Product, quantity: int) -> None:
        if not 1 <= quantity <= MAX_CART_LINE_QUANTITY:
            raise ValidationError(f"quantity must be between 1 and {MAX_CART_LINE_QUANTITY}")
        if product.tracks_stock:
            available = self._inventory.available(product.sku)
            if available < quantity:
                raise InsufficientStockError(product.sku, quantity, available)

    def _build_item(self, product: Product, quantity: int, variant_id: str | None) -> CartItem:
        return CartItem(product_id=product.id, sku=product.sku, name=product.name,
                        unit_price=product.price_for(variant_id), quantity=quantity,
                        variant_id=variant_id, requires_shipping=product.requires_shipping,
                        weight_grams=product.unit_weight_grams, category_id=product.category_id)

    def _save(self, cart: Cart) -> Cart:
        cart.touch(self._clock.now())
        return self._carts.update(cart)
