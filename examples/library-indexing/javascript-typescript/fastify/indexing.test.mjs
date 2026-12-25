import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('fastify indexing records the instance factory and the plugin imports', () => {
  checkIndex(import.meta.url, 'find_calls', { function: 'buildApp' }, ',calls,Fastify,1,unresolved,', 'src/app.js', 'src/plugins/catalog.js');
});

test('fastify plugins, routes, hooks and decorators are ordinary values and calls', () => {
  const call = indexProject(import.meta.url);
  assert.match(call('find_references', { symbol: 'catalogPlugin' }), /src\/plugins\/catalog\.js,9,\d+,javascript_typescript,catalog,references,catalogPlugin,1,resolved,declared,1,L5/);
  for (const name of ['showProduct', 'startTimer', 'productBody']) {
    const references = call('find_references', { symbol: name });
    assert.match(references, new RegExp(`,imports,${name},1,resolved,`));
    assert.doesNotMatch(references, new RegExp(`,references,${name},`));
  }
  assert.match(call('find_calls', { function: 'buildApp' }), /src\/app\.js,8,\d+,javascript_typescript,buildApp,calls,addHook,1,unresolved,/);
  assert.match(call('find_calls', { function: 'showProduct' }), /,showProduct,calls,find,1,unresolved,/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 2 declared/);
  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
});
