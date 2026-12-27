import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cartReducer, cartTotal } from '../src/state/cart-reducer.ts';

const lamp = { id: 'p1', name: 'Lamp', priceCents: 3900 };
const pen = { id: 'p2', name: 'Pen', priceCents: 150 };

test('adding the same product twice increases its quantity', () => {
  let lines = cartReducer([], { type: 'added', product: lamp });
  lines = cartReducer(lines, { type: 'added', product: lamp });
  lines = cartReducer(lines, { type: 'added', product: pen });
  assert.deepEqual(lines.map((l) => [l.product.id, l.quantity]), [['p1', 2], ['p2', 1]]);
  assert.equal(cartTotal(lines), 7950);
});

test('remove and clear never mutate the previous state', () => {
  const before = cartReducer([], { type: 'added', product: pen });
  const after = cartReducer(before, { type: 'removed', productId: 'p2' });
  assert.equal(before.length, 1);
  assert.deepEqual(after, []);
  assert.deepEqual(cartReducer(before, { type: 'cleared' }), []);
});
