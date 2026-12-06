"""Product search, filtering and sorting."""

from __future__ import annotations

from collections.abc import Callable, Iterator
from dataclasses import dataclass, field
from enum import Enum

from store.catalog.models.product import Product, ProductKind
from store.catalog.repositories.catalog_repositories import ProductRepository
from store.common.money import Money
from store.common.pagination import Page, paginate


class SortOrder(Enum):
    NAME = "name"
    PRICE_ASCENDING = "price_asc"
    PRICE_DESCENDING = "price_desc"
    RATING = "rating"


@dataclass
class ProductFilter:
    text: str | None = None
    category_id: str | None = None
    brand_id: str | None = None
    min_price: Money | None = None
    max_price: Money | None = None
    kinds: set[ProductKind] = field(default_factory=set)
    tags: set[str] = field(default_factory=set)
    sellable_only: bool = True

    def matches(self, product: Product) -> bool:
        if self.sellable_only and not product.is_sellable:
            return False
        if self.text and not product.matches_text(self.text):
            return False
        if self.category_id and product.category_id != self.category_id:
            return False
        if self.brand_id and product.brand_id != self.brand_id:
            return False
        if self.min_price and product.base_price < self.min_price:
            return False
        if self.max_price and product.base_price > self.max_price:
            return False
        if self.kinds and product.kind not in self.kinds:
            return False
        return not self.tags or self.tags <= product.tags


def _sort_key(order: SortOrder) -> Callable[[Product], object]:
    if order is SortOrder.PRICE_ASCENDING or order is SortOrder.PRICE_DESCENDING:
        return lambda product: product.base_price.amount
    if order is SortOrder.RATING:
        return lambda product: product.average_rating or 0.0
    return lambda product: product.name.lower()


class SearchService:
    def __init__(self, products: ProductRepository) -> None:
        self._products = products

    def iter_matches(self, criteria: ProductFilter) -> Iterator[Product]:
        for product in self._products.list_all():
            if criteria.matches(product):
                yield product

    def search(self, criteria: ProductFilter, order: SortOrder = SortOrder.NAME) -> list[Product]:
        reverse = order in (SortOrder.PRICE_DESCENDING, SortOrder.RATING)
        return sorted(self.iter_matches(criteria), key=_sort_key(order), reverse=reverse)

    def search_page(self, criteria: ProductFilter, number: int = 1, size: int = 10,
                    order: SortOrder = SortOrder.NAME) -> Page[Product]:
        return paginate(self.search(criteria, order), number, size)

    def count_by_kind(self) -> dict[ProductKind, int]:
        counts: dict[ProductKind, int] = {}
        for product in self._products.list_all():
            counts[product.kind] = counts.get(product.kind, 0) + 1
        return counts
