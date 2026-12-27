import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findProduct, formatPrice, listProducts } from '../src/services/catalog.js';

test('lists, finds and formats products', () => {
  assert.deepEqual(listProducts('pen').map((product) => product.id), ['p2']);
  assert.equal(findProduct('missing'), null);
  assert.equal(formatPrice(4.5), '4.50 EUR');
});
