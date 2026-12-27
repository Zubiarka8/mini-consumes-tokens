import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the entry point builds the engine from the engine module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'createEngine' }, 'src/index.js,17,18,javascript_typescript,main,calls,createEngine,1,resolved,declared,1,src/engine.js:11', 'src/index.js', 'src/engine.js');
});

test('handlebars environments, helpers and partials: project helpers link, Handlebars calls do not', () => {
  const call = indexProject(import.meta.url);

  // Helpers called while registering, and private helpers of block helpers, resolve.
  const engine = call('find_calls', { function: 'createEngine' });
  assert.match(engine, /src\/engine\.js,15,\d+,javascript_typescript,createEngine,calls,formatMoney,1,resolved,declared,1,src\/helpers\/money\.js:1/);
  assert.match(engine, /src\/engine\.js,15,\d+,javascript_typescript,createEngine,calls,sumLines,1,resolved,declared,1,src\/helpers\/money\.js:5/);
  assert.match(engine, /src\/engine\.js,18,\d+,javascript_typescript,createEngine,calls,makeLink,1,resolved,declared,1,src\/helpers\/blocks\.js:11/);
  assert.match(engine, /src\/engine\.js,19,\d+,javascript_typescript,createEngine,calls,read,1,resolved,declared,1,L6/);
  const blocks = call('find_calls', { function: 'ifOverdue' });
  assert.match(blocks, /src\/helpers\/blocks\.js,7,\d+,javascript_typescript,ifOverdue,calls,isOverdue,1,resolved,declared,1,L1/);

  // Negative cases: environment, helper `options` and `Utils` calls are unresolved.
  assert.match(engine, /src\/engine\.js,12,\d+,javascript_typescript,createEngine,calls,create,1,unresolved,,0,/);
  assert.match(engine, /src\/engine\.js,13,\d+,javascript_typescript,createEngine,calls,registerHelper,1,unresolved,,0,/);
  assert.match(engine, /src\/engine\.js,20,\d+,javascript_typescript,createEngine,calls,compile,1,unresolved,,0,/);
  assert.match(blocks, /src\/helpers\/blocks\.js,7,\d+,javascript_typescript,ifOverdue,calls,fn,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'makeLink' }), /src\/helpers\/blocks\.js,13,\d+,javascript_typescript,makeLink,calls,escapeExpression,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'main' }), /src\/index\.js,18,\d+,javascript_typescript,main,calls,invoice,1,unresolved,,0,/);

  // Limitations: a helper registered by value only has its import row, and
  // helper names used in `.hbs` templates (`money`, `ifOverdue`) are not linked.
  const overdue = call('find_references', { symbol: 'ifOverdue' });
  assert.match(overdue, /src\/engine\.js,3,\d+,javascript_typescript,engine,imports,ifOverdue,1,resolved,declared/);
  assert.doesNotMatch(overdue, /templates\//);

  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_dependency_graph', { module: 'src/index.js' }), /circular dependencies: none/);
});
