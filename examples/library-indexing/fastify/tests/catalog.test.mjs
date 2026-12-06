import { test } from 'node:test';
import assert from 'node:assert/strict';
import { products } from '../src/data/products.js';
import { createCatalog } from '../src/services/catalog.js';
import { listProducts, showProduct } from '../src/handlers/products.js';

test('catalog lists, finds and adds without changing the seed', () => {
  const catalog = createCatalog(products);
  assert.deepEqual(catalog.list(' PEN ').map((item) => item.id), ['p2']);
  assert.equal(catalog.find('missing'), null);
  assert.deepEqual(catalog.add({ name: ' Eraser ', price: 0 }), { id: 'p3', name: 'Eraser', price: 0 });
  assert.equal(products.length, 2);
});

test('handlers read the decorated catalog from this', async () => {
  const context = { catalog: createCatalog(products) };
  assert.equal((await listProducts.call(context, { query: {} })).length, 2);
  const reply = { code(status) { this.status = status; return this; }, send(body) { return body; } };
  assert.deepEqual(await showProduct.call(context, { params: { id: 'p9' } }, reply), { error: 'product not found' });
  assert.equal(reply.status, 404);
});
