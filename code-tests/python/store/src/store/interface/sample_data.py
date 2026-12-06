"""Generates local sample data for demonstrations and tests."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import date, timedelta
from decimal import Decimal

from store.application import StoreApplication
from store.common.money import Money
from store.customers.models.preferences import Preferences
from store.pricing.discounts import (
    CompositeDiscount,
    CompositionMode,
    FixedAmountDiscount,
    PercentageDiscount,
    QuantityDiscount,
)


@dataclass
class SampleData:
    """Identifiers of the objects created by :func:`seed_sample_data`."""

    products: dict[str, str] = field(default_factory=dict)
    customers: dict[str, str] = field(default_factory=dict)
    warehouses: list[str] = field(default_factory=list)
    categories: dict[str, str] = field(default_factory=dict)


def seed_sample_data(app: StoreApplication) -> SampleData:
    data = SampleData()
    _seed_catalog(app, data)
    _seed_inventory(app, data)
    _seed_customers(app, data)
    _seed_pricing(app)
    return data


def _seed_catalog(app: StoreApplication, data: SampleData) -> None:
    catalog = app.catalog
    home = catalog.create_category("Home and Kitchen")
    books = catalog.create_category("Books")
    food = catalog.create_category("Food", parent_id=home.id)
    data.categories.update({"home": home.id, "books": books.id, "food": food.id})
    acme = catalog.create_brand("Acme", country="US")
    nordic = catalog.create_brand("Nordic Goods", country="SE")

    specs = [
        ("lamp", "physical", "HOM-1001", "Desk lamp", "24.90",
         {"weight_grams": 800, "category_id": home.id, "brand_id": nordic.id, "tags": {"light"}}),
        ("vase", "fragile", "HOM-1002", "Glass vase", "39.00",
         {"weight_grams": 1200, "category_id": home.id, "brand_id": nordic.id,
          "packaging_note": "Double box"}),
        ("cheese", "perishable", "FOO-2001", "Aged cheese", "12.50",
         {"weight_grams": 400, "category_id": food.id, "shelf_life_days": 30,
          "produced_on": date(2026, 1, 1)}),
        ("novel", "book", "BOK-3001", "Indexing Adventures", "9.99",
         {"category_id": books.id, "author": "A. Writer", "isbn": "9780000000001",
          "pages": 320, "file_size_mb": 2.4}),
        ("magazine", "subscription", "SUB-4001", "Tech Weekly", "4.99",
         {"billing_period_days": 7, "renewal_discount_percent": 10, "brand_id": acme.id}),
        ("repair", "service", "SRV-5001", "Lamp repair", "35.00",
         {"duration_minutes": 45, "on_site": True}),
    ]
    for key, type_name, sku, name, price, extra in specs:
        product = catalog.create_product(type_name, sku=sku, name=name, price=Money.of(price),
                                         **extra)
        catalog.activate(product.id)
        data.products[key] = product.id
    catalog.add_variant(data.products["lamp"], "HOM-1001-B", {"colour": "black"},
                        Money.of("2.00"))


def _seed_inventory(app: StoreApplication, data: SampleData) -> None:
    madrid = app.inventory.add_warehouse("Madrid hub", "Madrid")
    bilbao = app.inventory.add_warehouse("Bilbao depot", "Bilbao")
    data.warehouses.extend([madrid.id, bilbao.id])
    for sku, madrid_qty, bilbao_qty in (("HOM-1001", 10, 5), ("HOM-1002", 4, 2), ("FOO-2001", 20, 0)):
        app.inventory.receive(madrid.id, sku, madrid_qty)
        if bilbao_qty:
            app.inventory.receive(bilbao.id, sku, bilbao_qty)


def _seed_customers(app: StoreApplication, data: SampleData) -> None:
    ana = app.customers.register("ana@example.com", "Ana", "Lopez",
                                 preferences=Preferences(marketing_opt_in=True))
    app.customers.add_address(ana.id, "Home", "1 Main Street", "Madrid", "28001")
    app.customers.deposit(ana.id, Money.of("100"))
    ben = app.customers.register("ben@example.com", "Ben", "Smith")
    app.customers.add_address(ben.id, "Office", "9 Harbour Road", "Bilbao", "48001")
    data.customers.update({"ana": ana.id, "ben": ben.id})
    app.authentication.register_user("ana", "Secret123", customer_id=ana.id)
    app.authentication.register_user("admin", "Admin1234", roles={"admin"})


def _seed_pricing(app: StoreApplication) -> None:
    now = app.clock.now()
    app.coupons.create_coupon("WELCOME10", PercentageDiscount("Welcome", Decimal("10")))
    app.coupons.create_coupon("TAKE5", FixedAmountDiscount("Five off", Money.of("5")),
                              min_subtotal=Money.of("20"))
    bundle = CompositeDiscount("Bundle", [
        QuantityDiscount("Bulk lamps", 3, Decimal("15")),
        PercentageDiscount("Loyalty", Decimal("5")),
    ], CompositionMode.BEST_OF)
    app.coupons.create_coupon("BUNDLE", bundle, usage_limit=2)
    app.coupons.create_promotion("Spring sale", PercentageDiscount("Spring", Decimal("2")),
                                 now - timedelta(days=1), now + timedelta(days=30))
