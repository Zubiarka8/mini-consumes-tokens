import uuid

from ..errors import PaymentDeclined

DECLINED_CARD = "4000000000000002"


class SimulatedGateway:
    """In-process payment provider: one card number always declines, all others succeed."""

    def charge(self, card_number: str, amount_cents: int, key: str) -> str:
        if card_number.replace(" ", "") == DECLINED_CARD:
            raise PaymentDeclined()
        return f"ch_{uuid.uuid5(uuid.NAMESPACE_URL, key)}"

    def refund(self, payment_reference: str, amount_cents: int, key: str) -> str:
        return f"re_{uuid.uuid5(uuid.NAMESPACE_URL, payment_reference + key)}"


gateway = SimulatedGateway()
