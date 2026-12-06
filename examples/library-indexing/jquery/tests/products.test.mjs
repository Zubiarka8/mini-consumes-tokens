import { test } from 'node:test';
import assert from 'node:assert/strict';
import { filterProducts, listProducts } from '../src/services/products.js';
test('filters products without changing the source list', () => {
  const products = listProducts();
  assert.deepEqual(filterProducts(products, ' PEN ').map(item => item.name), ['Pencil']);
  assert.deepEqual(filterProducts(products, 'missing'), []);
  assert.equal(products.length, 2);
});
