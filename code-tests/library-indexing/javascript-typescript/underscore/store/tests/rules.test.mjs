import { test } from 'node:test';
import assert from 'node:assert/strict';
import { inStock, priceBand } from '../src/catalog/rules.js';

test('books are banded by price', () => {
  assert.deepEqual([5, 20, 50].map((price) => priceBand({ price })), ['budget', 'standard', 'premium']);
});

test('only books with stock are shown', () => {
  assert.equal(inStock({ stock: 0 }), false);
  assert.equal(inStock({ stock: 3 }), true);
});
