"""A local payment simulator. Nothing leaves the machine."""

import hashlib
from dataclasses import dataclass
from decimal import Decimal

# Card numbers ending in this suffix are declined, like a payment provider's test cards.
DECLINE_SUFFIX = "0002"


class PaymentDeclined(Exception):
    pass


@dataclass(frozen=True)
class ChargeResult:
    reference: str
    amount: Decimal
    card_last4: str


class SimulatedGateway:
    def __init__(self) -> None:
        self.charges: dict[str, ChargeResult] = {}

    def charge(self, amount: Decimal, card_number: str, idempotency_key: str) -> ChargeResult:
        """Same key, same result: a retried request never charges twice."""
        if idempotency_key in self.charges:
            return self.charges[idempotency_key]
        digits = "".join(ch for ch in card_number if ch.isdigit())
        if not 12 <= len(digits) <= 19:
            raise PaymentDeclined("The card number is not valid.")
        if digits.endswith(DECLINE_SUFFIX):
            raise PaymentDeclined("The card was declined by the bank (simulated).")
        result = ChargeResult(
            reference=_reference("PAY", idempotency_key), amount=amount, card_last4=digits[-4:]
        )
        self.charges[idempotency_key] = result
        return result

    def refund(self, payment_reference: str, amount: Decimal, reason: str) -> str:
        return _reference("REF", f"{payment_reference}:{amount}:{reason}")


def _reference(prefix: str, seed: str) -> str:
    return f"{prefix}-{hashlib.sha256(seed.encode()).hexdigest()[:10].upper()}"


gateway = SimulatedGateway()
