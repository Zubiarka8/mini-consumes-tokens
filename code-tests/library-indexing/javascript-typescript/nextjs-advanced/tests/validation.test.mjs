import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseProduct, slugify } from '../lib/validation.ts';

test('parseProduct trims the name and derives the slug', () => {
  assert.deepEqual(parseProduct({ name: '  Desk Lamp XL ', price: '3900' }), {
    ok: true,
    value: { name: 'Desk Lamp XL', slug: 'desk-lamp-xl', priceCents: 3900 },
  });
});

test('parseProduct reports every invalid field', () => {
  const result = parseProduct({ name: 'x', price: '-1' });
  assert.equal(result.ok, false);
  assert.deepEqual(Object.keys(result.errors).sort(), ['name', 'priceCents']);
  assert.equal(slugify('--Hello, World--'), 'hello-world');
});
