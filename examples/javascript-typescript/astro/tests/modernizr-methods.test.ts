import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import modernizr from "modernizr";

// Builds Modernizr with the extra `addTest`, `mq` and `prefixed` options, in memory: the committed
// production bundle stays fetch-only.
function build(): Promise<string> {
  return new Promise((resolve) =>
    modernizr.build(
      {
        minify: true,
        options: ["addTest", "mq", "prefixed"],
        "feature-detects": [],
      },
      resolve,
    ),
  );
}

// A mocked browser: the matchMedia answer and the vendor-prefixed requestAnimationFrame are
// set by the test, not detected from a real engine.
function run(bundle: string, narrow: boolean, hasCookies: boolean) {
  const style = {};
  const win: Record<string, unknown> = {
    setTimeout,
    navigator: { cookieEnabled: hasCookies },
    matchMedia: () => ({ matches: narrow }),
    webkitRequestAnimationFrame: () => "webkit",
    document: {
      documentElement: { className: "", nodeName: "HTML", style },
      createElement: () => ({ style }),
    },
  };
  win.window = win;
  const control = new URL("./controls/modernizr-methods.js", import.meta.url);
  vm.runInNewContext(bundle, win);
  vm.runInNewContext(readFileSync(control, "utf8"), win);
  return win;
}

test("the control uses addTest, on, mq and prefixed against a mocked browser", async () => {
  const bundle = await build();
  const on = run(bundle, true, true);
  assert.equal(on.controlNarrow, true);
  // With an object, `prefixed` returns the prefixed member, bound to it.
  assert.equal((on.controlRaf as () => string)(), "webkit");
  assert.equal(run(bundle, false, true).controlNarrow, false);
  // `on` calls back from a timer, after the test result is known.
  await new Promise((resolve) => setTimeout(resolve, 10));
  assert.equal(on.controlCookies, true);
});

test("the committed production bundle keeps on but drops addTest, mq and prefixed", () => {
  const win: Record<string, unknown> = {
    document: { documentElement: { className: "", nodeName: "HTML" } },
  };
  win.window = win;
  const bundle = new URL("../src/vendor/modernizr-custom.js", import.meta.url);
  vm.runInNewContext(readFileSync(bundle, "utf8"), win);
  const m = win.Modernizr as Record<string, unknown>;
  assert.equal(typeof m.on, "function");
  assert.equal(m.addTest, undefined);
  assert.equal(m.mq, undefined);
  assert.equal(m.prefixed, undefined);
});
