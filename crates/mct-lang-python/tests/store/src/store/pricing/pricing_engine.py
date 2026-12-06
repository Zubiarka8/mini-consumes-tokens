"""Combines promotions, coupons and taxes into a price breakdown."""

from __future__ import annotations

from dataclasses import dataclass, field

from store.common.money import Money
from store.pricing.coupons import Coupon, CouponService
from store.pricing.discounts import Discount, PricingContext
from store.pricing.tax import TaxTable


@dataclass
class AppliedDiscount:
    source: str
    description: str
    amount: Money


@dataclass
class PriceBreakdown:
    subtotal: Money
    discount_total: Money
    tax_total: Money
    total: Money
    applied: list[AppliedDiscount] = field(default_factory=list)
    coupons: list[Coupon] = field(default_factory=list)

    @property
    def net(self) -> Money:
        return self.subtotal - self.discount_total


class PricingEngine:
    def __init__(self, coupons: CouponService, taxes: TaxTable, country: str = "ES") -> None:
        self._coupons = coupons
        self._taxes = taxes
        self._country = country

    def price(self, context: PricingContext, *, country: str | None = None) -> PriceBreakdown:
        subtotal = context.subtotal
        applied: list[AppliedDiscount] = []
        for promotion in self._coupons.active_promotions():
            self._collect("promotion", promotion.discount, context, applied)
        coupons = self._coupons.resolve(context.coupon_codes, context)
        for coupon in coupons:
            self._collect("coupon", coupon.discount, context, applied)
        discount_total = self._total_discount(applied, subtotal)
        tax_total = self._tax(context, subtotal, discount_total, country or self._country)
        total = subtotal - discount_total + tax_total
        return PriceBreakdown(subtotal, discount_total, tax_total, total, applied, coupons)

    def _collect(self, source: str, discount: Discount, context: PricingContext,
                 applied: list[AppliedDiscount]) -> None:
        amount = discount.amount_for(context)
        if not amount.is_zero():
            applied.append(AppliedDiscount(source, discount.describe(), amount))

    @staticmethod
    def _total_discount(applied: list[AppliedDiscount], subtotal: Money) -> Money:
        total = Money.zero(subtotal.currency)
        for entry in applied:
            total = total + entry.amount
        return total.clamp_to(subtotal)

    def _tax(self, context: PricingContext, subtotal: Money, discount_total: Money,
             country: str) -> Money:
        """Tax is computed on each line after sharing the discount proportionally."""
        tax = Money.zero(subtotal.currency)
        if subtotal.is_zero():
            return tax
        for line in context.lines:
            share = line.total.amount / subtotal.amount
            net_line = line.total - discount_total * share
            tax = tax + net_line * line.tax_rate
        return tax

    def redeem(self, breakdown: PriceBreakdown) -> None:
        self._coupons.redeem_all(breakdown.coupons)

    def rate_for(self, category: str, country: str | None = None) -> object:
        return self._taxes.rate_for(country or self._country, category)
