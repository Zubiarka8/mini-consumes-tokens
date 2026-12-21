// Runs the built server (npm run build first) against a fresh seeded database and drives real
// routes.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openDatabase } from "../src/lib/db.ts";
import { seedStore } from "../src/lib/seed.ts";

const ENTRY = new URL("../dist/server/entry.mjs", import.meta.url);
const PORT = 4400 + Math.floor(Math.random() * 500);
const BASE = `http://127.0.0.1:${PORT}`;
const PASSWORD = "server-test-pass";
let server;
let dir;

before(async () => {
  assert.ok(existsSync(ENTRY), "Run npm run build first");
  dir = mkdtempSync(join(tmpdir(), "astro-store-"));
  const dbPath = join(dir, "store.sqlite");
  seedStore(openDatabase(dbPath), PASSWORD);
  server = spawn(process.execPath, [ENTRY.pathname], {
    env: {
      ...process.env,
      HOST: "127.0.0.1",
      PORT: String(PORT),
      STORE_DB_PATH: dbPath,
    },
    stdio: "ignore",
  });
  for (let attempt = 0; attempt < 50; attempt++) {
    try {
      await fetch(BASE);
      return;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  throw new Error("server did not start");
});

after(() => {
  server?.kill();
  rmSync(dir, { recursive: true, force: true });
});

const get = (path, cookie = "") =>
  fetch(BASE + path, { redirect: "manual", headers: { cookie } });
const post = (path, fields, cookie = "", headers = {}) =>
  fetch(BASE + path, {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams(fields),
    headers: { origin: BASE, cookie, ...headers },
  });
const cookieOf = (response) =>
  response.headers
    .getSetCookie()
    .map((value) => value.split(";")[0])
    .join("; ");
async function login(email, cookie = "") {
  const response = await post(
    "/account/login?next=/cart",
    { email, password: PASSWORD },
    cookie,
  );
  assert.equal(response.status, 303);
  return cookieOf(response);
}

test("catalog, filters, product gallery and 404", async () => {
  const catalog = await (
    await get("/products?category=kitchen&sort=price_asc")
  ).text();
  assert.ok(catalog.indexOf("Enamel Mug") < catalog.indexOf("Copper Saucepan"));
  assert.match(catalog, /4 products/);
  const detail = await (await get("/products/fountain-pen?image=1")).text();
  assert.match(detail, /src="\/photos\/fountain-pen-2.jpg"/);
  assert.equal((await get("/products/no-such-thing")).status, 404);
  assert.equal((await get("/photos/fountain-pen-1.jpg")).status, 200);
});

test("anonymous users are sent to login and guests see a login action for favorites", async () => {
  const response = await get("/orders");
  assert.equal(response.status, 302);
  assert.equal(
    response.headers.get("location"),
    "/account/login?next=%2Forders",
  );
  assert.match(await (await get("/products")).text(), /Log in to save/);
  assert.equal(
    (
      await post("/api/favorites", { product_id: "1", favorite: "1" }, "", {
        accept: "application/json",
      })
    ).status,
    401,
  );
});

test(
  "guest cart merges on login, favorites toggle as JSON and other orders are " +
    "forbidden",
  async () => {
    const added = await post("/cart", {
      intent: "add",
      product_id: "1",
      quantity: "2",
      next: "/products",
    });
    assert.equal(added.status, 303);
    const guest = cookieOf(added);
    const bruno = await login("bruno@example.test", guest);
    assert.match(await (await get("/cart", bruno)).text(), /Dot Grid Notebook/);
    const favorite = await post(
      "/api/favorites",
      { product_id: "2", favorite: "1" },
      bruno,
      { accept: "application/json" },
    );
    assert.deepEqual(await favorite.json(), { favorite: true });
    assert.match(await (await get("/favorites", bruno)).text(), /Fountain Pen/);
    assert.equal((await get("/orders/1", bruno)).status, 403);
    assert.equal((await get("/admin", bruno)).status, 403);
  },
);

test("checkout over HTTP is idempotent per form key", async () => {
  const alice = await login("alice@example.test");
  await post("/cart", { intent: "add", product_id: "5", quantity: "1" }, alice);
  const fields = {
    address_id: "3",
    card_number: "4242424242424242",
    coupon: "",
    idempotency_key: "http-key",
  };
  const first = await post("/checkout", fields, alice);
  const retry = await post("/checkout", fields, alice);
  assert.equal(first.status, 303);
  assert.equal(
    retry.headers.get("location").split("?")[0],
    first.headers.get("location").split("?")[0],
  );
  assert.match(retry.headers.get("location"), /already%20placed/);
});

test("support advances shipments; invalid moves show an error", async () => {
  const sam = await login("sam.support@example.test");
  assert.match(await (await get("/orders/1", sam)).text(), /delivered/);
  const page = await (
    await post("/orders/1", { intent: "advance", status: "packed" }, sam)
  ).text();
  assert.match(page, /cannot become packed/);
});
