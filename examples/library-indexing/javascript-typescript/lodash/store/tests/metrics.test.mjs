import { test } from 'node:test';
import assert from 'node:assert/strict';
import { revenueByRegion, topCustomers } from '../src/pipeline/metrics.js';
import { cleanOrders } from '../src/pipeline/orders.js';

const orders = cleanOrders([
  { customer: 'ada', region: 'north', quantity: 2, unitPrice: 10 },
  { customer: 'bob', quantity: 1, unitPrice: 25 },
  { customer: 'ada', region: 'north', quantity: 0, unitPrice: 5 },
]);

test('invalid orders are dropped and missing regions defaulted', () => {
  assert.deepEqual(revenueByRegion(orders), { north: 20, unknown: 25 });
});

test('customers are ranked by total', () => {
  assert.deepEqual(topCustomers(orders, 1), [{ customer: 'bob', total: 25 }]);
});
