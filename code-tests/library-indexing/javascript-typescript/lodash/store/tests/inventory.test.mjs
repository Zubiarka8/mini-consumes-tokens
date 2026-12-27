import { test } from 'node:test';
import assert from 'node:assert/strict';
import { inventoryReport } from '../src/reports/inventory.js';
test('groups, sorts and totals products by category', () => {
  assert.deepEqual(inventoryReport([
    { name: 'Pencil', category: 'stationery', price: 2 },
    { name: 'Notebook', category: 'stationery', price: 5 },
    { name: 'Mug', category: 'home', price: 8 },
  ]), { stationery: { count: 2, total: 7, names: ['Notebook', 'Pencil'] }, home: { count: 1, total: 8, names: ['Mug'] } });
  assert.deepEqual(inventoryReport([]), {});
});
