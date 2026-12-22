import { test } from "node:test";
import assert from "node:assert/strict";

// gsap.matchMedia reads window.matchMedia; stub it so both preferences run in Node.
// A plain object is a valid GSAP target, so no DOM is needed.
let reduce = false;
globalThis.window = globalThis;
globalThis.matchMedia = (query) => ({
  media: query,
  matches: query.includes("no-preference") ? !reduce : reduce,
  addEventListener() {},
  removeEventListener() {},
  addListener() {},
  removeListener() {},
});
const { popIn } = await import("../src/lib/motion.js");
const { default: gsap } = await import("gsap");

test("popIn starts the toast slide-and-fade tween when motion is allowed and kills it on destroy", () => {
  reduce = false;
  const node = { y: 0, opacity: 1 };
  const action = popIn(node);
  assert.equal(gsap.getTweensOf(node).length, 1);
  const { vars } = gsap.getTweensOf(node)[0];
  assert.deepEqual([vars.y, vars.opacity], [16, 0]);
  action.destroy();
  assert.equal(gsap.getTweensOf(node).length, 0);
});

test("popIn leaves the toast untouched under prefers-reduced-motion", () => {
  reduce = true;
  const node = { y: 0, opacity: 1 };
  const action = popIn(node);
  assert.equal(gsap.getTweensOf(node).length, 0);
  assert.deepEqual(node, { y: 0, opacity: 1 });
  action.destroy();
});
