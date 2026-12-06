"""Builds concrete product types from a kind name."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any, ClassVar

from store.catalog.models.product import (
    DigitalBook,
    DigitalProduct,
    DigitalSubscription,
    FragileProduct,
    PerishableProduct,
    PhysicalProduct,
    Product,
    ServiceProduct,
)
from store.common.errors import ValidationError

ProductBuilder = Callable[..., Product]


class ProductFactory:
    """Registry mapping type names to product classes."""

    _registry: ClassVar[dict[str, type[Product]]] = {}

    @classmethod
    def register(cls, type_name: str) -> Callable[[type[Product]], type[Product]]:
        def decorator(product_class: type[Product]) -> type[Product]:
            cls._registry[type_name] = product_class
            return product_class

        return decorator

    @classmethod
    def create(cls, type_name: str, **fields: Any) -> Product:
        product_class = cls._registry.get(type_name)
        if product_class is None:
            raise ValidationError(f"unknown product type: {type_name}")
        return product_class(**fields)

    @classmethod
    def known_types(cls) -> list[str]:
        return sorted(cls._registry)


for _name, _class in (
    ("physical", PhysicalProduct),
    ("fragile", FragileProduct),
    ("perishable", PerishableProduct),
    ("digital", DigitalProduct),
    ("book", DigitalBook),
    ("subscription", DigitalSubscription),
    ("service", ServiceProduct),
):
    ProductFactory.register(_name)(_class)
