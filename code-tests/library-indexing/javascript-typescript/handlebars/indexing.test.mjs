import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the renderer registers helpers through an unresolved Handlebars environment', () => {
  checkIndex(import.meta.url, 'find_calls', { function: 'createRenderer' }, ',createRenderer,calls,registerHelper,1,unresolved,', 'src/render.js', 'src/helpers.js');
});

test('templates are catalogued only and helper or partial names are not linked', () => {
  const call = indexProject(import.meta.url);
  const other = call('find_files', { category: 'other' });
  assert.match(other, /total: 2/);
  assert.match(other, /templates\/catalog\.hbs,other,,\d+,unknown: unregistered extension \.hbs/);
  assert.match(other, /templates\/partials\/product-card\.hbs,other,,\d+,unknown: unregistered extension \.hbs/);

  const calls = call('find_calls', { function: 'createRenderer' });
  assert.match(calls, /,createRenderer,calls,create,1,unresolved,/);
  assert.match(calls, /,createRenderer,calls,compile,1,unresolved,/);
  assert.doesNotMatch(calls, /,external,/);

  // A helper passed to registerHelper is kept alive by its import only.
  const price = call('find_references', { symbol: 'formatPrice' });
  assert.match(price, /src\/render\.js,3,\d+,javascript_typescript,render,imports,formatPrice,1,resolved,declared,1,src\/helpers\.js:2/);
  assert.doesNotMatch(price, /src\/render\.js,\d+,\d+,javascript_typescript,(createRenderer|render),(calls|references),formatPrice,/);
  assert.doesNotMatch(call('find_references', { symbol: 'productCard' }), /,productCard,/);

  assert.match(call('find_dead_code', { path: 'src' }), /candidates\[0\]/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 1 declared/);
});
