import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatPrice } from '../src/lib/format.js';
import { findProduct, listProducts } from '../src/lib/server/products.js';

test('lists and finds products', () => {
  assert.deepEqual(listProducts(' PEN ').map((product) => product.id), ['p2']);
  assert.equal(listProducts().length, 2);
  assert.equal(findProduct('p1').name, 'Notebook');
  assert.equal(findProduct('missing'), null);
});

test('formats prices with two decimals', () => {
  assert.equal(formatPrice(1.25), '€1.25');
  assert.equal(formatPrice(0), '€0.00');
});
