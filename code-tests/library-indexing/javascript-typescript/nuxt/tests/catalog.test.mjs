import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findProduct, listProducts } from '../server/utils/catalog.ts';
import { formatPrice } from '../app/composables/usePrice.ts';

test('lists and finds products', () => {
  assert.deepEqual(listProducts('pen').map((product) => product.id), ['p2']);
  assert.equal(listProducts().length, 2);
  assert.equal(findProduct('p1')?.name, 'Notebook');
  assert.equal(findProduct('missing'), null);
});

test('formats prices with two decimals', () => {
  assert.equal(formatPrice(4.5), '4.50 EUR');
});
