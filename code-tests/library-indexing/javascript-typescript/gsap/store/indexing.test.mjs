import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkIndex, indexProject } from '../../indexing-test-helper.mjs';

test('gsap indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_calls", {"function": "animateCard"}, ",calls,to,1,external,", "src/main.js", "src/app.js");
});

test('the page mounts the hero timeline from the animations module', () => {
  checkIndex(import.meta.url, 'find_references', { symbol: 'heroTimeline' }, 'src/ui/page.js,12,7,javascript_typescript,mountPage,calls,heroTimeline,1,resolved,declared,1,src/animations/hero.js:8', 'src/ui/page.js', 'src/animations/hero.js');
});

test('gsap timelines, contexts and effects: project helpers link, gsap objects do not', () => {
  const call = indexProject(import.meta.url);

  // Helpers called inside timeline options and context callbacks resolve.
  const hero = call('find_calls', { function: 'heroTimeline' });
  assert.match(hero, /src\/animations\/hero\.js,13,\d+,javascript_typescript,heroTimeline,calls,staggerFor,1,resolved,declared,1,src\/animations\/timing\.js:1/);
  const page = call('find_calls', { function: 'mountPage' });
  assert.match(page, /src\/ui\/page\.js,8,\d+,javascript_typescript,mountPage,calls,registerEffects,1,resolved,declared,1,src\/animations\/effects\.js:4/);
  assert.match(page, /src\/ui\/page\.js,13,\d+,javascript_typescript,mountPage,calls,revealSections,1,resolved,declared,1,src\/animations\/scroll\.js:7/);

  // An `onComplete` callback is a reference to the local function.
  assert.match(call('find_references', { symbol: 'markDone' }), /src\/animations\/hero\.js,10,\d+,javascript_typescript,heroTimeline,references,markDone,1,resolved,declared,1,L4/);

  // Negative cases: `gsap.x(...)` is external; timeline, matchMedia, utils and ScrollTrigger calls are unresolved.
  assert.match(hero, /src\/animations\/hero\.js,10,\d+,javascript_typescript,heroTimeline,calls,timeline,1,external,,0,/);
  assert.match(hero, /src\/animations\/hero\.js,13,\d+,javascript_typescript,heroTimeline,calls,to,1,unresolved,,0,/);
  assert.match(page, /src\/ui\/page\.js,9,\d+,javascript_typescript,mountPage,calls,context,1,external,,0,/);
  assert.match(page, /src\/ui\/page\.js,13,\d+,javascript_typescript,mountPage,calls,toArray,1,unresolved,,0,/);
  assert.match(call('find_calls', { function: 'revealSections' }), /src\/animations\/scroll\.js,10,\d+,javascript_typescript,revealSections,calls,create,1,unresolved,,0,/);

  // Limitation: an effect registered by name is not a symbol, so its calls stay unresolved.
  assert.match(call('find_symbol', { name: 'fadeUp' }), /No symbol named `fadeUp`/);
  const fade = call('find_references', { symbol: 'fadeUp' });
  assert.match(fade, /src\/animations\/hero\.js,12,\d+,javascript_typescript,heroTimeline,calls,fadeUp,1,unresolved,,0,/);
  assert.match(fade, /src\/animations\/scroll\.js,9,\d+,javascript_typescript,revealSections,calls,fadeUp,1,unresolved,,0,/);

  assert.match(call('get_dependency_graph', { module: 'src/main.js' }), /circular dependencies: none/);
  assert.match(call('find_dead_code', { path: 'src' }), /status: no_candidates/);
});
