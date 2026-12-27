import { test } from 'node:test';
import assert from 'node:assert/strict';
import { imageFormat, layoutFor, prefixed } from '../src/features/layout.js';

test('the layout falls back when flex gap is missing', () => {
  assert.equal(layoutFor({ flexgap: false, wide: true }), 'stacked');
  assert.equal(layoutFor({ flexgap: true, wide: true }), 'grid');
  assert.equal(layoutFor({ flexgap: true, wide: false }), 'columns');
});

test('images and custom properties are named from detection results', () => {
  assert.equal(imageFormat(true), 'webp');
  assert.equal(imageFormat(false), 'jpeg');
  assert.equal(prefixed('transform'), '--app-transform');
});
