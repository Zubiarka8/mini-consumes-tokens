import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('a hook from the context module resolves across files', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'useCart' }, 'src/components/Header.tsx,6,28,javascript_typescript,Header,calls,useCart,1,resolved,declared,1,src/state/cart-context.tsx:18', 'src/components/Header.tsx', 'src/state/cart-context.tsx');
});

test('react 19 + data router: renders link, route objects and lazy modules do not', () => {
  const call = indexProject(import.meta.url);

  // JSX renders resolve by name, including a provider and a `memo(function …)` component.
  assert.match(call('find_references', { symbol: 'CartProvider' }), /src\/main\.tsx,9,\d+,javascript_typescript,main,renders,CartProvider,1,resolved,name,1,src\/state\/cart-context\.tsx:12/);
  assert.match(call('find_references', { symbol: 'ProductGrid' }), /src\/routes\/products\.tsx,18,\d+,javascript_typescript,ProductsPage,renders,ProductGrid,1,resolved,name,1,src\/components\/ProductGrid\.tsx:14/);
  assert.match(call('find_references', { symbol: 'ProductCard' }), /src\/components\/ProductGrid\.tsx,18,\d+,javascript_typescript,ProductGrid,renders,ProductCard,1,resolved,name,1,L6/);

  // `import { X } from './X.tsx'` also offers the file's module: the named import is ambiguous.
  assert.match(call('find_references', { symbol: 'SearchInput' }), /src\/routes\/products\.tsx,4,10,javascript_typescript,products,imports,SearchInput,1,ambiguous,candidates,2,"src\/components\/SearchInput\.tsx:1, src\/components\/SearchInput\.tsx:4"/);

  // `const Reviews = lazy(() => import(...))` shadows the default export by name.
  assert.match(call('find_references', { symbol: 'Reviews' }), /src\/routes\/product\.tsx,35,\d+,javascript_typescript,ProductPage,renders,Reviews,1,ambiguous,candidates,2,"src\/components\/Reviews\.tsx:4, L8"/);

  // Route objects pass loaders and components by value: only imports are recorded.
  const page = call('find_references', { symbol: 'ProductsPage' });
  assert.match(page, /1 reference\(s\)/);
  assert.match(page, /src\/router\.tsx,4,\d+,javascript_typescript,router,imports,ProductsPage,1,resolved,declared,1,src\/routes\/products\.tsx:11/);

  // `extends Component` imported from 'react' resolves by name to the lazy route's `Component` export.
  assert.match(call('find_references', { symbol: 'Component' }), /src\/components\/ErrorBoundary\.tsx,13,\d+,javascript_typescript,ErrorBoundary,extends,Component,1,resolved,name,1,src\/routes\/admin\.tsx:9/);

  // Type arguments of a heritage clause are not references: `Props` is a dead-code candidate.
  const dead = call('find_dead_code', { path: 'src' });
  assert.match(dead, /detected: 1/);
  assert.match(dead, /interface,Props,src\/components\/ErrorBoundary\.tsx,3,/);

  // The lazy route and dynamic imports are edges of the graph.
  const graph = call('get_dependency_graph', { module: 'src/router.tsx' });
  assert.match(graph, /src\/router\.tsx,src\/routes\/admin\.tsx,1/);
  assert.match(graph, /src\/routes\/product\.tsx,src\/components\/Reviews\.tsx,2/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 5 declared/);
});
