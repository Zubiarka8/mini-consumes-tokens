"""Checkout: turns a cart into a paid order."""

from __future__ import annotations

from dataclasses import dataclass, field

from store.carts.cart_service import CartService
from store.common.clock import Clock
from store.common.errors import StoreError, ValidationError
from store.common.events import ORDER_PLACED, EventBus
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.customers.models.address import Address
from store.customers.services.customer_service import CustomerService
from store.inventory.inventory_service import InventoryService
from store.orders.models import Order, OrderLine, OrderStatus, StatusChange
from store.orders.order_service import OrderRepository
from store.payments.models import PaymentRequest, PaymentStatus
from store.payments.payment_service import PaymentService
from store.pricing.pricing_engine import PricingEngine
from store.shipping.shipping_service import ShippingService


@dataclass
class CheckoutRequest:
    cart_id: str
    payment_method: str
    shipping_method: str = "standard"
    address_id: str | None = None
    payment_details: dict[str, str] = field(default_factory=dict)


class CheckoutService:
    def __init__(self, carts: CartService, customers: CustomerService, inventory: InventoryService,
                 pricing: PricingEngine, payments: PaymentService, shipping: ShippingService,
                 orders: OrderRepository, ids: IdGenerator, clock: Clock,
                 events: EventBus | None = None) -> None:
        self._carts = carts
        self._customers = customers
        self._inventory = inventory
        self._pricing = pricing
        self._payments = payments
        self._shipping = shipping
        self._orders = orders
        self._ids = ids
        self._clock = clock
        self._events = events

    def checkout(self, request: CheckoutRequest) -> Order:
        cart = self._carts.get(request.cart_id)
        cart.ensure_open()
        if cart.is_empty:
            raise ValidationError("the cart is empty")
        customer = self._customers.get(cart.customer_id)
        address = self._resolve_address(customer.default_address(), request, cart.needs_shipping,
                                        customer.find_address if request.address_id else None)
        order_id = self._ids.next_id("ord")
        try:
            return self._place(order_id, request, address)
        except StoreError:
            self._inventory.release_reference(order_id)
            raise

    def _place(self, order_id: str, request: CheckoutRequest, address: Address | None) -> Order:
        cart = self._carts.get(request.cart_id)
        weights: dict[str, int] = {}
        for item in cart.items:
            if item.requires_shipping:
                self._inventory.reserve(order_id, item.sku, item.quantity)
                weights[item.sku] = weights.get(item.sku, 0) + item.weight_grams * item.quantity
        breakdown = self._carts.totals(cart.id)
        shipping_cost = (self._shipping.quote(request.shipping_method, weights, breakdown.net)
                         if weights else Money.zero())
        total = breakdown.total + shipping_cost
        payment = self._payments.pay(
            request.payment_method,
            PaymentRequest(order_id, total, cart.customer_id, request.payment_details),
        )
        self._pricing.redeem(breakdown)
        now = self._clock.now()
        status = OrderStatus.PAID if payment.status is PaymentStatus.CAPTURED else OrderStatus.PENDING
        order = Order(
            id=order_id, customer_id=cart.customer_id, lines=self._lines(cart), subtotal=breakdown.subtotal,
            discount_total=breakdown.discount_total, tax_total=breakdown.tax_total,
            shipping_cost=shipping_cost, total=total, shipping_address=address, status=status,
            history=[StatusChange(OrderStatus.PENDING, now, "checkout")],
            payment_id=payment.id, coupon_codes=list(cart.coupon_codes), created_at=now,
        )
        if status is OrderStatus.PAID:
            order.history.append(StatusChange(OrderStatus.PAID, now, payment.method_code))
        if weights:
            shipment = self._shipping.create_shipment(order_id, request.shipping_method, weights,
                                                      shipping_cost)
            order.shipment_id = shipment.id
        self._orders.add(order)
        self._carts.mark_checked_out(cart.id)
        self._customers.get(cart.customer_id).earn_points(total)
        if self._events is not None:
            self._events.publish(ORDER_PLACED, {"order_id": order_id}, now)
        return order

    @staticmethod
    def _lines(cart) -> list[OrderLine]:  # type: ignore[no-untyped-def]
        return [OrderLine(item.product_id, item.sku, item.name, item.unit_price, item.quantity,
                          item.requires_shipping, item.weight_grams) for item in cart.items]

    @staticmethod
    def _resolve_address(default: Address | None, request: CheckoutRequest, needs_shipping: bool,
                         lookup=None) -> Address | None:  # type: ignore[no-untyped-def]
        if not needs_shipping:
            return None
        address = lookup(request.address_id) if lookup is not None else default
        if address is None:
            raise ValidationError("a shipping address is required")
        return address
