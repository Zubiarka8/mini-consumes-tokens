import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../../indexing-test-helper.mjs';

test('lodash indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_calls", {"function": "summarize"}, ",calls,map,1,external,", "src/main.js", "src/app.js");
});

test('the entry point calls the cleaning step from the pipeline module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'cleanOrders' }, 'src/order-report.js,22,36,javascript_typescript,showOrderReport,calls,cleanOrders,1,resolved,declared,1,src/pipeline/orders.js:16', 'src/order-report.js', 'src/pipeline/orders.js');
});

test('lodash pipelines: project calls link, lodash calls and mixins do not', () => {
  const call = indexProject(import.meta.url);

  // A local function passed by value as an iteratee or a flow step is a reference.
  assert.match(call('find_references', { symbol: 'normalize' }), /src\/pipeline\/orders\.js,17,\d+,javascript_typescript,cleanOrders,references,normalize,1,resolved,declared,1,L7/);
  assert.match(call('find_references', { symbol: 'revenueByRegion' }), /src\/pipeline\/metrics\.js,21,\d+,javascript_typescript,metrics,references,revenueByRegion,1,resolved,declared,1,L5/);

  // Limitation: an imported function passed by value is only an import, never a reference.
  const lineTotal = call('find_references', { symbol: 'lineTotal' });
  assert.match(lineTotal, /src\/pipeline\/metrics\.js,3,\d+,javascript_typescript,metrics,imports,lineTotal,1,resolved,declared,1,src\/pipeline\/orders\.js:3/);
  assert.doesNotMatch(lineTotal, /,references,lineTotal,/);
  assert.doesNotMatch(call('find_references', { symbol: 'reportPipeline' }), /src\/lib\/cache\.js,5,/);

  // The compiled template is a project binding, so calling it links locally.
  const report = call('find_calls', { function: 'formatReport' });
  assert.match(report, /src\/pipeline\/format\.js,11,\d+,javascript_typescript,formatReport,calls,row,1,resolved,declared,1,L4/);
  assert.match(report, /src\/pipeline\/format\.js,11,\d+,javascript_typescript,formatReport,calls,formatMoney,1,resolved,declared,1,L6/);

  // Negative cases: `_.x` calls are external; chained and per-method module calls stay unresolved.
  assert.match(report, /src\/pipeline\/format\.js,11,\d+,javascript_typescript,formatReport,calls,map,1,external,,0,/);
  const revenue = call('find_calls', { function: 'revenueByRegion' });
  assert.match(revenue, /src\/pipeline\/metrics\.js,6,\d+,javascript_typescript,revenueByRegion,calls,chain,1,external,,0,/);
  assert.match(revenue, /src\/pipeline\/metrics\.js,7,\d+,javascript_typescript,revenueByRegion,calls,groupBy,1,unresolved,,0,/);
  assert.match(revenue, /src\/pipeline\/metrics\.js,8,\d+,javascript_typescript,revenueByRegion,calls,sumBy,1,unresolved,,0,/);

  // A mixin is reached through `_`, so the call does not link to the project function.
  const percent = call('find_references', { symbol: 'percentOf' });
  assert.match(percent, /src\/lib\/mixins\.js,9,\d+,javascript_typescript,installMixins,references,percentOf,1,resolved,declared,1,L3/);
  assert.match(percent, /src\/order-report\.js,19,\d+,javascript_typescript,showOrderReport,calls,percentOf,1,external,,0,/);

  // Wrappers built by memoize and debounce are project bindings.
  const main = call('find_calls', { function: 'showOrderReport' });
  assert.match(main, /src\/order-report\.js,17,\d+,javascript_typescript,showOrderReport,calls,cachedRevenue,1,resolved,declared,1,src\/lib\/cache\.js:5/);
  assert.match(main, /src\/order-report\.js,20,\d+,javascript_typescript,showOrderReport,calls,createSaver,1,resolved,declared,1,src\/lib\/cache\.js:7/);
  assert.match(main, /src\/order-report\.js,21,\d+,javascript_typescript,showOrderReport,calls,save,1,unresolved,,0,/);

  assert.match(call('get_dependency_graph', { module: 'src/main.js' }), /circular dependencies: none/);
  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 1 declared/);
});
