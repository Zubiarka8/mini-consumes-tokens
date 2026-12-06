"""Tax rules."""

from __future__ import annotations

from dataclasses import dataclass
from decimal import Decimal

from store.common.money import Money
from store.constants import DEFAULT_TAX_RATE


@dataclass(frozen=True)
class TaxRule:
    country: str
    category: str
    rate: Decimal


class TaxTable:
    def __init__(self, rules: list[TaxRule] | None = None,
                 default_rate: Decimal = DEFAULT_TAX_RATE) -> None:
        self._rules = {(rule.country, rule.category): rule for rule in rules or []}
        self._default_rate = default_rate

    def rate_for(self, country: str, category: str = "standard") -> Decimal:
        rule = self._rules.get((country, category))
        if rule is not None:
            return rule.rate
        if category == "exempt":
            return Decimal("0")
        return self._default_rate

    def tax_on(self, net: Money, country: str, category: str = "standard") -> Money:
        return net * self.rate_for(country, category)

    def add_rule(self, rule: TaxRule) -> None:
        self._rules[(rule.country, rule.category)] = rule


def default_tax_table() -> TaxTable:
    return TaxTable([
        TaxRule("ES", "reduced", Decimal("0.10")),
        TaxRule("ES", "standard", Decimal("0.21")),
        TaxRule("DE", "standard", Decimal("0.19")),
        TaxRule("DE", "reduced", Decimal("0.07")),
    ])
