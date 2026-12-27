import { test } from 'node:test';
import assert from 'node:assert/strict';
import { productTimeline } from '../src/animations/catalog.js';
test('creates a paused staggered animation with configurable timing', () => {
  const calls = [];
  const timeline = { from: (...args) => calls.push(args) };
  const gsap = { timeline: options => { assert.deepEqual(options, { paused: true }); return timeline; } };
  const cards = ['first', 'second'];
  assert.equal(productTimeline(gsap, cards, { duration: 1 }), timeline);
  assert.deepEqual(calls, [[cards, { opacity: 0, y: 16, duration: 1, stagger: 0.1 }]]);
});
