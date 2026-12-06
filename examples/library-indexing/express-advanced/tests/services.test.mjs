import { test } from 'node:test';
import assert from 'node:assert/strict';
import { InMemoryProductRepository } from '../src/domain/products/repository.js';
import { createProductService } from '../src/domain/products/service.js';
import { NotFoundError } from '../src/http/errors.js';

test('product service filters by price and throws a 404 error for unknown ids', () => {
  const products = createProductService(new InMemoryProductRepository());
  products.create({ name: 'Lamp', priceCents: 3900 });
  products.create({ name: 'Pen', priceCents: 150 });
  assert.deepEqual(products.list({ minPrice: 1000 }).map((p) => p.name), ['Lamp']);
  assert.equal(products.get('2').name, 'Pen');
  assert.throws(() => products.get('9'), (err) => err instanceof NotFoundError && err.status === 404);
});
