"""Composition root: builds every repository and service once."""

from __future__ import annotations

import sys
from dataclasses import dataclass
from typing import TextIO

from store.carts.cart_service import CartRepository, CartService
from store.catalog.repositories.catalog_repositories import (
    BrandRepository,
    CategoryRepository,
    ProductRepository,
    ReviewRepository,
)
from store.catalog.services.catalog_service import CatalogService
from store.catalog.services.review_service import ReviewService
from store.catalog.services.search_service import SearchService
from store.common.clock import Clock, SystemClock
from store.common.events import ORDER_CANCELLED, ORDER_PLACED, ORDER_SHIPPED, Event, EventBus
from store.common.identifiers import IdGenerator
from store.configuration import StoreConfiguration
from store.customers.repositories.customer_repository import CustomerRepository
from store.customers.services.customer_service import CustomerService
from store.identity.authentication import AuthenticationService
from store.identity.authorization import AuthorizationService
from store.identity.password import PasswordHasher
from store.identity.repositories import SessionRepository, UserRepository
from store.identity.session_manager import SessionManager
from store.inventory.inventory_service import InventoryService
from store.inventory.repositories import (
    MovementRepository,
    ReservationRepository,
    StockRepository,
    WarehouseRepository,
)
from store.notifications.channels import ConsoleChannel, FileChannel
from store.notifications.notification_service import NotificationService
from store.notifications.templates import TemplateRegistry, default_templates
from store.orders.checkout import CheckoutService
from store.orders.order_service import OrderRepository, OrderService
from store.orders.returns import ReturnRepository, ReturnService
from store.payments.methods import AccountBalancePayment, SimulatedBankTransfer, SimulatedCardPayment
from store.payments.payment_service import PaymentRepository, PaymentService
from store.persistence.codecs import BrandCodec, CategoryCodec, StockItemCodec, WarehouseCodec
from store.persistence.json_store import JsonFileStore
from store.persistence.snapshot import SnapshotManager
from store.pricing.coupons import CouponRepository, CouponService, PromotionRepository
from store.pricing.pricing_engine import PricingEngine
from store.pricing.tax import default_tax_table
from store.reporting.reports import CustomerReport, InventoryReport, SalesReport
from store.shipping.shipping_service import ShipmentRepository, ShippingService, default_methods


@dataclass
class StoreApplication:
    """Holds the wired services; every attribute is a long-lived singleton."""

    configuration: StoreConfiguration
    clock: Clock
    events: EventBus
    ids: IdGenerator
    catalog: CatalogService
    search: SearchService
    reviews: ReviewService
    customers: CustomerService
    authentication: AuthenticationService
    authorization: AuthorizationService
    inventory: InventoryService
    carts: CartService
    coupons: CouponService
    pricing: PricingEngine
    checkout: CheckoutService
    orders: OrderService
    returns: ReturnService
    payments: PaymentService
    shipping: ShippingService
    notifications: NotificationService
    sales_report: SalesReport
    inventory_report: InventoryReport
    customer_report: CustomerReport
    snapshots: SnapshotManager | None = None

    def save(self) -> int:
        return self.snapshots.save() if self.snapshots is not None else 0

    def load(self) -> int:
        return self.snapshots.restore() if self.snapshots is not None else 0


def build_application(configuration: StoreConfiguration | None = None, *,
                      clock: Clock | None = None, stream: TextIO | None = None) -> StoreApplication:
    configuration = configuration or StoreConfiguration()
    clock = clock or SystemClock()
    ids = IdGenerator()
    events = EventBus()

    products, categories, brands = ProductRepository(), CategoryRepository(), BrandRepository()
    customer_repository = CustomerRepository()
    warehouses, stock = WarehouseRepository(), StockRepository()
    order_repository = OrderRepository()
    users = UserRepository()

    catalog = CatalogService(products, categories, brands, ids, clock, events)
    customers = CustomerService(customer_repository, ids, clock, events)
    inventory = InventoryService(warehouses, stock, MovementRepository(), ReservationRepository(),
                                 ids, clock, events)
    coupons = CouponService(CouponRepository(), PromotionRepository(), ids, clock)
    pricing = PricingEngine(coupons, default_tax_table(), configuration.country)
    carts = CartService(CartRepository(), catalog, inventory, pricing, ids, clock)

    payments = PaymentService(PaymentRepository(), ids, clock, events)
    payments.register_method(SimulatedCardPayment(ids))
    payments.register_method(SimulatedBankTransfer(ids))
    payments.register_method(AccountBalancePayment(ids, customer_repository))

    shipping = ShippingService(ShipmentRepository(), ids, clock, events)
    for method, strategy in default_methods():
        shipping.register_method(method, strategy)

    orders = OrderService(order_repository, inventory, payments, shipping, clock, events)
    checkout = CheckoutService(carts, customers, inventory, pricing, payments, shipping,
                               order_repository, ids, clock, events)
    returns = ReturnService(ReturnRepository(), orders, catalog, inventory, payments, ids, clock, events)

    templates = TemplateRegistry()
    for template in default_templates():
        templates.register(template)
    notifications = NotificationService(templates, customer_repository)
    notifications.add_channel(ConsoleChannel(stream or sys.stdout))
    if configuration.notification_file is not None:
        notifications.add_channel(FileChannel(configuration.notification_file))

    snapshots = None
    if configuration.data_file is not None:
        snapshots = SnapshotManager(JsonFileStore(configuration.data_file))
        snapshots.bind("brands", brands, BrandCodec())
        snapshots.bind("categories", categories, CategoryCodec())
        snapshots.bind("warehouses", warehouses, WarehouseCodec())
        snapshots.bind("stock", stock, StockItemCodec())

    application = StoreApplication(
        configuration=configuration, clock=clock, events=events, ids=ids, catalog=catalog,
        search=SearchService(products), reviews=ReviewService(ReviewRepository(), products, ids, clock),
        customers=customers,
        authentication=AuthenticationService(
            users, SessionManager(SessionRepository(), users, ids, clock),
            PasswordHasher(), ids, clock),
        authorization=AuthorizationService(), inventory=inventory, carts=carts, coupons=coupons,
        pricing=pricing, checkout=checkout, orders=orders, returns=returns, payments=payments,
        shipping=shipping, notifications=notifications,
        sales_report=SalesReport(order_repository),
        inventory_report=InventoryReport(products, inventory),
        customer_report=CustomerReport(customer_repository, order_repository),
        snapshots=snapshots,
    )
    _subscribe_notifications(application)
    return application


def _subscribe_notifications(application: StoreApplication) -> None:
    def on_order_event(template: str):  # type: ignore[no-untyped-def]
        def handler(event: Event) -> None:
            order = application.orders.get(event.payload["order_id"])
            total = str(order.total)
            application.notifications.notify_by_id(order.customer_id, template,
                                                   order_id=order.id, total=total)

        return handler

    application.events.subscribe(ORDER_PLACED, on_order_event("order_placed"))
    application.events.subscribe(ORDER_CANCELLED, on_order_event("order_cancelled"))
    application.events.subscribe(ORDER_SHIPPED, on_order_event("order_shipped"))
