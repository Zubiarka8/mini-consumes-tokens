"""Customer reviews of products."""

from __future__ import annotations

from dataclasses import dataclass

from store.common.entities import Entity
from store.common.validation import require_range


@dataclass(kw_only=True)
class Review(Entity):
    product_id: str
    customer_id: str
    rating: int
    title: str = ""
    body: str = ""
    verified_purchase: bool = False

    def __post_init__(self) -> None:
        require_range(self.rating, 1, 5, "rating")

    def is_positive(self) -> bool:
        return self.rating >= 4


def average_rating(reviews: list[Review]) -> float | None:
    """Return the mean rating, or ``None`` when there are no reviews."""
    if not reviews:
        return None
    return sum(review.rating for review in reviews) / len(reviews)
