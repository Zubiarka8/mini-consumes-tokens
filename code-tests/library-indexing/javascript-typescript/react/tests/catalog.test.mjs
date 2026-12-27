import { test } from 'node:test';
import assert from 'node:assert/strict';
import { filterProducts, listProducts } from '../src/services/productsApi.js';
import { addToCart, cartTotal } from '../src/utils/cart.js';

test('search ignores case and leaves the catalogue unchanged', () => {
  const products = listProducts();
  assert.deepEqual(filterProducts(products, ' PEN ').map(product => product.name), ['Pencil']);
  assert.equal(products.length, 3);
  assert.deepEqual(filterProducts(products, 'missing'), []);
});

test('cart counts repeated products without mutating previous state', () => {
  const product = listProducts()[0];
  const first = addToCart([], product);
  const second = addToCart(first, product);
  assert.equal(first[0].quantity, 1);
  assert.equal(second[0].quantity, 2);
  assert.equal(cartTotal(second), 10);
  assert.equal(cartTotal([]), 0);
});
