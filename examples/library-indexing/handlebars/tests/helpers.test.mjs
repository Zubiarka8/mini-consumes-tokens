import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatPrice, inStock, pluralize } from '../src/helpers.js';

test('formats prices and plurals', () => {
  assert.equal(formatPrice(4.5), '4.50 EUR');
  assert.equal(pluralize(1, 'product', 'products'), 'product');
  assert.equal(pluralize(2, 'product', 'products'), 'products');
});

test('inStock picks the block or the inverse', () => {
  const options = { fn: () => 'yes', inverse: () => 'no' };
  assert.equal(inStock({ stock: 3 }, options), 'yes');
  assert.equal(inStock({ stock: 0 }, options), 'no');
});
