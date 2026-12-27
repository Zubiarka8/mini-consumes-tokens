import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerCatalogueTests, selectCatalogueMode } from '../src/features/capabilities.js';
test('registers capability checks and selects an appropriate mode', () => {
  const modernizr = { addTest(name, check) { this[name] = check(); } };
  const document = { createElement: name => name === 'dialog' ? { showModal() {} } : { content: {} } };
  registerCatalogueTests(modernizr, document);
  assert.equal(selectCatalogueMode(modernizr), 'interactive');
  modernizr.productdialog = false;
  assert.equal(selectCatalogueMode(modernizr), 'basic');
});
