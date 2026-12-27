import { test } from 'node:test';
import assert from 'node:assert/strict';
import { loadReport, percent, summarize } from '../src/data/report.js';

test('percent handles an empty whole', () => {
  assert.equal(percent(1, 0), 0);
  assert.equal(percent(1, 4), 25);
});

test('the summary adds every team', () => {
  assert.deepEqual(summarize(loadReport()), { closed: 60, opened: 55, ratio: 52 });
});
