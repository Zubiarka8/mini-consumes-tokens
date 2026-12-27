import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findProduct, listProducts } from '../src/services/products.ts';
test('catalogue resolves known products and missing slugs', () => {
  assert.equal(findProduct('notebook').name, 'Notebook');
  assert.equal(findProduct('missing'), undefined);
  assert.equal(listProducts().length, 2);
});
test('listing copies the product objects', () => {
  const result = listProducts();
  result[0].name = 'changed';
  assert.equal(findProduct('notebook').name, 'Notebook');
});
