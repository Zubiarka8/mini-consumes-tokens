import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the site build compiles the report through the compile module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'compileReport' }, 'src/build/site.js,7,24,javascript_typescript,buildSite,calls,compileReport,1,resolved,declared,1,src/build/compile.js:4', 'src/build/site.js', 'src/build/compile.js');
});

test('pug compile options, filters and client templates: project functions link, Pug calls do not', () => {
  const call = indexProject(import.meta.url);

  const site = call('find_calls', { function: 'buildSite' });
  assert.match(site, /src\/build\/site\.js,6,\d+,javascript_typescript,buildSite,calls,loadReport,1,resolved,declared,1,src\/data\/report\.js:1/);
  assert.match(site, /src\/build\/site\.js,9,\d+,javascript_typescript,buildSite,calls,summarize,1,resolved,declared,1,src\/data\/report\.js:15/);
  assert.match(site, /src\/build\/site\.js,10,\d+,javascript_typescript,buildSite,calls,badgeClientSource,1,resolved,declared,1,src\/build\/compile\.js:14/);

  // A local filter function in the `filters` option object is a resolved `references` row.
  assert.match(call('find_references', { symbol: 'money' }), /src\/build\/filters\.js,7,\d+,javascript_typescript,filters,references,money,1,resolved,declared,1,L2/);

  // Negative cases: Pug API calls and the compiled function held in a local are unresolved.
  assert.match(call('find_calls', { function: 'compileReport' }), /src\/build\/compile\.js,5,\d+,javascript_typescript,compileReport,calls,compileFile,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'badgeClientSource' }), /src\/build\/compile\.js,15,\d+,javascript_typescript,badgeClientSource,calls,compileFileClient,1,unresolved,,0,/);
  assert.match(site, /src\/build\/site\.js,9,\d+,javascript_typescript,buildSite,calls,renderReport,1,unresolved,,0,/);

  // Limitation: `filters` is both the module name and its exported const, so
  // the named import is ambiguous between the two.
  assert.match(call('find_references', { symbol: 'filters' }), /src\/build\/compile\.js,2,10,javascript_typescript,compile,imports,filters,1,ambiguous,candidates,2,/);

  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_dependency_graph', { module: 'src/main.js' }), /circular dependencies: none/);
});
