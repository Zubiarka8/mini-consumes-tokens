import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('a server island component calls the reviews store', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'listReviews' }, 'src/components/Reviews.astro,8,17,javascript_typescript,Reviews,calls,listReviews,1,resolved,declared,1,src/lib/reviews.ts:8', 'src/components/Reviews.astro', 'src/lib/reviews.ts');
});

test('astro 7: actions, middleware, collections and implicit Props', () => {
  const call = indexProject(import.meta.url);

  // A call inside an action handler is owned by the actions module.
  assert.match(call('find_references', { symbol: 'saveReview' }), /src\/actions\/index\.ts,11,\d+,javascript_typescript,index,calls,saveReview,1,resolved,declared,1,src\/lib\/reviews\.ts:12/);
  // `actions.addReview` in a page names nothing.
  assert.match(call('find_references', { symbol: 'addReview' }), /No reference\(s\) found/);

  // Middleware stored in consts by defineMiddleware(...) gets no row from sequence(...).
  assert.match(call('find_references', { symbol: 'authenticate' }), /No reference\(s\) found/);
  assert.match(call('find_references', { symbol: 'readUser' }), /src\/middleware\.ts,5,\d+,javascript_typescript,middleware,calls,readUser,1,resolved,declared,1,src\/lib\/session\.ts:3/);

  // A server island (`server:defer`) renders like any component; a template-only call keeps its import.
  assert.match(call('find_references', { symbol: 'Reviews' }), /src\/pages\/products\/\[id\]\.astro,24,\d+,javascript_typescript,\[id\],renders,Reviews,1,resolved,name,1,src\/components\/Reviews\.astro:1/);
  assert.doesNotMatch(call('find_references', { symbol: 'formatPrice' }), /PriceTag,calls,formatPrice/);

  // Props interfaces and the App.Locals augmentation are dead-code candidates with no note.
  const dead = call('find_dead_code', { path: 'src' });
  assert.match(dead, /detected: 5\n/);
  for (const path of ['src/components/PriceTag.astro', 'src/components/Reviews.astro', 'src/layouts/Base.astro']) {
    assert.ok(dead.includes(`interface,Props,${path},`), path);
  }
  assert.match(dead, /interface,Locals,src\/env\.d\.ts,2,4,[0-9a-f]+,unreviewed,true,\n/);
  assert.match(dead, /function,getStaticPaths,src\/pages\/products\/\[id\]\.astro,8,11,[0-9a-f]+,unreviewed,true,"possible entry point \(astro, astro-page-convention\)/);

  const graph = call('get_dependency_graph', { module: 'src/pages/products/[id].astro' });
  assert.match(graph, /src\/components\/Reviews\.astro,src\/lib\/reviews\.ts,2/);
  assert.match(graph, /src\/pages\/products\/\[id\]\.astro,src\/layouts\/Base\.astro,1/);
});
