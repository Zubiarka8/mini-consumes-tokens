import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ProductRepository } from '../src/domain/product-repository.ts';
import { readBearer } from '../src/lib/bearer.ts';

test('repository inserts, finds and removes products', () => {
  const repository = new ProductRepository();
  const lamp = repository.insert({ name: 'Lamp', priceCents: 3900 });
  assert.equal(repository.byId(lamp.id).name, 'Lamp');
  assert.equal(repository.remove(lamp.id), true);
  assert.equal(repository.remove(lamp.id), false);
  assert.deepEqual(repository.all(), []);
});

test('readBearer accepts only a non-empty bearer token', () => {
  assert.equal(readBearer('Bearer abc'), 'abc');
  assert.equal(readBearer('Bearer '), null);
  assert.equal(readBearer('Basic abc'), null);
  assert.equal(readBearer(undefined), null);
});
