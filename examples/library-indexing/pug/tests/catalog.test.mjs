import { test } from 'node:test';
import assert from 'node:assert/strict';
import { listProducts, findProduct, formatPrice } from '../src/services/catalog.js';

test('catalog lists copies, finds by id and formats prices', () => {
  const products = listProducts();
  products[0].stock = 99;
  assert.equal(findProduct('p1').stock, 4);
  assert.equal(findProduct('missing'), undefined);
  assert.equal(formatPrice(650), '€6.50');
});
