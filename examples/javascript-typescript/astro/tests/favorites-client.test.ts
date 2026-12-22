import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import { canToggleInPlace } from "../src/lib/favorites-client.ts";

test("canToggleInPlace needs Modernizr.fetch to be exactly true", () => {
  assert.equal(canToggleInPlace({ Modernizr: { fetch: true } }), true);
  assert.equal(canToggleInPlace({ Modernizr: { fetch: false } }), false);
  assert.equal(canToggleInPlace({ Modernizr: {} }), false);
  assert.equal(canToggleInPlace({}), false);
});

// Runs the committed bundle against a fake window and returns it. `Reflect.set` keeps a `fetch`
// method out of the source, so the indexer does not resolve the pages' global `fetch` calls here.
function detect(hasFetch: boolean) {
  const win = { document: { documentElement: { className: "" } } };
  Object.assign(win, { window: win });
  if (hasFetch) {
    Reflect.set(win, "fetch", () => {});
    for (const name of ["Request", "Headers", "Response"])
      Reflect.set(win, name, class {});
  }
  const bundle = new URL("../src/vendor/modernizr-custom.js", import.meta.url);
  vm.runInNewContext(readFileSync(bundle, "utf8"), win);
  return win as { Modernizr?: { fetch?: boolean } };
}

test("the generated bundle reports fetch only when the browser has it", () => {
  assert.equal(canToggleInPlace(detect(false)), false);
  assert.equal(canToggleInPlace(detect(true)), true);
});
