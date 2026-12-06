import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('a route calls the receipt builder that wraps a compiled pug template', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'buildReceipt' }, 'src/routes/orders.js,8,25,javascript_typescript,orders,calls,buildReceipt,1,resolved,declared,1,src/mail/receipt.js:10', 'src/routes/orders.js', 'src/mail/receipt.js');
});

test('pug views are catalogued only and template links are not recorded', () => {
  const call = indexProject(import.meta.url);
  const other = call('find_files', { category: 'other' });
  assert.match(other, /total: 6/);
  assert.match(other, /views\/layouts\/base\.pug,other,,\d+,unknown: unregistered extension \.pug/);
  assert.match(other, /views\/mixins\/product\.pug,other,,\d+,unknown: unregistered extension \.pug/);

  // The compiled template function is a local; calling it resolves to its declaration line.
  assert.match(call('find_references', { symbol: 'renderReceipt' }), /src\/mail\/receipt\.js,12,\d+,javascript_typescript,buildReceipt,calls,renderReceipt,1,resolved,declared,1,L8/);
  const compile = call('find_references', { symbol: 'compileFile' });
  assert.match(compile, /src\/mail\/receipt\.js,8,\d+,javascript_typescript,receipt,calls,compileFile,1,unresolved,/);
  assert.doesNotMatch(compile, /,external,/);

  const render = call('find_references', { symbol: 'render' });
  assert.match(render, /src\/routes\/products\.js,7,\d+,javascript_typescript,products,calls,render,1,unresolved,/);
  assert.doesNotMatch(render, /,resolved,/);
  for (const name of ['productCard', 'content', 'footer']) {
    assert.match(call('find_references', { symbol: name }), /No reference\(s\) found/);
  }
  assert.doesNotMatch(call('get_dependency_graph', { module: 'src/mail/receipt.js' }), /\.pug/);

  // `formatPrice` reaches views through app.locals and the template locals: only imports are recorded.
  const price = call('find_references', { symbol: 'formatPrice' });
  assert.match(price, /src\/mail\/receipt\.js,3,\d+,javascript_typescript,receipt,imports,formatPrice,1,resolved,declared,1,src\/services\/catalog\.js:14/);
  assert.doesNotMatch(price, /src\/(app|mail\/receipt)\.js,\d+,\d+,javascript_typescript,\w+,(calls|references),formatPrice/);

  assert.match(call('find_dead_code', { path: 'src' }), /candidates\[0\]/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 2 declared/);
});
