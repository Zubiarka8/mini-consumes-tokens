import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('sveltekit server load resolves the #lib import through package.json imports', () => {
  checkIndex(import.meta.url, 'find_calls', { function: 'load' }, ',load,calls,listProducts,1,resolved,declared,1,src/lib/server/products.js:6', 'src/routes/+page.server.js', 'src/lib/server/products.js');
});

test('svelte components are not indexed and route exports carry no entry-point note', () => {
  const call = indexProject(import.meta.url);
  const other = call('find_files', { category: 'other' });
  assert.match(other, /total: 5/);
  assert.match(other, /src\/routes\/\+page\.svelte,other,,\d+,unknown: unregistered extension \.svelte/);
  assert.doesNotMatch(call('list_symbols', { path: 'src/routes' }), /\.svelte,/);

  const dead = call('find_dead_code', { path: 'src' });
  assert.match(dead, /function,load,src\/routes\/\+page\.server\.js,3,/);
  assert.match(dead, /function,load,src\/routes\/products\/\[id\]\/\+page\.server\.js,4,/);
  assert.match(dead, /function,GET,src\/routes\/api\/products\/\+server\.js,4,/);
  assert.doesNotMatch(dead, /possible entry point/);
  assert.doesNotMatch(dead, /,formatPrice,|,addToCart,/);

  assert.match(call('find_calls', { function: 'GET' }), /,GET,calls,json,1,unresolved,/);
  assert.match(call('find_references', { symbol: '$state' }), /src\/lib\/cart\.svelte\.js,1,\d+,javascript_typescript,cart\.svelte,calls,\$state,1,unresolved,/);
  assert.match(call('find_references', { symbol: 'addToCart' }), /src\/lib\/index\.js,2,\d+,javascript_typescript,index,references,addToCart,1,resolved,name,1,src\/lib\/cart\.svelte\.js:3/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 5 declared/);
});
