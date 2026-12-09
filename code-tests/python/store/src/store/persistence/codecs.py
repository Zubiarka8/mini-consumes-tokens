"""Entity codecs: conversion between entities and plain JSON records."""

from __future__ import annotations

from abc import ABC, abstractmethod
from datetime import datetime
from typing import Any, Generic, TypeVar

from store.catalog.models.brand import Brand
from store.catalog.models.category import Category
from store.inventory.models import StockItem, Warehouse

E = TypeVar("E")


class EntityCodec(ABC, Generic[E]):
    @abstractmethod
    def encode(self, entity: E) -> dict[str, Any]:
        """Return a JSON-compatible record."""

    @abstractmethod
    def decode(self, record: dict[str, Any]) -> E:
        """Rebuild an entity from a record."""


class BrandCodec(EntityCodec[Brand]):
    def encode(self, entity: Brand) -> dict[str, Any]:
        return {"id": entity.id, "name": entity.name, "country": entity.country,
                "website": entity.website, "created_at": entity.created_at.isoformat()}

    def decode(self, record: dict[str, Any]) -> Brand:
        return Brand(id=record["id"], name=record["name"], country=record["country"],
                     website=record["website"],
                     created_at=datetime.fromisoformat(record["created_at"]))


class CategoryCodec(EntityCodec[Category]):
    def encode(self, entity: Category) -> dict[str, Any]:
        return {"id": entity.id, "name": entity.name, "slug": entity.slug,
                "parent_id": entity.parent_id, "created_at": entity.created_at.isoformat()}

    def decode(self, record: dict[str, Any]) -> Category:
        return Category(id=record["id"], name=record["name"], slug=record["slug"],
                        parent_id=record["parent_id"],
                        created_at=datetime.fromisoformat(record["created_at"]))


class WarehouseCodec(EntityCodec[Warehouse]):
    def encode(self, entity: Warehouse) -> dict[str, Any]:
        return {"id": entity.id, "name": entity.name, "city": entity.city,
                "active": entity.active, "created_at": entity.created_at.isoformat()}

    def decode(self, record: dict[str, Any]) -> Warehouse:
        return Warehouse(id=record["id"], name=record["name"], city=record["city"],
                         active=record["active"],
                         created_at=datetime.fromisoformat(record["created_at"]))


class StockItemCodec(EntityCodec[StockItem]):
    def encode(self, entity: StockItem) -> dict[str, Any]:
        return {"id": entity.id, "warehouse_id": entity.warehouse_id, "sku": entity.sku,
                "on_hand": entity.on_hand, "reserved": entity.reserved,
                "created_at": entity.created_at.isoformat()}

    def decode(self, record: dict[str, Any]) -> StockItem:
        return StockItem(id=record["id"], warehouse_id=record["warehouse_id"], sku=record["sku"],
                         on_hand=record["on_hand"], reserved=record["reserved"],
                         created_at=datetime.fromisoformat(record["created_at"]))
