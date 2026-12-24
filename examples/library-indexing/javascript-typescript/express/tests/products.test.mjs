import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findProduct, listProducts, validateProduct } from '../src/services/products.js';

test('lists products matching a trimmed, case-insensitive query', () => {
  assert.deepEqual(listProducts(' PEN ').map((product) => product.id), ['p2']);
  assert.equal(listProducts().length, 2);
  assert.deepEqual(listProducts('missing'), []);
});

test('finds a product by id or returns null', () => {
  assert.equal(findProduct('p1').name, 'Notebook');
  assert.equal(findProduct('unknown'), null);
});

test('validates names and prices', () => {
  assert.deepEqual(validateProduct({ name: 'Eraser', price: 0 }), []);
  assert.deepEqual(validateProduct({ name: ' ', price: -1 }), ['name is required', 'price must be a non-negative number']);
  assert.equal(validateProduct(undefined).length, 2);
});
