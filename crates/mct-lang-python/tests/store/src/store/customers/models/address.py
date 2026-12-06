"""Customer postal addresses."""

from __future__ import annotations

from dataclasses import dataclass
from enum import Enum

from store.common.validation import require_non_empty, validate_postal_code
from store.common.errors import ValidationError


class AddressKind(Enum):
    SHIPPING = "shipping"
    BILLING = "billing"
    BOTH = "both"


@dataclass
class Address:
    id: str
    label: str
    line1: str
    city: str
    postal_code: str
    country: str = "ES"
    line2: str = ""
    region: str = ""
    kind: AddressKind = AddressKind.BOTH

    def __post_init__(self) -> None:
        require_non_empty(self.line1, "address line")
        require_non_empty(self.city, "city")
        if not validate_postal_code(self.postal_code):
            raise ValidationError(f"invalid postal code: {self.postal_code!r}")

    def one_line(self) -> str:
        parts = [self.line1, self.line2, self.postal_code, self.city, self.region, self.country]
        return ", ".join(part for part in parts if part)

    def usable_for(self, kind: AddressKind) -> bool:
        return self.kind is AddressKind.BOTH or self.kind is kind
