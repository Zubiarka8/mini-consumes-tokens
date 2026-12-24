import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the composition root wires the service factory from the domain layer', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'createProductService' }, 'src/app.js,10,15,javascript_typescript,createServices,calls,createProductService,1,resolved,declared,1,src/domain/products/service.js:3', 'src/app.js', 'src/domain/products/service.js');
});

test('layered express app: classes link, injected factory objects do not', () => {
  const call = indexProject(import.meta.url);

  // Error hierarchy: `extends` and `super(...)` resolve to the base class.
  const base = call('find_references', { symbol: 'HttpError' });
  assert.match(base, /src\/http\/errors\.js,9,\d+,javascript_typescript,NotFoundError,extends,HttpError,1,resolved,name,1,L1/);
  assert.match(base, /src\/http\/errors\.js,15,\d+,javascript_typescript,ValidationError,extends,HttpError,1,resolved,name,1,L1/);
  assert.match(base, /src\/http\/middleware\/errors\.js,13,\d+,javascript_typescript,errorHandler,references,HttpError,1,resolved,name,1,src\/http\/errors\.js:1/);

  // A class method called on the injected repository links by receiver.
  assert.match(call('find_references', { symbol: 'insert' }), /src\/domain\/products\/service\.js,14,\d+,javascript_typescript,create,calls,insert,1,ambiguous,receiver,1,src\/domain\/products\/repository\.js:13 in InMemoryProductRepository/);

  // Methods of an object returned by a factory are symbols, but calls through the injected object are not linked.
  assert.match(call('find_symbol', { name: 'forProduct' }), /src\/domain\/reviews\/service\.js,4,5,javascript_typescript,function,forProduct,/);
  assert.match(call('find_references', { symbol: 'forProduct' }), /src\/http\/routes\/reviews\.js,11,\d+,javascript_typescript,reviewsRouter,calls,forProduct,1,unresolved,,0,/);
  assert.doesNotMatch(call('find_references', { symbol: 'get' }), /,resolved,/);

  // Nested router factory and middleware factory resolve across files.
  assert.match(call('find_references', { symbol: 'reviewsRouter' }), /src\/http\/routes\/products\.js,27,\d+,javascript_typescript,productsRouter,calls,reviewsRouter,1,resolved,declared,1,src\/http\/routes\/reviews\.js:4/);
  assert.match(call('find_references', { symbol: 'validateBody' }), /src\/http\/routes\/reviews\.js,13,\d+,javascript_typescript,reviewsRouter,calls,validateBody,1,resolved,declared,1,src\/http\/middleware\/validate\.js:4/);

  // The named function the middleware factory returns is not a symbol; `validate` is the module.
  assert.match(call('find_symbol', { name: 'validate' }), /1 definition\(s\)[\s\S]*src\/http\/middleware\/validate\.js,1,1,javascript_typescript,module,validate,/);

  // Signal handlers passed by value are references to the local function.
  assert.match(call('find_references', { symbol: 'shutdown' }), /src\/server\.js,15,\d+,javascript_typescript,server,references,shutdown,1,resolved,declared,1,L9/);

  const graph = call('get_dependency_graph', { module: 'src/app.js' });
  assert.match(graph, /src\/http\/routes\/index\.js,src\/http\/routes\/products\.js,2/);
  assert.match(graph, /circular dependencies: none/);
  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 1 declared/);
});
