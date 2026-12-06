"""Payment orchestration."""

from __future__ import annotations

from store.common.clock import Clock
from store.common.errors import InvalidStateError, PaymentDeclinedError, ValidationError
from store.common.events import PAYMENT_CAPTURED, EventBus
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.payments.methods import AccountBalancePayment, PaymentMethod
from store.payments.models import Payment, PaymentRequest, PaymentStatus
from store.persistence.repository import InMemoryRepository


class PaymentRepository(InMemoryRepository[Payment]):
    entity_name = "payment"

    def for_reference(self, reference: str) -> list[Payment]:
        return self.find_where(lambda payment: payment.reference == reference)


class PaymentService:
    def __init__(self, payments: PaymentRepository, ids: IdGenerator, clock: Clock,
                 events: EventBus | None = None) -> None:
        self._payments = payments
        self._ids = ids
        self._clock = clock
        self._events = events
        self._methods: dict[str, PaymentMethod] = {}

    def register_method(self, method: PaymentMethod) -> None:
        self._methods[method.code] = method

    def method(self, code: str) -> PaymentMethod:
        try:
            return self._methods[code]
        except KeyError:
            raise ValidationError(f"unknown payment method: {code}") from None

    def available_methods(self) -> list[str]:
        return sorted(self._methods)

    def pay(self, method_code: str, request: PaymentRequest) -> Payment:
        method = self.method(method_code)
        result = method.authorize(request)
        if not result.approved:
            raise PaymentDeclinedError(result.message, details={"method": method_code})
        payment = Payment(id=self._ids.next_id("pay"), reference=request.reference,
                          customer_id=request.customer_id, method_code=method_code,
                          amount=request.amount, status=result.status,
                          transaction_id=result.transaction_id, created_at=self._clock.now())
        self._payments.add(payment)
        if result.status is PaymentStatus.CAPTURED and self._events is not None:
            self._events.publish(PAYMENT_CAPTURED, {"payment_id": payment.id}, self._clock.now())
        return payment

    def get(self, payment_id: str) -> Payment:
        return self._payments.get(payment_id)

    def refund(self, payment_id: str, amount: Money | None = None) -> Payment:
        payment = self._payments.get(payment_id)
        if payment.status not in (PaymentStatus.CAPTURED, PaymentStatus.PARTIALLY_REFUNDED):
            raise InvalidStateError("only captured payments can be refunded")
        amount = amount or payment.refundable
        if amount > payment.refundable or amount.is_zero():
            raise ValidationError(f"refund of {amount} exceeds the refundable {payment.refundable}")
        method = self.method(payment.method_code)
        method.refund(payment.transaction_id, amount)
        if isinstance(method, AccountBalancePayment):
            method.credit_back(payment.customer_id, amount)
        payment.refunded = payment.refunded + amount
        payment.status = (PaymentStatus.REFUNDED if payment.refundable.is_zero()
                          else PaymentStatus.PARTIALLY_REFUNDED)
        return self._payments.update(payment)

    def total_captured(self) -> Money:
        total = Money.zero()
        for payment in self._payments.list_all():
            if payment.status is not PaymentStatus.DECLINED:
                total = total + payment.amount - payment.refunded
        return total
