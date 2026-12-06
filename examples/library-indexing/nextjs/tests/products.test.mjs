import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findProduct, listProducts } from '../lib/products.ts';
test('catalogue resolves product slugs and missing products', () => {
  assert.equal(findProduct('notebook').name, 'Notebook');
  assert.equal(findProduct('unknown'), undefined);
  assert.equal(listProducts().length, 2);
});
test('callers cannot change catalogue data through returned objects', () => {
  listProducts()[0].name = 'changed';
  findProduct('notebook').name = 'also changed';
  assert.equal(findProduct('notebook').name, 'Notebook');
});
