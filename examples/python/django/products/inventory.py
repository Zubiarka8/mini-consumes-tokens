"""Stock changes. Callers must run these inside transaction.atomic()."""

from .models import (
    Product,
    StockMovement,
)


class InsufficientStock(Exception):
    def __init__(self, product: Product, requested: int) -> None:
        super().__init__(f"Only {product.stock} of {product.name} left; {requested} requested.")
        self.product = product
        self.requested = requested


def lock_products(product_ids: list[int]) -> dict[int, Product]:
    """Lock rows in id order so concurrent checkouts cannot deadlock."""
    rows = Product.objects.select_for_update().filter(pk__in=product_ids).order_by("pk")
    return {product.pk: product for product in rows}


def reserve_stock(product: Product, quantity: int, reference: str) -> StockMovement:
    if quantity > product.stock:
        raise InsufficientStock(product, quantity)
    return _move(product, -quantity, StockMovement.Reason.SALE, reference)


def release_stock(
    product: Product, quantity: int, reference: str, reason: str = StockMovement.Reason.CANCELLATION
) -> StockMovement:
    return _move(product, quantity, reason, reference)


def restock(product: Product, quantity: int, reference: str = "manual") -> StockMovement:
    if quantity <= 0:
        raise ValueError("Restock quantity must be positive.")
    return _move(product, quantity, StockMovement.Reason.RESTOCK, reference)


def _move(product: Product, delta: int, reason: str, reference: str) -> StockMovement:
    product.stock += delta
    product.save(update_fields=["stock"])
    return StockMovement.objects.create(
        product=product, delta=delta, reason=reason, reference=reference
    )
