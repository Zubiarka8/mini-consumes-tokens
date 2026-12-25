import { test } from 'node:test';
import assert from 'node:assert/strict';
import { discountedCents, formatPrice } from '../src/lib/pricing.ts';
import { listReviews, saveReview } from '../src/lib/reviews.ts';

test('pricing rounds the discount and reviews accumulate per product', () => {
  assert.equal(discountedCents(3900, 10), 3510);
  assert.equal(formatPrice(3510), '€35.10');
  saveReview('p1', { author: 'Ana', rating: 5 });
  assert.deepEqual(listReviews('p1'), [{ author: 'Ana', rating: 5 }]);
  assert.deepEqual(listReviews('p2'), []);
});
