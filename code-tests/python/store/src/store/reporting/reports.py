"""Sales, inventory and customer reports."""

from __future__ import annotations

from collections import defaultdict

from store.catalog.repositories.catalog_repositories import ProductRepository
from store.common.money import Money
from store.customers.repositories.customer_repository import CustomerRepository
from store.inventory.inventory_service import InventoryService
from store.orders.models import OrderStatus
from store.orders.order_service import OrderRepository
from store.reporting.tables import ReportTable

REVENUE_STATUSES = frozenset({OrderStatus.PAID, OrderStatus.PACKED, OrderStatus.SHIPPED,
                              OrderStatus.DELIVERED})


class SalesReport:
    def __init__(self, orders: OrderRepository) -> None:
        self._orders = orders

    def by_status(self) -> ReportTable:
        table = ReportTable("Orders by status", ["status", "orders", "total"])
        totals: dict[OrderStatus, tuple[int, Money]] = {}
        for order in self._orders.list_all():
            count, amount = totals.get(order.status, (0, Money.zero()))
            totals[order.status] = (count + 1, amount + order.total)
        for status in OrderStatus:
            if status in totals:
                count, amount = totals[status]
                table.add_row(status.value, count, amount)
        return table

    def by_product(self) -> ReportTable:
        table = ReportTable("Sales by product", ["sku", "name", "units", "revenue"])
        units: dict[str, int] = defaultdict(int)
        revenue: dict[str, Money] = {}
        names: dict[str, str] = {}
        for order in self._orders.list_all():
            if order.status not in REVENUE_STATUSES:
                continue
            for line in order.lines:
                units[line.sku] += line.quantity
                revenue[line.sku] = revenue.get(line.sku, Money.zero()) + line.total
                names[line.sku] = line.name
        for sku in sorted(units, key=lambda key: revenue[key], reverse=True):
            table.add_row(sku, names[sku], units[sku], revenue[sku])
        return table

    def revenue(self) -> Money:
        total = Money.zero()
        for order in self._orders.list_all():
            if order.status in REVENUE_STATUSES:
                total = total + order.total
        return total


class InventoryReport:
    def __init__(self, products: ProductRepository, inventory: InventoryService) -> None:
        self._products = products
        self._inventory = inventory

    def stock_levels(self) -> ReportTable:
        table = ReportTable("Stock levels", ["sku", "name", "on_hand", "available"])
        for product in self._products.list_all():
            if product.tracks_stock:
                table.add_row(product.sku, product.name, self._inventory.on_hand(product.sku),
                              self._inventory.available(product.sku))
        return table

    def low_stock(self, threshold: int = 5) -> ReportTable:
        table = ReportTable("Low stock", ["sku", "available"])
        for product in self._products.list_all():
            if product.tracks_stock and self._inventory.available(product.sku) <= threshold:
                table.add_row(product.sku, self._inventory.available(product.sku))
        return table


class CustomerReport:
    def __init__(self, customers: CustomerRepository, orders: OrderRepository) -> None:
        self._customers = customers
        self._orders = orders

    def top_customers(self, limit: int = 5) -> ReportTable:
        table = ReportTable("Top customers", ["customer", "orders", "spent", "points"])
        spent: dict[str, Money] = {}
        counts: dict[str, int] = defaultdict(int)
        for order in self._orders.list_all():
            if order.status in REVENUE_STATUSES:
                spent[order.customer_id] = spent.get(order.customer_id, Money.zero()) + order.total
                counts[order.customer_id] += 1
        ranked = sorted(spent, key=lambda key: spent[key], reverse=True)[:limit]
        for customer_id in ranked:
            customer = self._customers.get(customer_id)
            table.add_row(customer.full_name, counts[customer_id], spent[customer_id],
                          customer.loyalty_points)
        return table

    def by_status(self) -> ReportTable:
        table = ReportTable("Customers by status", ["status", "customers"])
        counts: dict[str, int] = defaultdict(int)
        for customer in self._customers.list_all():
            counts[customer.status.value] += 1
        for status, count in sorted(counts.items()):
            table.add_row(status, count)
        return table
