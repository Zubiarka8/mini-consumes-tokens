import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../../indexing-test-helper.mjs';

test('modernizr indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_calls", {"function": "registerFeatures"}, ",calls,addTest,1,external,", "src/main.js", "src/app.js");
});

test('the gallery reads detection results through the runtime module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'currentLayout' }, 'src/ui/gallery.js,7,25,javascript_typescript,mountGallery,calls,currentLayout,1,resolved,declared,1,src/features/runtime.js:3', 'src/ui/gallery.js', 'src/features/runtime.js');
});

test('modernizr builds, custom tests and runtime APIs: project helpers link, Modernizr calls do not', () => {
  const call = indexProject(import.meta.url);

  // Project helpers resolve, inside `addTest` arguments and `Modernizr.on` callbacks too.
  const detect = call('find_calls', { function: 'registerCustomTests' });
  assert.match(detect, /src\/features\/detect\.js,10,\d+,javascript_typescript,registerCustomTests,calls,supportsDialog,1,resolved,declared,1,L1/);
  assert.match(detect, /src\/features\/detect\.js,12,\d+,javascript_typescript,registerCustomTests,calls,supportsPopover,1,resolved,declared,1,L5/);
  const ready = call('find_calls', { function: 'whenImagesReady' });
  assert.match(ready, /src\/features\/runtime\.js,13,\d+,javascript_typescript,whenImagesReady,calls,imageFormat,1,resolved,declared,1,src\/features\/layout\.js:7/);
  const build = call('find_calls', { function: 'buildModernizr' });
  assert.match(build, /build\/build-modernizr\.mjs,7,\d+,javascript_typescript,buildModernizr,calls,outputPath,1,resolved,declared,1,build\/config\.js:8/);

  // Negative cases: `modernizr.build` and the global `Modernizr.prefixed` are external;
  // methods of an injected `Modernizr` stay unresolved, never the project's own `prefixed`.
  assert.match(build, /build\/build-modernizr\.mjs,6,\d+,javascript_typescript,buildModernizr,calls,build,1,external,,0,/);
  const prefixed = call('find_references', { symbol: 'prefixed' });
  assert.match(prefixed, /src\/gallery-page\.js,6,\d+,javascript_typescript,showGallery,calls,prefixed,1,external,,0,/);
  assert.match(prefixed, /src\/features\/runtime\.js,8,\d+,javascript_typescript,transformProperty,calls,prefixed,1,unresolved,,0,/);
  assert.match(prefixed, /src\/ui\/gallery\.js,8,\d+,javascript_typescript,mountGallery,calls,prefixed,1,resolved,declared,1,src\/features\/layout\.js:11/);
  assert.match(detect, /src\/features\/detect\.js,10,\d+,javascript_typescript,registerCustomTests,calls,addTest,1,unresolved,,0,/);
  assert.match(ready, /src\/features\/runtime\.js,13,\d+,javascript_typescript,whenImagesReady,calls,on,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'currentLayout' }), /src\/features\/runtime\.js,4,\d+,javascript_typescript,currentLayout,calls,mq,1,unresolved,,0,/);

  // Limitation: a detect added by name is a property of `Modernizr`, not a symbol.
  assert.match(call('find_symbol', { name: 'popover' }), /No symbol named `popover`/);

  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
  assert.match(call('get_dependency_graph', { module: 'src/main.js' }), /circular dependencies: none/);
});
