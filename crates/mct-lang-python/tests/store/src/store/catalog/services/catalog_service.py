"""Catalog management: products, categories, brands and variants."""

from __future__ import annotations

from typing import Any

from store.catalog.models.brand import Brand
from store.catalog.models.category import Category
from store.catalog.models.product import Product, ProductStatus
from store.catalog.models.variant import ProductVariant
from store.catalog.repositories.catalog_repositories import (
    BrandRepository,
    CategoryRepository,
    ProductRepository,
)
from store.catalog.services.product_factory import ProductFactory
from store.common.clock import Clock
from store.common.errors import ConflictError, InvalidStateError, ValidationError
from store.common.events import EventBus
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.common.text import slugify
from store.common.validation import require_non_empty, require_sku

UPDATABLE_FIELDS = frozenset({"name", "description", "category_id", "brand_id", "tags"})


class CatalogService:
    def __init__(
        self,
        products: ProductRepository,
        categories: CategoryRepository,
        brands: BrandRepository,
        ids: IdGenerator,
        clock: Clock,
        events: EventBus | None = None,
    ) -> None:
        self._products = products
        self._categories = categories
        self._brands = brands
        self._ids = ids
        self._clock = clock
        self._events = events

    def create_category(self, name: str, parent_id: str | None = None) -> Category:
        name = require_non_empty(name, "category name")
        slug = slugify(name)
        if self._categories.find_by_slug(slug) is not None:
            raise ConflictError(f"category slug already used: {slug}")
        if parent_id is not None:
            self._categories.get(parent_id)
        category = Category(id=self._ids.next_id("cat"), name=name, slug=slug, parent_id=parent_id,
                            created_at=self._clock.now())
        return self._categories.add(category)

    def create_brand(self, name: str, *, country: str = "ES", website: str = "") -> Brand:
        name = require_non_empty(name, "brand name")
        if self._brands.find_by_name(name) is not None:
            raise ConflictError(f"brand already exists: {name}")
        brand = Brand(id=self._ids.next_id("brd"), name=name, country=country, website=website,
                      created_at=self._clock.now())
        return self._brands.add(brand)

    def create_product(self, type_name: str, *, sku: str, name: str, price: Money,
                       **extra: Any) -> Product:
        require_sku(sku)
        if self._products.find_by_sku(sku) is not None:
            raise ConflictError(f"SKU already exists: {sku}")
        category_id = extra.get("category_id")
        if category_id is not None:
            self._categories.get(category_id)
        brand_id = extra.get("brand_id")
        if brand_id is not None:
            self._brands.get(brand_id)
        product = ProductFactory.create(
            type_name, id=self._ids.next_id("prd"), sku=sku, name=require_non_empty(name, "name"),
            base_price=price, created_at=self._clock.now(), **extra,
        )
        return self._products.add(product)

    def update_product(self, product_id: str, **changes: Any) -> Product:
        product = self._products.get(product_id)
        unknown = set(changes) - UPDATABLE_FIELDS
        if unknown:
            raise ValidationError(f"fields cannot be updated: {sorted(unknown)}")
        for field_name, value in changes.items():
            setattr(product, field_name, value)
        product.touch(self._clock.now())
        return self._products.update(product)

    def change_price(self, product_id: str, new_price: Money) -> Product:
        product = self._products.get(product_id)
        if new_price.is_zero() or new_price.amount < 0:
            raise ValidationError("price must be greater than zero")
        product.base_price = new_price
        product.touch(self._clock.now())
        return self._products.update(product)

    def activate(self, product_id: str) -> Product:
        product = self._products.get(product_id)
        if product.status is ProductStatus.DISCONTINUED:
            raise InvalidStateError("a discontinued product cannot be activated")
        product.status = ProductStatus.ACTIVE
        product.touch(self._clock.now())
        return self._products.update(product)

    def discontinue(self, product_id: str) -> Product:
        product = self._products.get(product_id)
        product.status = ProductStatus.DISCONTINUED
        product.touch(self._clock.now())
        return self._products.update(product)

    def add_variant(self, product_id: str, sku: str, attributes: dict[str, str],
                    price_delta: Money | None = None) -> ProductVariant:
        product = self._products.get(product_id)
        variant = ProductVariant(id=self._ids.next_id("var"), product_id=product_id, sku=sku,
                                 attributes=dict(attributes), price_delta=price_delta,
                                 created_at=self._clock.now())
        product.variants.append(variant)
        self._products.update(product)
        return variant

    def category_path(self, category_id: str) -> list[Category]:
        """Return the chain of categories from the root down to ``category_id``."""
        chain: list[Category] = []
        current: Category | None = self._categories.get(category_id)
        while current is not None:
            chain.append(current)
            current = self._categories.find(current.parent_id) if current.parent_id else None
        chain.reverse()
        return chain

    def get_product(self, product_id: str) -> Product:
        return self._products.get(product_id)

    def get_by_sku(self, sku: str) -> Product | None:
        return self._products.find_by_sku(sku)

    def list_products(self) -> list[Product]:
        return self._products.list_all()
