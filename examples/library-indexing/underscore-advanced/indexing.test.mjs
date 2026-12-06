import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the entry point groups books through the catalog module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'shelves' }, 'src/main.js,13,22,javascript_typescript,main,calls,shelves,1,resolved,declared,1,src/catalog/shelf.js:11', 'src/main.js', 'src/catalog/shelf.js');
});

test('underscore chains, partials and templates: project functions link, underscore calls do not', () => {
  const call = indexProject(import.meta.url);

  // Project calls across modules resolve, including a compiled template held in a const.
  const main = call('find_calls', { function: 'main' });
  assert.match(main, /src\/main\.js,13,\d+,javascript_typescript,main,calls,renderShelf,1,resolved,declared,1,src\/ui\/templates\.js:8/);
  assert.match(main, /src\/main\.js,15,\d+,javascript_typescript,main,calls,clearance,1,resolved,declared,1,src\/catalog\/shelf\.js:9/);
  assert.match(main, /src\/main\.js,16,\d+,javascript_typescript,main,calls,bindSearch,1,resolved,declared,1,src\/ui\/search\.js:7/);
  assert.match(call('find_calls', { function: 'renderShelf' }), /src\/ui\/templates\.js,9,\d+,javascript_typescript,renderShelf,calls,bookRow,1,resolved,declared,1,L6/);

  // A local function bound with `_.partial`/`partial` is a resolved `references` row.
  assert.match(call('find_references', { symbol: 'discounted' }), /src\/catalog\/shelf\.js,9,\d+,javascript_typescript,shelf,references,discounted,1,resolved,declared,1,L5/);
  assert.match(call('find_references', { symbol: 'matches' }), /src\/ui\/search\.js,9,\d+,javascript_typescript,bindSearch,references,matches,1,resolved,declared,1,L3/);

  // Negative cases: `_.x(...)` is external; chained steps and named underscore imports are unresolved.
  const shelves = call('find_calls', { function: 'shelves' });
  assert.match(shelves, /src\/catalog\/shelf\.js,12,\d+,javascript_typescript,shelves,calls,chain,1,external,,0,/);
  assert.match(shelves, /src\/catalog\/shelf\.js,15,\d+,javascript_typescript,shelves,calls,groupBy,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'byIsbn' }), /src\/catalog\/shelf\.js,20,\d+,javascript_typescript,byIsbn,calls,indexBy,1,unresolved,,0,/);
  assert.match(main, /src\/main\.js,16,\d+,javascript_typescript,main,calls,pluck,1,external,,0,/);

  // Limitations: an imported function passed to `.filter` only has its import row,
  // and a `_.mixin` function is not a symbol, so `_.capitalize(...)` stays external.
  const inStock = call('find_references', { symbol: 'inStock' });
  assert.match(inStock, /src\/catalog\/shelf\.js,3,\d+,javascript_typescript,shelf,imports,inStock,1,resolved,declared/);
  assert.doesNotMatch(inStock, /src\/catalog\/shelf\.js,13,/);
  assert.match(main, /src\/main\.js,13,\d+,javascript_typescript,main,calls,capitalize,1,external,,0,/);

  assert.match(call('find_dead_code', { path: 'src' }), /detected: 0/);
  assert.match(call('get_dependency_graph', { module: 'src/main.js' }), /circular dependencies: none/);
});
