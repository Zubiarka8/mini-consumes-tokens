import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the cart store method calls the pure cart helper', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'withProduct' }, 'src/app/core/cart.store.ts,13,34,javascript_typescript,add,calls,withProduct,1,resolved,declared,1,src/app/core/cart-math.ts:8', 'src/app/core/cart.store.ts', 'src/app/core/cart-math.ts');
});

test('angular standalone app: DI tokens, functional providers and lazy routes keep only imports', () => {
  const call = indexProject(import.meta.url);

  // inject(CartStore) and imports: [ProductCardComponent] record no use beyond the import.
  const store = call('find_references', { symbol: 'CartStore' });
  assert.match(store, /4 reference\(s\)/);
  assert.doesNotMatch(store, /,(calls|references),CartStore,/);
  assert.match(call('find_references', { symbol: 'ProductCardComponent' }), /1 reference\(s\)[\s\S]*product-list\.component,imports,ProductCardComponent,1,resolved,declared,1,src\/app\/products\/product-card\.component\.ts:15/);

  // Functional interceptor, guard and resolver are passed by value.
  assert.match(call('find_references', { symbol: 'authInterceptor' }), /1 reference\(s\)[\s\S]*src\/app\/app\.config\.ts,5,10,javascript_typescript,app\.config,imports,authInterceptor,/);
  assert.match(call('find_references', { symbol: 'adminGuard' }), /1 reference\(s\)[\s\S]*src\/app\/app\.routes\.ts,2,10,javascript_typescript,app\.routes,imports,adminGuard,/);

  // `.then((m) => m.AdminComponent)` names nothing: the lazily loaded component looks dead.
  assert.match(call('find_references', { symbol: 'AdminComponent' }), /No reference\(s\) found/);
  assert.match(call('find_dead_code', { path: 'src' }), /detected: 1\n[\s\S]*class,AdminComponent,src\/app\/admin\/admin\.component\.ts,10,12,[0-9a-f]+,unreviewed,true\n/);

  // A method called only from a template (`cart.add($event)`) has no reference.
  assert.match(call('find_references', { symbol: 'add' }), /No reference\(s\) found/);

  // The dynamic import()s are still dependency-graph edges.
  const graph = call('get_dependency_graph', { module: 'src/app/app.routes.ts' });
  assert.match(graph, /src\/app\/app\.routes\.ts,src\/app\/admin\/admin\.component\.ts,1/);
  assert.match(graph, /src\/app\/app\.routes\.ts,src\/app\/products\/products\.routes\.ts,1/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 5 declared/);
});
