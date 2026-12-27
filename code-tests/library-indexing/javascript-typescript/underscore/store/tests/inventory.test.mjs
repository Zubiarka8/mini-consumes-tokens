import { test } from 'node:test';
import assert from 'node:assert/strict';
import { inventoryReport } from '../src/reports/inventory.js';
test('groups, sorts and totals products', () => {
  const report = inventoryReport([
    { name: 'Pencil', category: 'stationery', price: 2 },
    { name: 'Notebook', category: 'stationery', price: 5 },
  ]);
  assert.deepEqual(report.stationery, { count: 2, total: 7, names: ['Notebook', 'Pencil'] });
  assert.deepEqual(inventoryReport([]), {});
});
