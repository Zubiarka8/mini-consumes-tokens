import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('an express route that renders a view resolves its service import', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'listProducts' }, 'src/routes/products.js,8,70,javascript_typescript,products,calls,listProducts,1,resolved,declared,1,src/services/catalog.js:6', 'src/routes/products.js', 'src/services/catalog.js');
});

test('ejs views are catalogued only and res.render names no view file', () => {
  const call = indexProject(import.meta.url);
  const other = call('find_files', { category: 'other' });
  assert.match(other, /total: 6/);
  assert.match(other, /views\/products\/index\.ejs,other,,\d+,unknown: unregistered extension \.ejs/);
  assert.match(other, /views\/partials\/product-card\.ejs,other,,\d+,unknown: unregistered extension \.ejs/);

  const render = call('find_references', { symbol: 'render' });
  assert.match(render, /src\/routes\/products\.js,8,\d+,javascript_typescript,products,calls,render,1,unresolved,/);
  assert.doesNotMatch(render, /,resolved,/);
  assert.doesNotMatch(call('find_references', { symbol: 'include' }), /,include,/);
  assert.doesNotMatch(call('get_dependency_graph', { module: 'src/routes/products.js' }), /\.ejs/);

  // `app.locals.formatPrice = formatPrice` exposes it to views; only the import is recorded.
  const price = call('find_references', { symbol: 'formatPrice' });
  assert.match(price, /src\/app\.js,4,\d+,javascript_typescript,app,imports,formatPrice,1,resolved,declared,1,src\/services\/catalog\.js:15/);
  assert.doesNotMatch(price, /src\/app\.js,\d+,\d+,javascript_typescript,createApp,/);

  assert.match(call('find_dead_code', { path: 'src' }), /candidates\[0\]/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 2 declared/);
});
