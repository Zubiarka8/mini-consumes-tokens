"""Product hierarchy: physical, digital and service products."""

from __future__ import annotations

from abc import ABC, abstractmethod
from dataclasses import dataclass, field
from datetime import date, timedelta
from enum import Enum

from store.catalog.models.variant import ProductVariant
from store.common.entities import AuditedEntity
from store.common.errors import NotFoundError
from store.common.money import Money
from store.constants import DEFAULT_TAX_RATE


class ProductKind(str, Enum):
    PHYSICAL = "physical"
    DIGITAL = "digital"
    SERVICE = "service"


class ProductStatus(str, Enum):
    DRAFT = "draft"
    ACTIVE = "active"
    DISCONTINUED = "discontinued"


class TaxCategory(str, Enum):
    STANDARD = "standard"
    REDUCED = "reduced"
    EXEMPT = "exempt"


@dataclass(kw_only=True)
class Product(AuditedEntity, ABC):
    """Common data and behaviour of everything the store sells."""

    sku: str
    name: str
    base_price: Money
    description: str = ""
    category_id: str | None = None
    brand_id: str | None = None
    status: ProductStatus = ProductStatus.DRAFT
    tags: set[str] = field(default_factory=set)
    variants: list[ProductVariant] = field(default_factory=list)
    average_rating: float | None = None

    default_tax_category = TaxCategory.STANDARD
    default_tax_rate = DEFAULT_TAX_RATE

    @property
    @abstractmethod
    def kind(self) -> ProductKind:
        """The broad family this product belongs to."""

    @property
    @abstractmethod
    def requires_shipping(self) -> bool:
        """Whether a parcel must be sent to deliver it."""

    @abstractmethod
    def describe(self) -> str:
        """One-line human-readable description."""

    @property
    def is_sellable(self) -> bool:
        return self.status is ProductStatus.ACTIVE

    @property
    def tracks_stock(self) -> bool:
        return self.requires_shipping

    @property
    def unit_weight_grams(self) -> int:
        return 0

    def tax_category(self) -> TaxCategory:
        return self.default_tax_category

    def find_variant(self, variant_id: str) -> ProductVariant:
        for variant in self.variants:
            if variant.id == variant_id:
                return variant
        raise NotFoundError("variant", variant_id)

    def price_for(self, variant_id: str | None = None) -> Money:
        if variant_id is None:
            return self.base_price
        return self.find_variant(variant_id).apply_to(self.base_price)

    def handling_fee(self) -> Money:
        return Money.zero(self.base_price.currency)

    def matches_text(self, text: str) -> bool:
        needle = text.lower()
        return needle in self.name.lower() or needle in self.description.lower() or any(
            needle in tag.lower() for tag in self.tags
        )


@dataclass(kw_only=True)
class PhysicalProduct(Product):
    weight_grams: int = 0
    dimensions_cm: tuple[int, int, int] = (10, 10, 10)

    @property
    def kind(self) -> ProductKind:
        return ProductKind.PHYSICAL

    @property
    def requires_shipping(self) -> bool:
        return True

    @property
    def unit_weight_grams(self) -> int:
        return self.weight_grams

    @property
    def volume_cm3(self) -> int:
        length, width, height = self.dimensions_cm
        return length * width * height

    def describe(self) -> str:
        return f"{self.name} ({self.weight_grams} g)"


@dataclass(kw_only=True)
class FragileProduct(PhysicalProduct):
    packaging_note: str = "Handle with care"
    handling_surcharge: Money | None = None

    def handling_fee(self) -> Money:
        if self.handling_surcharge is not None:
            return self.handling_surcharge
        return Money.of("2.50", self.base_price.currency)

    @property
    def unit_weight_grams(self) -> int:
        return self.weight_grams + 150

    def describe(self) -> str:
        return f"{super().describe()} - fragile: {self.packaging_note}"


@dataclass(kw_only=True)
class PerishableProduct(PhysicalProduct):
    shelf_life_days: int = 7
    produced_on: date | None = None

    default_tax_category = TaxCategory.REDUCED

    def expires_on(self) -> date | None:
        if self.produced_on is None:
            return None
        return self.produced_on + timedelta(days=self.shelf_life_days)

    def is_expired(self, today: date) -> bool:
        expiry = self.expires_on()
        return expiry is not None and today > expiry

    def describe(self) -> str:
        return f"{super().describe()} - perishable ({self.shelf_life_days} days)"


@dataclass(kw_only=True)
class DigitalProduct(Product):
    download_url: str = ""
    file_size_mb: float = 0.0

    @property
    def kind(self) -> ProductKind:
        return ProductKind.DIGITAL

    @property
    def requires_shipping(self) -> bool:
        return False

    def describe(self) -> str:
        return f"{self.name} (digital, {self.file_size_mb:.1f} MB)"


@dataclass(kw_only=True)
class DigitalBook(DigitalProduct):
    author: str = ""
    isbn: str = ""
    pages: int = 0

    default_tax_category = TaxCategory.REDUCED

    def describe(self) -> str:
        return f"{super().describe()} by {self.author}"


@dataclass(kw_only=True)
class DigitalSubscription(DigitalProduct):
    billing_period_days: int = 30
    renewal_discount_percent: int = 0

    def renewal_price(self) -> Money:
        if self.renewal_discount_percent == 0:
            return self.base_price
        discount = self.base_price.percentage(self.renewal_discount_percent)  # type: ignore[arg-type]
        return self.base_price - discount

    def describe(self) -> str:
        return f"{self.name} subscription every {self.billing_period_days} days"


@dataclass(kw_only=True)
class ServiceProduct(Product):
    duration_minutes: int = 60
    on_site: bool = False

    @property
    def kind(self) -> ProductKind:
        return ProductKind.SERVICE

    @property
    def requires_shipping(self) -> bool:
        return False

    def describe(self) -> str:
        place = "on site" if self.on_site else "remote"
        return f"{self.name} ({self.duration_minutes} min, {place})"
