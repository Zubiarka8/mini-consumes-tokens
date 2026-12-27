import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the repository plugin constructs the domain repository class', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'ProductRepository' }, 'src/plugins/repository.ts,12,36,javascript_typescript,repository,calls,ProductRepository,1,resolved,declared,1,src/domain/product-repository.ts:3', 'src/plugins/repository.ts', 'src/domain/product-repository.ts');
});

test('typescript fastify app: types link, autoload and decorators do not', () => {
  const call = indexProject(import.meta.url);

  // Generic interface implemented by the class, and type-only imports.
  assert.match(call('find_references', { symbol: 'Repository' }), /src\/domain\/product-repository\.ts,3,\d+,javascript_typescript,ProductRepository,implements,Repository,1,resolved,name,1,src\/domain\/types\.ts:9/);
  assert.match(call('find_references', { symbol: 'NewProduct' }), /src\/routes\/api\/products\/index\.ts,18,\d+,javascript_typescript,products,references,NewProduct,1,resolved,name,1,src\/domain\/types\.ts:7/);

  // `fastify.products.insert` reaches the class and the interface it implements.
  assert.match(call('find_references', { symbol: 'insert' }), /src\/routes\/api\/products\/index\.ts,22,\d+,javascript_typescript,products,calls,insert,1,ambiguous,receiver,2,"src\/domain\/product-repository\.ts:15 in ProductRepository, src\/domain\/types\.ts:12 in Repository"/);

  // Each `declare module 'fastify'` augmentation is a local interface.
  assert.match(call('find_symbol', { name: 'FastifyInstance' }), /2 definition\(s\)[\s\S]*src\/plugins\/auth\.ts,\d+,\d+,javascript_typescript,interface,FastifyInstance,[\s\S]*src\/plugins\/repository\.ts,5,\d+,javascript_typescript,interface,FastifyInstance,/);

  // A decorator is registered by string and used as a member value: no row.
  assert.match(call('find_references', { symbol: 'authenticate' }), /No reference\(s\) found/);
  // A schema passed by value to addSchema keeps only its import row.
  const schema = call('find_references', { symbol: 'productSchema' });
  assert.match(schema, /1 reference\(s\)/);
  assert.match(schema, /src\/plugins\/schemas\.ts,2,\d+,javascript_typescript,schemas,imports,productSchema,1,resolved,declared,1,src\/schemas\/product\.ts:1/);

  // @fastify/autoload loads plugins and routes from directories at runtime: app.ts has no edges.
  const graph = call('get_dependency_graph', { module: 'src/app.ts' });
  assert.match(graph, /nodes\[1\]/);
  assert.match(graph, /edges\[0\]/);
  assert.match(graph, /external imports \(4\):\n\s+AutoLoad\n\s+FastifyInstance\n\s+fileURLToPath\n\s+node:url\n/);

  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_indexing_status', {}), /Dependencies: 1 manifests, 3 declared/);
});
