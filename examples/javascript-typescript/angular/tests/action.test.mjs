import { test } from "node:test";
import assert from "node:assert/strict";
// Router injectables are JIT-compiled outside the Angular build.
import "@angular/compiler";
import { Action, createLoader } from "../src/app/core/action.ts";

const deferred = () => {
  let resolve;
  const promise = new Promise((done) => (resolve = done));
  return { promise, resolve };
};

test("an action ignores a second run while the first is pending", async () => {
  const gate = deferred();
  let calls = 0;
  const restock = new Action(async () => {
    calls += 1;
    await gate.promise;
    return "done";
  }, true);
  const first = restock.run();
  await restock.run();
  gate.resolve();
  await first;
  assert.equal(calls, 1);
  assert.equal(restock.message(), "done");
  await restock.run();
  assert.equal(calls, 2);
});

test("independent cart edits both run while one is pending", async () => {
  const gate = deferred();
  const edits = [];
  const change = new Action(async (slug, quantity) => {
    edits.push([slug, quantity]);
    if (slug === "first") await gate.promise;
  });
  const first = change.run("first", "2");
  await change.run("second", "3");
  assert.deepEqual(edits, [["first", "2"], ["second", "3"]]);
  assert.equal(change.busy(), true);
  gate.resolve();
  await first;
  assert.equal(change.busy(), false);
});

test("a slower, older load never replaces newer data", async () => {
  const pending = [deferred(), deferred()];
  let next = 0;
  const loader = createLoader(
    () => pending[next++].promise,
    () => {},
  );
  const older = loader.reload();
  const newer = loader.reload();
  pending[1].resolve("new");
  await newer;
  pending[0].resolve("old");
  await older;
  assert.equal(loader.data(), "new");
  assert.equal(loader.loading(), false);
});

test("a stale failure does not show an error over newer data", async () => {
  const pending = [deferred(), deferred()];
  let next = 0;
  const loader = createLoader(
    () => pending[next++].promise,
    () => {},
  );
  const older = loader.reload();
  const newer = loader.reload();
  pending[1].resolve("new");
  await newer;
  pending[0].resolve(Promise.reject(new Error("late")));
  await older;
  assert.equal(loader.error(), null);
  assert.equal(loader.data(), "new");
});
