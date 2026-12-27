import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('a server load calls the data layer through a #lib import', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'findProduct' }, 'src/routes/products/[id]/+page.server.js,7,25,javascript_typescript,load,calls,findProduct,1,resolved,declared,1,src/lib/server/db.js:12', 'src/routes/products/[id]/+page.server.js', 'src/lib/server/db.js');
});

test('sveltekit 3: hooks, form actions and rune modules', () => {
  const call = indexProject(import.meta.url);

  // sequence(authenticate, securityHeaders) references the local handles.
  assert.match(call('find_references', { symbol: 'authenticate' }), /src\/hooks\.server\.js,17,\d+,javascript_typescript,hooks\.server,references,authenticate,1,resolved,declared,1,L5/);
  assert.match(call('find_references', { symbol: 'readUser' }), /src\/hooks\.server\.js,6,\d+,javascript_typescript,authenticate,calls,readUser,1,resolved,declared,1,src\/lib\/server\/session\.js:2/);

  // A call inside a form action is owned by the module, not by the action.
  assert.match(call('find_references', { symbol: 'parseReview' }), /src\/routes\/products\/\[id\]\/\+page\.server\.js,16,\d+,javascript_typescript,\+page\.server,calls,parseReview,1,resolved,declared,1,src\/lib\/reviews\.js:7/);

  // `.svelte` files are not parsed: their imports and component uses add nothing.
  assert.match(call('find_references', { symbol: 'Stars' }), /No reference\(s\) found/);
  assert.match(call('find_references', { symbol: 'add' }), /No reference\(s\) found/);
  assert.match(call('find_references', { symbol: 'Cart' }), /src\/lib\/cart\.svelte\.js,17,\d+,javascript_typescript,setCart,calls,Cart,1,resolved,name,1,L5/);

  // Route files, hooks and context helpers used only from .svelte are dead-code candidates with no note.
  const dead = call('find_dead_code', { path: 'src' });
  assert.match(dead, /detected: 7\n/);
  for (const row of [
    'function,handleError,src/hooks.server.js,',
    'function,setCart,src/lib/cart.svelte.js,',
    'function,getCart,src/lib/cart.svelte.js,',
    'function,load,src/routes/+layout.server.js,',
    'function,GET,src/routes/api/products/+server.js,',
    'function,load,src/routes/products/[id]/+page.server.js,',
  ]) {
    assert.ok(dead.includes(row), row);
  }
  assert.doesNotMatch(dead, /possible entry point/);

  assert.match(call('get_dependency_graph', { module: 'src/routes/products/[id]/+page.server.js' }), /external imports \(3\):\n\s+error\n\s+fail\n\s+redirect\n/);
  assert.match(call('get_indexing_status', {}), /, other 5,/);
});
