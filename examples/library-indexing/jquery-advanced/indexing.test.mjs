import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../indexing-test-helper.mjs';

test('the cart view loads items through the service module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'loadCart' }, 'src/ui/cart.js,20,10,javascript_typescript,bindCart,calls,loadCart,1,resolved,declared,1,src/services/cart-api.js:7', 'src/ui/cart.js', 'src/services/cart-api.js');
});

test('jquery plugins and delegated handlers: project code links, jQuery objects do not', () => {
  const call = indexProject(import.meta.url);

  // `$.fn.stepper = function` is a method of `jQuery.fn`, and the plugin call links by receiver.
  assert.match(call('find_symbol', { name: 'stepper' }), /src\/plugins\/stepper\.js,5,\d+,javascript_typescript,method,stepper,jQuery\.fn,/);
  assert.match(call('find_references', { symbol: 'stepper' }), /src\/main\.js,8,\d+,javascript_typescript,main,calls,stepper,1,ambiguous,receiver,1,src\/plugins\/stepper\.js:5 in jQuery\.fn/);

  // Limitation: a plugin added with `$.fn.extend({...})` is a plain function, and its call is unresolved.
  assert.match(call('find_symbol', { name: 'highlight' }), /src\/plugins\/highlight\.js,4,\d+,javascript_typescript,function,highlight,,/);
  assert.match(call('find_references', { symbol: 'highlight' }), /src\/ui\/cart\.js,14,\d+,javascript_typescript,onQuantityChange,calls,highlight,1,unresolved,,0,/);

  // A delegated handler and a `.then` callback passed by value are references.
  assert.match(call('find_references', { symbol: 'onQuantityChange' }), /src\/ui\/cart\.js,19,\d+,javascript_typescript,bindCart,references,onQuantityChange,1,resolved,declared,1,L11/);
  assert.match(call('find_references', { symbol: 'normalizeCart' }), /src\/services\/cart-api\.js,8,\d+,javascript_typescript,loadCart,references,normalizeCart,1,resolved,declared,1,L3/);

  // Project helpers resolve; jQuery calls and jqXHR/Deferred methods stay unresolved.
  const change = call('find_calls', { function: 'onQuantityChange' });
  assert.match(change, /src\/ui\/cart\.js,13,\d+,javascript_typescript,onQuantityChange,calls,saveQuantity,1,resolved,declared,1,src\/services\/cart-api\.js:11/);
  assert.match(change, /src\/ui\/cart\.js,12,\d+,javascript_typescript,onQuantityChange,calls,\$,1,unresolved,,0,/);
  assert.match(change, /src\/ui\/cart\.js,14,\d+,javascript_typescript,onQuantityChange,calls,done,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'wait' }), /src\/services\/cart-api\.js,21,\d+,javascript_typescript,wait,calls,Deferred,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'renderItems' }), /src\/ui\/cart\.js,8,\d+,javascript_typescript,renderItems,calls,cartTotal,1,resolved,declared,1,src\/ui\/format\.js:9/);

  assert.match(call('get_dependency_graph', { module: 'src/main.js' }), /circular dependencies: none/);
  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
});
