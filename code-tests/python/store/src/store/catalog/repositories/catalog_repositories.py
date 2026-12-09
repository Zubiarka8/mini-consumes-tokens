"""In-memory repositories of the catalog."""

from __future__ import annotations

from store.catalog.models.brand import Brand
from store.catalog.models.category import Category
from store.catalog.models.product import Product
from store.catalog.models.review import Review
from store.persistence.repository import InMemoryRepository


class ProductRepository(InMemoryRepository[Product]):
    entity_name = "product"

    def find_by_sku(self, sku: str) -> Product | None:
        return self.first_where(lambda product: product.sku == sku)

    def find_by_category(self, category_id: str) -> list[Product]:
        return self.find_where(lambda product: product.category_id == category_id)

    def find_by_brand(self, brand_id: str) -> list[Product]:
        return self.find_where(lambda product: product.brand_id == brand_id)


class CategoryRepository(InMemoryRepository[Category]):
    entity_name = "category"

    def find_by_slug(self, slug: str) -> Category | None:
        return self.first_where(lambda category: category.slug == slug)

    def children_of(self, parent_id: str | None) -> list[Category]:
        return self.find_where(lambda category: category.parent_id == parent_id)


class BrandRepository(InMemoryRepository[Brand]):
    entity_name = "brand"

    def find_by_name(self, name: str) -> Brand | None:
        return self.first_where(lambda brand: brand.name.lower() == name.lower())


class ReviewRepository(InMemoryRepository[Review]):
    entity_name = "review"

    def for_product(self, product_id: str) -> list[Review]:
        return self.find_where(lambda review: review.product_id == product_id)

    def by_customer(self, customer_id: str) -> list[Review]:
        return self.find_where(lambda review: review.customer_id == customer_id)
