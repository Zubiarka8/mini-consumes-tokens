import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the server action calls the data layer', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'insertProduct' }, 'app/actions.ts,18,25,javascript_typescript,createProduct,calls,insertProduct,1,resolved,declared,1,lib/db.ts:20', 'app/actions.ts', 'lib/db.ts');
});

test('next.js 16 app router: file conventions are possible entry points', () => {
  const call = indexProject(import.meta.url);
  const dead = call('find_dead_code', { path: '.' });
  assert.match(dead, /detected: 11/);
  const appRouter = (name, path) => new RegExp(`function,${name},${path.replace(/[()[\]/.]/g, '\\$&')},\\d+,\\d+,[0-9a-f]+,unreviewed,true,"possible entry point \\(next\\.js, app-router-file-convention\\)`);
  for (const [name, path] of [
    ['RootLayout', 'app/layout.tsx'],
    ['HomePage', 'app/(shop)/page.tsx'],
    ['Loading', 'app/(shop)/loading.tsx'],
    ['ShopError', 'app/(shop)/error.tsx'],
    ['ProductNotFound', 'app/(shop)/products/[slug]/not-found.tsx'],
    ['generateStaticParams', 'app/(shop)/products/[slug]/page.tsx'],
    ['generateMetadata', 'app/(shop)/products/[slug]/page.tsx'],
    ['NewProductPage', 'app/(admin)/admin/products/new/page.tsx'],
    ['GET', 'app/api/products/[slug]/route.ts'],
  ]) {
    assert.match(dead, appRouter(name, path));
  }
  assert.match(dead, /function,proxy,proxy\.ts,\d+,\d+,[0-9a-f]+,unreviewed,true,"possible entry point \(next\.js, proxy-file-convention\)/);

  // A server action passed by value to useActionState keeps only its import row.
  const action = call('find_references', { symbol: 'createProduct' });
  assert.match(action, /1 reference\(s\)/);
  assert.match(action, /components\/ProductForm\.tsx,4,\d+,javascript_typescript,ProductForm,imports,createProduct,1,resolved,declared,1,app\/actions\.ts:13/);

  // The proxy imports the cookie name from the session module.
  assert.match(call('find_references', { symbol: 'ADMIN_COOKIE' }), /proxy\.ts,2,\d+,javascript_typescript,proxy,imports,ADMIN_COOKIE,1,resolved,declared,1,lib\/session\.ts:4/);

  // Route-group and dynamic-segment paths resolve like any other directory.
  assert.match(call('find_references', { symbol: 'findProduct' }), /app\/api\/products\/\[slug\]\/route\.ts,4,\d+,javascript_typescript,GET,calls,findProduct,1,resolved,declared,1,lib\/db\.ts:16/);
  assert.match(call('find_references', { symbol: 'PriceTag' }), /app\/\(shop\)\/products\/\[slug\]\/page\.tsx,23,\d+,javascript_typescript,ProductPage,renders,PriceTag,1,resolved,name,1,components\/PriceTag\.tsx:1/);

  const graph = call('get_dependency_graph', { module: 'app/actions.ts' });
  assert.match(graph, /external imports \(3\):\n\s+cookies\n\s+redirect\n\s+revalidatePath\n/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 3 declared/);
});
