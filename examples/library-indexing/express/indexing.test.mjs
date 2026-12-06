import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('express indexing records the app factory call and its router import', () => {
  checkIndex(import.meta.url, 'find_calls', { function: 'createApp' }, ',calls,express,1,unresolved,', 'src/app.js', 'src/routes/products.js');
});

test('express route handlers are linked as values, never as routes', () => {
  const call = indexProject(import.meta.url);
  const handler = call('find_references', { symbol: 'indexProducts' });
  assert.match(handler, /src\/routes\/products\.js,2,\d+,javascript_typescript,products,imports,indexProducts,1,resolved,declared,1,src\/controllers\/products\.js:3/);
  assert.doesNotMatch(handler, /,references,indexProducts,/);
  assert.match(call('find_references', { symbol: 'health' }), /src\/app\.js,\d+,\d+,javascript_typescript,createApp,references,health,1,resolved,declared,1,L6/);
  const graph = call('get_dependency_graph', { module: 'src/app.js' });
  assert.match(graph, /src\/routes\/products\.js,src\/middleware\/requireApiKey\.js,2/);
  assert.match(graph, /external imports \(2\):\n\s+Router\n\s+express\n/);
  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 1 declared/);
});
