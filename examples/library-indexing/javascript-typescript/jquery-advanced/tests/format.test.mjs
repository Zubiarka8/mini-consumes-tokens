import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cartTotal, clamp, formatTotal } from '../src/ui/format.js';

test('totals are summed in cents and formatted', () => {
  assert.equal(formatTotal(cartTotal([{ price: 250, quantity: 2 }, { price: 99, quantity: 1 }])), '$5.99');
});

test('the stepper value stays inside its bounds', () => {
  assert.equal(clamp(12, 0, 10), 10);
  assert.equal(clamp(-1, 0, 10), 0);
});
