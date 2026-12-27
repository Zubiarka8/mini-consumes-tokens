import { test } from 'node:test';
import assert from 'node:assert/strict';
import { durationFor, staggerFor } from '../src/animations/timing.js';

test('stagger shrinks with many targets and is capped for few', () => {
  assert.equal(staggerFor(2), 0.08);
  assert.equal(staggerFor(10), 0.06);
});

test('short distances keep a minimum duration', () => {
  assert.equal(durationFor(80), 0.2);
  assert.equal(durationFor(1600), 2);
});
