"""Simulated payment methods. No real processing happens anywhere here."""

from __future__ import annotations

from abc import ABC, abstractmethod

from store.common.errors import ValidationError
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.customers.repositories.customer_repository import CustomerRepository
from store.payments.models import PaymentRequest, PaymentResult, PaymentStatus

DECLINED_CARD_NUMBER = "4000000000000002"


def luhn_valid(number: str) -> bool:
    digits = [int(char) for char in number if char.isdigit()]
    if len(digits) < 12:
        return False
    checksum = 0
    for position, digit in enumerate(reversed(digits)):
        if position % 2 == 1:
            digit *= 2
            if digit > 9:
                digit -= 9
        checksum += digit
    return checksum % 10 == 0


class PaymentMethod(ABC):
    """A way to pay; subclasses simulate the outcome locally."""

    code: str = "abstract"
    supports_refund: bool = True

    def __init__(self, ids: IdGenerator) -> None:
        self._ids = ids

    @abstractmethod
    def authorize(self, request: PaymentRequest) -> PaymentResult:
        """Try to take the payment."""

    def refund(self, transaction_id: str, amount: Money) -> PaymentResult:
        if not self.supports_refund:
            raise ValidationError(f"{self.code} does not support refunds")
        return PaymentResult(True, PaymentStatus.REFUNDED, transaction_id,
                             f"refunded {amount}")

    def _approve(self, message: str = "approved") -> PaymentResult:
        return PaymentResult(True, PaymentStatus.CAPTURED, self._ids.next_id("txn"), message)

    def _decline(self, message: str) -> PaymentResult:
        return PaymentResult(False, PaymentStatus.DECLINED, "", message)


class SimulatedCardPayment(PaymentMethod):
    code = "card"

    def authorize(self, request: PaymentRequest) -> PaymentResult:
        number = request.details.get("card_number", "").replace(" ", "")
        if not luhn_valid(number):
            return self._decline("invalid card number")
        if number == DECLINED_CARD_NUMBER:
            return self._decline("card declined by issuer")
        return self._approve(f"card ending {number[-4:]}")


class SimulatedBankTransfer(PaymentMethod):
    code = "transfer"

    def authorize(self, request: PaymentRequest) -> PaymentResult:
        iban = request.details.get("iban", "").replace(" ", "")
        if len(iban) < 15 or not iban[:2].isalpha():
            return self._decline("invalid IBAN")
        return PaymentResult(True, PaymentStatus.PENDING, self._ids.next_id("txn"),
                             "waiting for the transfer to arrive")

    def confirm(self, transaction_id: str) -> PaymentResult:
        return PaymentResult(True, PaymentStatus.CAPTURED, transaction_id, "transfer received")


class AccountBalancePayment(PaymentMethod):
    code = "balance"

    def __init__(self, ids: IdGenerator, customers: CustomerRepository) -> None:
        super().__init__(ids)
        self._customers = customers

    def authorize(self, request: PaymentRequest) -> PaymentResult:
        customer = self._customers.get(request.customer_id)
        if request.amount > customer.balance:
            return self._decline("insufficient account balance")
        customer.debit(request.amount)
        self._customers.update(customer)
        return self._approve("paid from account balance")

    def refund(self, transaction_id: str, amount: Money) -> PaymentResult:
        result = super().refund(transaction_id, amount)
        result.message = "credited back to account balance"
        return result

    def credit_back(self, customer_id: str, amount: Money) -> None:
        customer = self._customers.get(customer_id)
        customer.credit(amount)
        self._customers.update(customer)
