import { test } from 'node:test';
import assert from 'node:assert/strict';
import { indexProject } from '../indexing-test-helper.mjs';

test('nuxt 4: auto-imports link by unique name only', () => {
  const call = indexProject(import.meta.url);

  // Auto-imported server utils and composables resolve by `name`, never `declared`.
  assert.match(call('find_references', { symbol: 'requireAdmin' }), /server\/api\/products\/index\.post\.ts,2,3,javascript_typescript,index\.post,calls,requireAdmin,1,resolved,name,1,server\/utils\/auth\.ts:3/);
  assert.match(call('find_references', { symbol: 'findProduct' }), /server\/api\/products\/\[id\]\.get\.ts,2,\d+,javascript_typescript,\[id\]\.get,calls,findProduct,1,resolved,name,1,server\/utils\/db\.ts:11/);
  const cart = call('find_references', { symbol: 'useCart' });
  assert.match(cart, /app\/components\/Product\/Card\.vue,3,\d+,javascript_typescript,Card,calls,useCart,1,resolved,name,1,app\/composables\/useCart\.ts:1/);

  // ...and add no dependency-graph edge.
  assert.match(call('get_dependency_graph', { module: 'server/api/products/index.post.ts' }), /edges\[0\]/);

  // A shared util passed by value, or used only in a template, has no app or server reference.
  assert.doesNotMatch(call('find_references', { symbol: 'validateProduct' }), /server\//);
  assert.doesNotMatch(call('find_references', { symbol: 'formatPrice' }), /app\//);

  // A path-prefixed component (components/Product/Card.vue as <ProductCard>) is unresolved.
  assert.match(call('find_references', { symbol: 'ProductCard' }), /app\/pages\/index\.vue,8,\d+,javascript_typescript,index,renders,ProductCard,1,unresolved,,0,/);

  // Negative case: `$fetch.create(...)` links by unique name to an unrelated page function.
  assert.match(call('find_references', { symbol: 'create' }), /app\/plugins\/api\.ts,3,\d+,javascript_typescript,api,calls,create,1,resolved,name,1,app\/pages\/admin\.vue:8/);

  // Convention files export anonymous defaults: the only dead-code candidate is a fetch hook.
  const dead = call('find_dead_code', { path: '.' });
  assert.match(dead, /detected: 1\n/);
  assert.match(dead, /function,onRequest,app\/plugins\/api\.ts,/);
});
