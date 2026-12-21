import { test } from 'node:test';
import assert from 'node:assert/strict';
import { averageRating, parseReview } from '#lib/reviews.js';

const form = (fields) => {
  const data = new FormData();
  for (const [key, value] of Object.entries(fields)) data.set(key, value);
  return data;
};

test('parseReview keeps the submitted values when the rating is out of range', () => {
  const result = parseReview(form({ author: 'Ana', rating: '9', text: 'ok' }));
  assert.deepEqual(result, { ok: false, message: 'Rating must be 1 to 5.', values: { author: 'Ana', text: 'ok', rating: '9' } });
  assert.equal(parseReview(form({ author: 'Ana', rating: '4', text: '' })).ok, true);
  assert.equal(averageRating([{ rating: 4 }, { rating: 5 }]), 4.5);
});
