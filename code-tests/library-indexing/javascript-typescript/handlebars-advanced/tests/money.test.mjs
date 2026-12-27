import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatMoney, sumLines } from '../src/helpers/money.js';

test('money is formatted from cents', () => {
  assert.equal(formatMoney(1250, 'EUR'), '12.50 EUR');
});

test('invoice lines are summed by quantity', () => {
  assert.equal(sumLines([{ amount: 1200, quantity: 1 }, { amount: 900, quantity: 2 }]), 3000);
});
