import { test } from 'node:test';
import assert from 'node:assert/strict';
import { addToCart, cartTotal, filterProducts } from '../src/app/utils/catalog.ts';
const products = [{ id: 1, name: 'Notebook', price: 5 }, { id: 2, name: 'Pencil', price: 2 }];
test('filters products by case-insensitive query', () => {
  assert.deepEqual(filterProducts(products, ' PEN '), [products[1]]);
  assert.deepEqual(filterProducts(products, 'missing'), []);
});
test('cart counts multiple additions without mutating earlier state', () => {
  const first = addToCart([], products[0]);
  const second = addToCart(first, products[0]);
  assert.equal(first[0].quantity, 1);
  assert.equal(cartTotal(second), 10);
});
