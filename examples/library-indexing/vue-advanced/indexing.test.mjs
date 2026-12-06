import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('a view calls the injected cart composable from the state module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'useCart' }, 'src/views/ProductView.vue,13,14,javascript_typescript,ProductView,calls,useCart,1,resolved,declared,1,src/state/cart.ts:21', 'src/views/ProductView.vue', 'src/state/cart.ts');
});

test('vue 3 composition api: SFC imports link, template uses and injected methods do not', () => {
  const call = indexProject(import.meta.url);

  // A default-imported SFC resolves to its file and renders by name.
  assert.match(call('find_references', { symbol: 'QuantityInput' }), /src\/views\/ProductView\.vue,20,\d+,javascript_typescript,ProductView,renders,QuantityInput,1,resolved,name,1,src\/components\/QuantityInput\.vue:1/);

  // A composable named after its file: the call resolves, the named import is ambiguous with the module.
  const fetcher = call('find_references', { symbol: 'useFetch' });
  assert.match(fetcher, /src\/views\/CatalogView\.vue,11,\d+,javascript_typescript,CatalogView,calls,useFetch,1,resolved,declared,1,src\/composables\/useFetch\.ts:3/);
  assert.match(fetcher, /src\/views\/CatalogView\.vue,5,10,javascript_typescript,CatalogView,imports,useFetch,1,ambiguous,candidates,2,"src\/composables\/useFetch\.ts:1, src\/composables\/useFetch\.ts:3"/);

  // defineAsyncComponent binds a local of the same name as the SFC.
  assert.match(call('find_references', { symbol: 'ReviewList' }), /src\/views\/ProductView\.vue,23,\d+,javascript_typescript,ProductView,renders,ReviewList,1,ambiguous,candidates,2,"src\/components\/ReviewList\.vue:1, L10"/);

  // An imported helper called only in templates, and a guard passed to beforeEach: imports only.
  const price = call('find_references', { symbol: 'formatPrice' });
  assert.match(price, /3 reference\(s\)/);
  assert.doesNotMatch(price, /,calls,formatPrice,/);
  assert.match(call('find_references', { symbol: 'requireAdmin' }), /1 reference\(s\)[\s\S]*src\/router\.ts,2,\d+,javascript_typescript,router,imports,requireAdmin,/);

  // `cart.add` (template handler and `@add="cart.add"`) records nothing: a possible entry point.
  const dead = call('find_dead_code', { path: 'src' });
  assert.match(dead, /detected: 3/);
  assert.match(dead, /function,add,src\/state\/cart\.ts,11,\d+,[0-9a-f]+,unreviewed,true,"possible entry point \(javascript, object-literal-callback\)/);
  assert.match(dead, /function,get,src\/composables\/useDebounced\.ts,/);

  // Lazy route components are dependency-graph edges.
  const graph = call('get_dependency_graph', { module: 'src/router.ts' });
  assert.match(graph, /src\/router\.ts,src\/views\/ProductView\.vue,1/);
  assert.match(graph, /src\/router\.ts,src\/guards\.ts,1/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 4 declared/);
});
