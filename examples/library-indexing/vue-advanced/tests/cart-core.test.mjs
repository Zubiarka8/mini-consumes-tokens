import { test } from 'node:test';
import assert from 'node:assert/strict';
import { addLine, cartTotal } from '../src/state/cart-core.ts';

const lamp = { id: 'p1', name: 'Lamp', priceCents: 3900 };

test('addLine merges quantities without mutating the input', () => {
  const one = addLine([], lamp, 1);
  const three = addLine(one, lamp, 2);
  assert.equal(one[0].quantity, 1);
  assert.equal(three[0].quantity, 3);
  assert.equal(cartTotal(three), 11700);
});
