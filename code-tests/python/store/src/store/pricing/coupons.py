"""Coupons and promotions."""

from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime

from store.common.entities import Entity
from store.common.errors import ConflictError, InvalidStateError, ValidationError
from store.common.money import Money
from store.persistence.repository import InMemoryRepository
from store.pricing.discounts import Discount, PricingContext


@dataclass(kw_only=True)
class Coupon(Entity):
    code: str
    discount: Discount
    expires_at: datetime | None = None
    usage_limit: int | None = None
    used_count: int = 0
    min_subtotal: Money | None = None

    def validate_for(self, context: PricingContext, now: datetime) -> None:
        if self.expires_at is not None and now >= self.expires_at:
            raise InvalidStateError(f"coupon {self.code} has expired")
        if self.usage_limit is not None and self.used_count >= self.usage_limit:
            raise InvalidStateError(f"coupon {self.code} was used too many times")
        if self.min_subtotal is not None and context.subtotal < self.min_subtotal:
            raise ValidationError(f"coupon {self.code} needs a subtotal of {self.min_subtotal}")

    def redeem(self) -> None:
        self.used_count += 1


@dataclass(kw_only=True)
class Promotion(Entity):
    """An automatic discount active during a time window."""

    name: str
    discount: Discount
    starts_at: datetime
    ends_at: datetime
    category_id: str | None = None

    def is_active(self, now: datetime) -> bool:
        return self.starts_at <= now < self.ends_at


class CouponRepository(InMemoryRepository[Coupon]):
    entity_name = "coupon"

    def find_by_code(self, code: str) -> Coupon | None:
        return self.first_where(lambda coupon: coupon.code == code.upper())


class PromotionRepository(InMemoryRepository[Promotion]):
    entity_name = "promotion"

    def active_at(self, now: datetime) -> list[Promotion]:
        return self.find_where(lambda promotion: promotion.is_active(now))


class CouponService:
    def __init__(self, coupons: CouponRepository, promotions: PromotionRepository,
                 ids, clock) -> None:  # type: ignore[no-untyped-def]
        self._coupons = coupons
        self._promotions = promotions
        self._ids = ids
        self._clock = clock

    def create_coupon(self, code: str, discount: Discount, *, expires_at: datetime | None = None,
                      usage_limit: int | None = None, min_subtotal: Money | None = None) -> Coupon:
        code = code.upper()
        if self._coupons.find_by_code(code) is not None:
            raise ConflictError(f"coupon code already exists: {code}")
        coupon = Coupon(id=self._ids.next_id("cpn"), code=code, discount=discount,
                        expires_at=expires_at, usage_limit=usage_limit,
                        min_subtotal=min_subtotal, created_at=self._clock.now())
        return self._coupons.add(coupon)

    def create_promotion(self, name: str, discount: Discount, starts_at: datetime,
                         ends_at: datetime, category_id: str | None = None) -> Promotion:
        if ends_at <= starts_at:
            raise ValidationError("promotion must end after it starts")
        promotion = Promotion(id=self._ids.next_id("prm"), name=name, discount=discount,
                              starts_at=starts_at, ends_at=ends_at, category_id=category_id,
                              created_at=self._clock.now())
        return self._promotions.add(promotion)

    def resolve(self, codes: list[str], context: PricingContext) -> list[Coupon]:
        resolved: list[Coupon] = []
        for code in codes:
            coupon = self._coupons.find_by_code(code)
            if coupon is None:
                raise ValidationError(f"unknown coupon: {code}")
            coupon.validate_for(context, self._clock.now())
            resolved.append(coupon)
        return resolved

    def redeem_all(self, coupons: list[Coupon]) -> None:
        for coupon in coupons:
            coupon.redeem()
            self._coupons.update(coupon)

    def active_promotions(self) -> list[Promotion]:
        return self._promotions.active_at(self._clock.now())
