import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('an auto-imported server util resolves by name from a server route', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'listProducts' }, 'server/api/products.get.ts,3,10,javascript_typescript,products.get,calls,listProducts,1,resolved,name,1,server/utils/catalog.ts:12', 'tests/catalog.test.mjs', 'server/utils/catalog.ts');
});

test('nuxt auto-imports link by name only and add no import edge', () => {
  const call = indexProject(import.meta.url);
  assert.match(call('find_references', { symbol: 'findProduct' }), /server\/api\/products\/\[id\]\.get\.ts,2,\d+,javascript_typescript,\[id\]\.get,calls,findProduct,1,resolved,name,1,server\/utils\/catalog\.ts:17/);
  const usePrice = call('find_references', { symbol: 'usePrice' });
  assert.match(usePrice, /app\/components\/ProductCard\.vue,3,\d+,javascript_typescript,ProductCard,calls,usePrice,1,resolved,name,1,app\/composables\/usePrice\.ts:5/);
  assert.match(usePrice, /app\/pages\/products\/\[id\]\.vue,3,\d+,javascript_typescript,\[id\],calls,usePrice,1,resolved,name,/);
  assert.match(call('find_references', { symbol: 'ProductCard' }), /app\/pages\/index\.vue,12,\d+,javascript_typescript,index,renders,ProductCard,1,resolved,name,1,app\/components\/ProductCard\.vue:1/);

  assert.match(call('get_dependency_graph', { module: 'server/api/products.get.ts' }), /edges\[0\]/);
  assert.match(call('get_dependency_graph', { module: 'app/pages/index.vue' }), /edges\[0\]/);

  assert.match(call('find_references', { symbol: 'defineEventHandler' }), /server\/api\/products\.get\.ts,1,\d+,javascript_typescript,products\.get,calls,defineEventHandler,1,unresolved,/);
  assert.match(call('find_references', { symbol: 'useFetch' }), /app\/pages\/index\.vue,3,\d+,javascript_typescript,index,calls,useFetch,1,unresolved,/);
  assert.match(call('find_references', { symbol: 'NuxtLink' }), /app\/layouts\/default\.vue,4,\d+,javascript_typescript,default,renders,NuxtLink,1,unresolved,/);
  assert.match(call('find_dead_code', { path: '.' }), /status: no_candidates/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 1 declared/);
});
