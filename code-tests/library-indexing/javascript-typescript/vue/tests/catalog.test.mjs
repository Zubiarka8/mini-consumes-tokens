import { test } from 'node:test';
import assert from 'node:assert/strict';
import { filterProducts, listProducts } from '../src/services/productsApi.js';
import { addToCart, cartTotal } from '../src/utils/cart.js';

test('search ignores case and handles empty results', () => {
  const products = listProducts();
  assert.deepEqual(filterProducts(products, ' PEN ').map(product => product.name), ['Pencil']);
  assert.deepEqual(filterProducts(products, 'missing'), []);
  assert.equal(products.length, 3);
});

test('adding the same product updates its quantity without mutating state', () => {
  const first = addToCart([], listProducts()[0]);
  const second = addToCart(first, listProducts()[0]);
  assert.equal(first[0].quantity, 1);
  assert.equal(second[0].quantity, 2);
  assert.equal(cartTotal(second), 10);
});
