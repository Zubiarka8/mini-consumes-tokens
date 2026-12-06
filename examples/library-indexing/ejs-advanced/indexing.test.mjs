import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the receipt route renders through the mail module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'receiptHtml' }, 'src/routes/orders.js,20,20,javascript_typescript,ordersRouter,calls,receiptHtml,1,resolved,declared,1,src/mail/render.js:19', 'src/routes/orders.js', 'src/mail/render.js');
});

test('ejs options, loaders and compiled templates: project functions link, EJS and Express calls do not', () => {
  const call = indexProject(import.meta.url);

  // Route handlers reach services and a compiled template held in a const.
  const routes = call('find_calls', { function: 'ordersRouter' });
  assert.match(routes, /src\/routes\/orders\.js,9,\d+,javascript_typescript,ordersRouter,calls,listOrders,1,resolved,declared,1,src\/services\/orders\.js:6/);
  assert.match(routes, /src\/routes\/orders\.js,14,\d+,javascript_typescript,ordersRouter,calls,ordersCsv,1,resolved,declared,1,src\/mail\/render\.js:30/);
  assert.match(routes, /src\/routes\/orders\.js,18,\d+,javascript_typescript,ordersRouter,calls,findOrder,1,resolved,declared,1,src\/services\/orders\.js:10/);
  assert.match(call('find_calls', { function: 'receiptHtml' }), /src\/mail\/render\.js,21,\d+,javascript_typescript,receiptHtml,calls,orderTotal,1,resolved,declared,1,src\/services\/orders\.js:14/);

  // A local `escape` option and a local `ejs.fileLoader` are resolved `references` rows.
  assert.match(call('find_references', { symbol: 'escapeCsv' }), /src\/mail\/render\.js,6,\d+,javascript_typescript,render,references,escapeCsv,1,resolved,declared,1,L8/);
  assert.match(call('find_references', { symbol: 'loadTemplate' }), /src\/mail\/render\.js,17,\d+,javascript_typescript,render,references,loadTemplate,1,resolved,declared,1,L13/);

  // Negative cases: `ejs.renderFile`, `res.render` and Express calls are unresolved.
  assert.match(call('find_calls', { function: 'receiptHtml' }), /src\/mail\/render\.js,21,\d+,javascript_typescript,receiptHtml,calls,renderFile,1,unresolved,,0,/);
  assert.match(routes, /src\/routes\/orders\.js,10,\d+,javascript_typescript,ordersRouter,calls,render,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'createApp' }), /src\/app\.js,7,\d+,javascript_typescript,createApp,calls,set,1,unresolved,,0,/);

  // Limitations: imported functions used as values (`orders.map(orderTotal)`,
  // `app.locals.formatDate = formatDate`) only have import rows, and calls inside
  // `.ejs` views are not indexed.
  assert.doesNotMatch(call('find_references', { symbol: 'orderTotal' }), /src\/routes\/orders\.js,10,/);
  const formatDate = call('find_references', { symbol: 'formatDate' });
  assert.match(formatDate, /src\/app\.js,2,\d+,javascript_typescript,app,imports,formatDate,1,resolved,declared/);
  assert.doesNotMatch(formatDate, /views\//);

  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_dependency_graph', { module: 'src/server.js' }), /circular dependencies: none/);
});
