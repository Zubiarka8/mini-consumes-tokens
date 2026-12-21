import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validateProduct } from '../shared/utils/validate.ts';
import { formatPrice } from '../shared/utils/money.ts';

test('validateProduct trims the name and rejects a fractional price', () => {
  assert.deepEqual(validateProduct({ name: ' Lamp ', priceCents: 3900 }), { name: 'Lamp', priceCents: 3900 });
  assert.throws(() => validateProduct({ name: 'Lamp', priceCents: 1.5 }), /non-negative integer/);
  assert.throws(() => validateProduct(null), /at least 2 characters/);
  assert.equal(formatPrice(3900), '€39.00');
});
