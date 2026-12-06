"""Return requests and refunds."""

from __future__ import annotations

from datetime import timedelta

from store.catalog.services.catalog_service import CatalogService
from store.common.clock import Clock
from store.common.errors import InvalidStateError, ValidationError
from store.common.events import RETURN_REQUESTED, EventBus
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.constants import RETURN_WINDOW_DAYS
from store.inventory.inventory_service import InventoryService
from store.orders.models import Order, OrderStatus, ReturnRequest, ReturnStatus
from store.orders.order_service import OrderService
from store.payments.payment_service import PaymentService
from store.persistence.repository import InMemoryRepository


class ReturnRepository(InMemoryRepository[ReturnRequest]):
    entity_name = "return request"

    def for_order(self, order_id: str) -> list[ReturnRequest]:
        return self.find_where(lambda request: request.order_id == order_id)


class ReturnService:
    def __init__(self, returns: ReturnRepository, orders: OrderService, catalog: CatalogService,
                 inventory: InventoryService, payments: PaymentService, ids: IdGenerator,
                 clock: Clock, events: EventBus | None = None) -> None:
        self._returns = returns
        self._orders = orders
        self._catalog = catalog
        self._inventory = inventory
        self._payments = payments
        self._ids = ids
        self._clock = clock
        self._events = events

    def request_return(self, order_id: str, quantities: dict[str, int], reason: str) -> ReturnRequest:
        order = self._orders.get(order_id)
        if order.status is not OrderStatus.DELIVERED:
            raise InvalidStateError("only delivered orders can be returned")
        self._check_window(order)
        self._check_quantities(order, quantities)
        request = ReturnRequest(id=self._ids.next_id("ret"), order_id=order_id,
                                customer_id=order.customer_id, quantities=dict(quantities),
                                reason=reason, created_at=self._clock.now())
        self._returns.add(request)
        if self._events is not None:
            self._events.publish(RETURN_REQUESTED, {"return_id": request.id}, self._clock.now())
        return request

    def approve(self, return_id: str) -> ReturnRequest:
        request = self._returns.get(return_id)
        self._expect(request, ReturnStatus.REQUESTED)
        request.status = ReturnStatus.APPROVED
        request.refund_amount = self.compute_refund(self._orders.get(request.order_id), request.quantities)
        return self._returns.update(request)

    def reject(self, return_id: str) -> ReturnRequest:
        request = self._returns.get(return_id)
        self._expect(request, ReturnStatus.REQUESTED)
        request.status = ReturnStatus.REJECTED
        return self._returns.update(request)

    def receive(self, return_id: str) -> ReturnRequest:
        """Goods are back: restock the items that are tracked in inventory."""
        request = self._returns.get(return_id)
        self._expect(request, ReturnStatus.APPROVED)
        order = self._orders.get(request.order_id)
        for sku, quantity in request.quantities.items():
            line = order.find_line(sku)
            if line is not None and line.requires_shipping:
                self._inventory.restock_return(sku, quantity, f"return {request.id}")
        request.status = ReturnStatus.RECEIVED
        return self._returns.update(request)

    def refund(self, return_id: str) -> ReturnRequest:
        request = self._returns.get(return_id)
        self._expect(request, ReturnStatus.RECEIVED)
        order = self._orders.get(request.order_id)
        if order.payment_id is None:
            raise InvalidStateError("the order has no payment to refund")
        self._payments.refund(order.payment_id, request.refund_amount)
        request.status = ReturnStatus.REFUNDED
        self._returns.update(request)
        self._orders.transition(order.id, OrderStatus.RETURNED, f"return {request.id}")
        return request

    def compute_refund(self, order: Order, quantities: dict[str, int]) -> Money:
        """Refund returned lines proportionally to what the customer really paid."""
        goods_paid = order.total - order.shipping_cost
        if order.subtotal.is_zero():
            return Money.zero()
        ratio = goods_paid.amount / order.subtotal.amount
        refund = Money.zero()
        for sku, quantity in quantities.items():
            line = order.find_line(sku)
            if line is not None:
                refund = refund + line.unit_price * quantity * ratio
        return refund

    def _check_window(self, order: Order) -> None:
        delivered = order.delivered_at
        if delivered is None:
            raise InvalidStateError("the order has no delivery date")
        if self._clock.now() - delivered > timedelta(days=RETURN_WINDOW_DAYS):
            raise InvalidStateError(f"the {RETURN_WINDOW_DAYS}-day return window has closed")

    @staticmethod
    def _check_quantities(order: Order, quantities: dict[str, int]) -> None:
        if not quantities:
            raise ValidationError("choose at least one item to return")
        for sku, quantity in quantities.items():
            line = order.find_line(sku)
            if line is None or not 0 < quantity <= line.quantity:
                raise ValidationError(f"invalid return quantity for {sku}")

    @staticmethod
    def _expect(request: ReturnRequest, status: ReturnStatus) -> None:
        if request.status is not status:
            raise InvalidStateError(f"return {request.id} is {request.status.value}, expected {status.value}")
