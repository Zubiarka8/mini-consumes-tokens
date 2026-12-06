import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findOrder, formatDate, orderTotal } from '../src/services/orders.js';

test('order totals multiply price by quantity', async () => {
  assert.equal(orderTotal(await findOrder(1)), 900);
});

test('dates are shown day first', () => {
  assert.equal(formatDate('2026-12-03'), '03/12/2026');
});
