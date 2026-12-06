"""Product reviews and rating aggregation."""

from __future__ import annotations

from store.catalog.models.review import Review, average_rating
from store.catalog.repositories.catalog_repositories import ProductRepository, ReviewRepository
from store.common.clock import Clock
from store.common.errors import ConflictError
from store.common.identifiers import IdGenerator


class ReviewService:
    def __init__(self, reviews: ReviewRepository, products: ProductRepository,
                 ids: IdGenerator, clock: Clock) -> None:
        self._reviews = reviews
        self._products = products
        self._ids = ids
        self._clock = clock

    def add_review(self, product_id: str, customer_id: str, rating: int, *, title: str = "",
                   body: str = "", verified_purchase: bool = False) -> Review:
        product = self._products.get(product_id)
        for existing in self._reviews.for_product(product_id):
            if existing.customer_id == customer_id:
                raise ConflictError("customer already reviewed this product")
        review = Review(id=self._ids.next_id("rev"), product_id=product_id, customer_id=customer_id,
                        rating=rating, title=title, body=body,
                        verified_purchase=verified_purchase, created_at=self._clock.now())
        self._reviews.add(review)
        product.average_rating = average_rating(self._reviews.for_product(product_id))
        self._products.update(product)
        return review

    def reviews_for(self, product_id: str) -> list[Review]:
        return self._reviews.for_product(product_id)

    def rating_distribution(self, product_id: str) -> dict[int, int]:
        distribution = dict.fromkeys(range(1, 6), 0)
        for review in self._reviews.for_product(product_id):
            distribution[review.rating] += 1
        return distribution
