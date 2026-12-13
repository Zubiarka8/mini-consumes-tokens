import assert from "node:assert/strict";
import test from "node:test";
import { harness, settle } from "./harness.mjs";

const meta = { generated: 1, indexing: { state: "ready" }, vault: {} };

async function dashboard() {
  const requests = [];
  let poll;
  let booted = false;
  const env = harness({
    fetch(url, { signal }) {
      if (url.pathname === "/api/meta") {
        if (!booted) return meta;
        return new Promise((resolve, reject) => {
          requests.push({
            passive: url.searchParams.has("passive"),
            signal,
            resolve,
            reject,
          });
        });
      }
      if (url.pathname === "/api/summary")
        return { duplicates: { complete: true }, deadCode: { candidates: 0 } };
      return {};
    },
  });
  const { document } = env;
  document.body.innerHTML = '<a class="skip"></a><div id="app"></div>';
  env.context.addEventListener = document.addEventListener.bind(document);
  env.context.setInterval = (callback) => {
    poll = callback;
  };

  await env.load("main.js");
  assert.ok(document.querySelector(".status-pill"), document.body.textContent);
  booted = true;
  return {
    requests,
    poll,
    input: () => document.dispatchEvent(env.event("keydown")),
    show: () => document.dispatchEvent(env.event("visibilitychange")),
    noticeCount: () => document.querySelector(".notice-count")?.textContent,
  };
}

test("activity replaces a pending passive check and coalesces overlapping checks", async () => {
  const page = await dashboard();
  const passiveCheck = page.poll();
  page.input();
  assert.deepEqual(
    page.requests.map(({ passive }) => passive),
    [true, false],
  );
  const [passive, heartbeat] = page.requests;
  assert.equal(passive.signal.aborted, true);
  assert.equal(heartbeat.signal.aborted, false);

  page.input();
  page.show();
  page.show();
  await page.poll();
  assert.equal(page.requests.length, 2);

  heartbeat.resolve(meta);
  await settle();
  passive.resolve({ ...meta, warning: "stale passive response" });
  await passiveCheck;
  assert.equal(page.noticeCount(), undefined);

  const nextCheck = page.poll();
  assert.equal(page.requests[2].passive, true);
  page.requests[2].resolve(meta);
  await nextCheck;
});

test("a superseded failure leaves a failed heartbeat counted once and allows recovery", async () => {
  const page = await dashboard();
  const passiveCheck = page.poll();
  page.input();
  assert.equal(page.requests.length, 2);
  const [passive, heartbeat] = page.requests;
  passive.reject(new Error("superseded passive connection closed"));
  await passiveCheck;
  assert.equal(page.noticeCount(), undefined);

  page.show();
  assert.equal(page.requests.length, 2);
  heartbeat.reject(new Error("server unavailable"));
  await settle();
  assert.equal(page.noticeCount(), undefined);
  assert.equal(page.requests.length, 2, "no automatic retries");

  const stoppedCheck = page.poll();
  page.requests[2].reject(new Error("server unavailable"));
  await stoppedCheck;
  assert.equal(page.noticeCount(), "1");

  page.show();
  assert.equal(page.requests[3].passive, false);
  page.requests[3].resolve(meta);
  await settle();
  assert.equal(page.noticeCount(), undefined);
});
