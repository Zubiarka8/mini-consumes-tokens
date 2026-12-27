export interface Review {
  author: string;
  rating: number;
}

const reviews = new Map<string, Review[]>();

export function listReviews(productId: string): Review[] {
  return reviews.get(productId) ?? [];
}

export function saveReview(productId: string, review: Review): Review[] {
  const next = [...listReviews(productId), review];
  reviews.set(productId, next);
  return next;
}
