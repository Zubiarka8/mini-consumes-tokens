"""Order lifecycle management."""

from __future__ import annotations

from store.common.clock import Clock
from store.common.errors import InvalidStateError
from store.common.events import ORDER_CANCELLED, EventBus
from store.common.money import Money
from store.inventory.inventory_service import InventoryService
from store.orders.models import Order, OrderStatus, StatusChange
from store.orders.state_machine import OrderStateMachine
from store.payments.models import PaymentStatus
from store.payments.payment_service import PaymentService
from store.persistence.repository import InMemoryRepository
from store.shipping.models import ShipmentStatus
from store.shipping.shipping_service import ShippingService


class OrderRepository(InMemoryRepository[Order]):
    entity_name = "order"

    def for_customer(self, customer_id: str) -> list[Order]:
        return self.find_where(lambda order: order.customer_id == customer_id)

    def with_status(self, status: OrderStatus) -> list[Order]:
        return self.find_where(lambda order: order.status is status)


class OrderService:
    def __init__(self, orders: OrderRepository, inventory: InventoryService,
                 payments: PaymentService, shipping: ShippingService, clock: Clock,
                 events: EventBus | None = None) -> None:
        self._orders = orders
        self._inventory = inventory
        self._payments = payments
        self._shipping = shipping
        self._clock = clock
        self._events = events
        self._machine = OrderStateMachine()

    def get(self, order_id: str) -> Order:
        return self._orders.get(order_id)

    def history(self, customer_id: str) -> list[Order]:
        orders = self._orders.for_customer(customer_id)
        return sorted(orders, key=lambda order: order.created_at, reverse=True)

    def transition(self, order_id: str, target: OrderStatus, note: str = "") -> Order:
        order = self._orders.get(order_id)
        self._machine.ensure(order.status, target)
        order.status = target
        order.history.append(StatusChange(target, self._clock.now(), note))
        order.touch(self._clock.now())
        return self._orders.update(order)

    def pack(self, order_id: str) -> Order:
        return self.transition(order_id, OrderStatus.PACKED)

    def ship(self, order_id: str) -> Order:
        order = self.transition(order_id, OrderStatus.SHIPPED)
        self._inventory.commit_reference(order_id)
        if order.shipment_id is not None:
            self._shipping.add_event(order.shipment_id, ShipmentStatus.IN_TRANSIT, "picked up")
        return order

    def deliver(self, order_id: str) -> Order:
        order = self.transition(order_id, OrderStatus.DELIVERED)
        if order.shipment_id is not None:
            self._shipping.add_event(order.shipment_id, ShipmentStatus.DELIVERED, "delivered")
        return order

    def cancel(self, order_id: str, reason: str = "") -> Order:
        order = self._orders.get(order_id)
        if order.status in (OrderStatus.SHIPPED, OrderStatus.DELIVERED):
            raise InvalidStateError("shipped orders cannot be cancelled; request a return instead")
        was_paid = order.status in (OrderStatus.PAID, OrderStatus.PACKED)
        cancelled = self.transition(order_id, OrderStatus.CANCELLED, reason)
        self._inventory.release_reference(order_id)
        if was_paid and order.payment_id is not None:
            payment = self._payments.get(order.payment_id)
            if payment.status is PaymentStatus.CAPTURED:
                self._payments.refund(order.payment_id)
        if self._events is not None:
            self._events.publish(ORDER_CANCELLED, {"order_id": order_id}, self._clock.now())
        return cancelled

    def refundable_total(self, order: Order) -> Money:
        if order.payment_id is None:
            return Money.zero()
        return self._payments.get(order.payment_id).refundable
