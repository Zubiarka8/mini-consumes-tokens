import { test } from 'node:test';
import assert from 'node:assert/strict';
import { totalCents, withProduct } from '../src/app/core/cart-math.ts';

const lamp = { id: 'p1', name: 'Lamp', priceCents: 3900 };

test('withProduct increments an existing line and leaves the input alone', () => {
  const one = withProduct([], lamp);
  const two = withProduct(one, lamp);
  assert.equal(one[0].quantity, 1);
  assert.equal(two[0].quantity, 2);
  assert.equal(totalCents(two), 7800);
});
