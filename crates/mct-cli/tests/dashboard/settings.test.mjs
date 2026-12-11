import test from "node:test";
import assert from "node:assert/strict";
import { harness, settle } from "./harness.mjs";

const meta = {
  project: "test",
  capabilities: { dependencies: {}, search: {}, obsidian: {} },
  indexing: {},
  vault: {},
};

async function settings(fetch) {
  const env = harness({ fetch });
  const host = env.document.createElement("div");
  host.className = "toasts";
  env.document.body.append(host);
  (await env.load("page-settings.js")).render({ root: env.root, meta });
  return { ...env, host };
}

for (const name of ["stop", "pause", "mcp"]) {
  test(`${name} reports success only after the server saves it`, async () => {
    let finish;
    const env = await settings((url, options) => {
      if (url.pathname.endsWith("/settings") && options.method === "POST")
        return new Promise((resolve) => {
          finish = resolve;
        });
      return {};
    });
    const select = env.root.querySelector(`#power-${name}`);
    select.value = "10";
    select.dispatchEvent(env.event("change"));
    assert.equal(env.host.children.length, 0);
    finish({});
    await settle();
    assert.equal(env.host.querySelectorAll(".toast.ok").length, 1);
  });

  test(`${name} reports a failed save`, async () => {
    const env = await settings((url, options) =>
      options.method === "POST"
        ? new Response('{"error":"disk full"}', { status: 500 })
        : {},
    );
    const select = env.root.querySelector(`#power-${name}`);
    select.value = "10";
    select.dispatchEvent(env.event("change"));
    await settle();
    assert.match(env.host.textContent, /disk full/);
    assert.equal(env.host.querySelectorAll(".toast.ok").length, 0);
    assert.equal(env.host.querySelectorAll('[role="alert"]').length, 1);
  });
}

test("theme and language report save failures, and language does not reload", async () => {
  const env = await settings((url, options) => {
    if (options.method === "POST") throw new Error("offline");
    return {};
  });
  let reloads = 0;
  env.location.reload = () => {
    reloads++;
  };
  env.root
    .querySelector('input[name="theme"]')
    .dispatchEvent(env.event("change"));
  const language = env.root.querySelector("select:not([id])");
  language.value = "es";
  language.dispatchEvent(env.event("change"));
  await settle();
  assert.equal(env.host.querySelectorAll('[role="alert"]').length, 2);
  assert.match(env.host.textContent, /offline/);
  assert.equal(reloads, 0);
  assert.equal(language.value, "en");
});

test("theme and language save successfully, and language reloads afterwards", async () => {
  const saved = [];
  const env = await settings((url, options) => {
    if (options.method === "POST") saved.push(JSON.parse(options.body));
    return {};
  });
  let reloads = 0;
  env.location.reload = () => {
    reloads++;
  };
  env.root
    .querySelector('input[name="theme"]')
    .dispatchEvent(env.event("change"));
  const language = env.root.querySelector("select:not([id])");
  language.value = "es";
  language.dispatchEvent(env.event("change"));
  await settle();
  assert.equal(saved[0].theme, "dark");
  assert.equal(saved[1].lang, "es");
  assert.equal(reloads, 1);
  assert.equal(env.host.querySelectorAll('[role="alert"]').length, 0);
});

test("initial synchronization reports a failed save", async () => {
  const env = harness({
    fetch: (url, options) => {
      if (options.method === "POST") throw new Error("offline");
      return {};
    },
  });
  const host = env.document.createElement("div");
  host.className = "toasts";
  env.document.body.append(host);
  (await env.load("power.js")).power.set("pause", 10);
  await (await env.load("server-settings.js")).syncSettings();
  assert.match(host.textContent, /offline/);
  assert.equal(host.querySelectorAll('[role="alert"]').length, 1);
});
