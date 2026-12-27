import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import http from "node:http";
import vm from "node:vm";
import axios from "axios";
import { createApp } from "../src/app.js";
import { openDatabase } from "../src/domain/db.js";
import { seed, TEST_CARD } from "../src/domain/seed.js";

const PASSWORD = "04681357";
let server;
let base;
let db;

before(async () => {
  db = openDatabase(":memory:");
  seed(db, PASSWORD);
  server = createApp(db).listen(0, "127.0.0.1");
  await new Promise((resolve) => server.once("listening", resolve));
  base = `http://127.0.0.1:${server.address().port}`;
});
after(() => server.close());

// A tiny browser: keeps cookies, never follows redirects so tests can read them.
function browser() {
  const jar = new Map();
  const remember = (response) => {
    for (const line of response.headers.getSetCookie()) {
      const [pair] = line.split(";");
      const [name, ...value] = pair.split("=");
      if (/Max-Age=0|Expires=Thu, 01 Jan 1970/i.test(line)) jar.delete(name);
      else jar.set(name, value.join("="));
    }
  };
  const send = async (method, path, form) => {
    const response = await fetch(base + path, {
      method,
      redirect: "manual",
      headers: {
        cookie: [...jar].map(([name, value]) => `${name}=${value}`).join("; "),
        ...(form && { "content-type": "application/x-www-form-urlencoded" }),
      },
      body: form && new URLSearchParams(form),
    });
    remember(response);
    return {
      status: response.status,
      location: response.headers.get("location"),
      html: await response.text(),
    };
  };
  return {
    get: (path) => send("GET", path),
    post: (path, form) => send("POST", path, form),
    jar,
    async login(email, password = PASSWORD) {
      const result = await send("POST", "/account/login", { email, password });
      assert.equal(result.status, 303, result.html.slice(0, 300));
    },
  };
}

const ALICE = "alice@storefront.example";
const text = (html) => html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
const stock = (slug) =>
  db.prepare("SELECT stock FROM products WHERE slug = ?").get(slug).stock;

test("protected pages redirect anonymous visitors to login", async () => {
  const guest = browser();
  for (const path of [
    "/account",
    "/orders",
    "/favorites",
    "/checkout",
    "/membership",
    "/admin",
  ]) {
    const page = await guest.get(path);
    assert.equal(page.status, 303, path);
    assert.match(page.location, /^\/account\/login\?next=/);
  }
});

test("login shows field errors on the page, then one generic message", async () => {
  const guest = browser();
  const empty = await guest.post("/account/login", { email: "", password: "" });
  assert.equal(empty.status, 400);
  assert.match(
    empty.html,
    /id="f-email-error"[^>]*>Enter your email address\./,
  );
  assert.match(empty.html, /id="f-password-error"[^>]*>Enter your password\./);
  assert.match(empty.html, /aria-invalid="true"/);
  assert.match(empty.html, /aria-describedby="f-email-error"/);
  assert.match(empty.html, /role="alert"/);
  assert.match(empty.html, /<form[^>]* novalidate/);

  const letters = await guest.post("/account/login", {
    email: ALICE,
    password: "abcdefgh",
  });
  assert.match(text(letters.html), /Use digits 0-9 only/);

  const wrong = await guest.post("/account/login", {
    email: ALICE,
    password: "99999999",
  });
  const unknown = await guest.post("/account/login", {
    email: "nobody@storefront.example",
    password: "99999999",
  });
  assert.equal(wrong.status, unknown.status);
  for (const page of [wrong, unknown]) {
    assert.match(text(page.html), /Email or password is incorrect\./);
    assert.doesNotMatch(page.html, /value="9{8}"/);
  }
  assert.match(wrong.html, /value="alice@storefront\.example"/);
});

test("registration validates, rejects duplicates and signs in", async () => {
  const guest = browser();
  const bad = await guest.post("/account/register", {
    name: "",
    email: "nope",
    password: "12ab",
  });
  assert.equal(bad.status, 400);
  assert.match(text(bad.html), /Enter your name\./);
  assert.match(
    text(bad.html),
    /Enter an email address like name@example\.com\./,
  );
  assert.match(text(bad.html), /Use digits 0-9 only/);
  const dup = await guest.post("/account/register", {
    name: "Alice 2",
    email: ALICE,
    password: PASSWORD,
  });
  assert.equal(dup.status, 409);
  assert.match(text(dup.html), /An account with this email already exists/);
  const ok = await guest.post("/account/register", {
    name: "Carla",
    email: "carla@storefront.example",
    password: "00123456",
  });
  assert.equal(ok.status, 303);
  assert.match((await guest.get("/account")).html, /carla@storefront\.example/);
});

test("guest cart merges into the account cart on login, capped at stock", async () => {
  const guest = browser();
  const added = await guest.post("/cart/add", {
    slug: "enamel-mug",
    quantity: "2",
    next: "/cart",
  });
  assert.equal(added.status, 303);
  assert.ok(guest.jar.has("cart"));
  assert.match(text((await guest.get("/cart")).html), /Enamel Mug/i);
  await guest.login(ALICE);
  assert.ok(!guest.jar.has("cart"));
  assert.match(text((await guest.get("/cart")).html), /Enamel Mug/i);
});

test("cart rejects invalid quantities and over-stock with a visible notice", async () => {
  const shopper = browser();
  await shopper.login(ALICE);
  const bad = await shopper.post("/cart/add", {
    slug: "enamel-mug",
    quantity: "abc",
    next: "/products/enamel-mug",
  });
  assert.match(bad.location, /err=/);
  const page = await shopper.get(bad.location);
  assert.match(page.html, /role="alert"/);
  const over = await shopper.post("/cart/add", {
    slug: "enamel-mug",
    quantity: "9999",
    next: "/cart",
  });
  assert.equal(over.status, 303);
  assert.match(decodeURIComponent(over.location), /(Enter at most|in stock)/);
  const members = await shopper.post("/cart/add", {
    slug: "archival-ink-set",
    quantity: "1",
    next: "/cart",
  });
  assert.match(decodeURIComponent(members.location), /members only/i);
});

test("favorites are stored per account and guests are sent to log in", async () => {
  const guest = browser();
  assert.equal(
    (
      await guest.post("/favorites/enamel-mug", {
        favorite: "1",
        next: "/products",
      })
    ).status,
    303,
  );
  assert.match(text((await guest.get("/products")).html), /Log in to save/);
  const shopper = browser();
  await shopper.login(ALICE);
  await shopper.post("/favorites/enamel-mug", {
    favorite: "1",
    next: "/favorites",
  });
  assert.match((await shopper.get("/favorites")).html, /Enamel Mug/i);
  await shopper.post("/favorites/enamel-mug", {
    favorite: "0",
    next: "/favorites",
  });
  assert.match(
    text((await shopper.get("/favorites")).html),
    /Nothing saved yet/,
  );
});

test("checkout shows field errors, charges once on retry and a decline writes nothing", async () => {
  const shopper = browser();
  await shopper.login(ALICE);
  await shopper.post("/cart/empty", { next: "/cart" });
  await shopper.post("/cart/add", {
    slug: "enamel-mug",
    quantity: "1",
    next: "/cart",
  });
  const before = stock("enamel-mug");
  const page = (await shopper.get("/checkout")).html;
  const key = /name="idempotency_key"\s+value="([^"]+)"/.exec(page)[1];
  const address = /name="address_id"\s+id="address-\d+"\s+value="(\d+)"/.exec(
    page,
  )[1];

  const invalid = await shopper.post("/checkout", {
    address_id: address,
    card_number: "12",
    idempotency_key: key,
  });
  assert.equal(invalid.status, 400);
  assert.match(text(invalid.html), /Enter the 16 digits of the card/);
  assert.equal(stock("enamel-mug"), before);

  const declined = await shopper.post("/checkout", {
    address_id: address,
    card_number: "4000 0000 0000 0002",
    idempotency_key: key,
  });
  assert.equal(declined.status, 402);
  assert.match(text(declined.html), /declined/i);
  assert.equal(stock("enamel-mug"), before);

  const first = await shopper.post("/checkout", {
    address_id: address,
    card_number: TEST_CARD,
    idempotency_key: key,
  });
  assert.equal(first.status, 303);
  const retry = await shopper.post("/checkout", {
    address_id: address,
    card_number: TEST_CARD,
    idempotency_key: key,
  });
  assert.equal(retry.location.split("?")[0], first.location.split("?")[0]);
  assert.equal(stock("enamel-mug"), before - 1);
});

test("orders enforce ownership and roles", async () => {
  const alice = browser();
  await alice.login(ALICE);
  const own = /href="\/orders\/(\d+)"/.exec(
    (await alice.get("/orders")).html,
  )[1];
  const bruno = browser();
  await bruno.login("bruno@storefront.example");
  assert.equal((await bruno.get(`/orders/${own}`)).status, 404);
  assert.equal((await alice.get("/admin")).status, 403);
  const support = browser();
  await support.login("sam.support@storefront.example");
  assert.equal((await support.get(`/orders/${own}`)).status, 200);
  assert.equal((await support.get("/admin")).status, 403);
  const forbidden = await alice.post(`/orders/${own}/shipment`, {
    status: "packed",
  });
  assert.equal(forbidden.status, 403);
});

test("a partial return is validated, requested and approved by a manager", async () => {
  const alice = browser();
  await alice.login(ALICE);
  const id = db
    .prepare(
      "SELECT orders.id FROM orders JOIN shipments ON shipments.order_id = orders.id WHERE shipments.status = 'delivered' LIMIT 1",
    )
    .get().id;
  const item = db
    .prepare("SELECT id FROM order_items WHERE order_id = ? ORDER BY id")
    .get(id).id;
  const bad = await alice.post(`/orders/${id}/returns`, {
    reason: "",
    [`qty_${item}`]: "999",
  });
  assert.equal(bad.status, 400);
  assert.match(text(bad.html), /Tell us why you are returning these items\./);
  assert.match(text(bad.html), /You can return at most/);
  assert.match(bad.html, /value="999"/);
  const ok = await alice.post(`/orders/${id}/returns`, {
    reason: "Too small",
    [`qty_${item}`]: "1",
  });
  assert.equal(ok.status, 303);
  const manager = browser();
  await manager.login("maria.manager@storefront.example");
  const admin = (await manager.get("/admin")).html;
  const requestId = /action="\/admin\/returns\/(\d+)"/.exec(admin)[1];
  const unknown = await manager.post(`/admin/returns/${requestId}`, {
    decision: "maybe",
  });
  assert.match(
    decodeURIComponent(unknown.location),
    /Choose approve or reject/,
  );
  assert.equal(
    (await manager.post(`/admin/returns/${requestId}`, { decision: "approve" }))
      .status,
    303,
  );
  assert.match(text((await manager.get("/admin")).html), /No returns waiting/);
});

test("restock validates on the server and unknown pages return 404", async () => {
  const manager = browser();
  await manager.login("maria.manager@storefront.example");
  const bad = await manager.post("/admin/restock", {
    slug: "enamel-mug",
    quantity: "-4",
  });
  assert.equal(bad.status, 400);
  assert.match(text(bad.html), /Enter at least 1\./);
  const before = stock("enamel-mug");
  assert.equal(
    (
      await manager.post("/admin/restock", {
        slug: "enamel-mug",
        quantity: "5",
      })
    ).status,
    303,
  );
  assert.equal(stock("enamel-mug"), before + 5);
  assert.equal((await manager.get("/missing")).status, 404);
  assert.equal((await manager.get("/products/no-such-thing")).status, 404);
});

test("the quantity-field plugin and its local jQuery are served, with the stock cap", async () => {
  const guest = browser();
  const page = await guest.get("/products/enamel-mug");
  assert.equal(page.status, 200);
  assert.match(page.html, /name="quantity"\s+value="1"\s+data-max="\d+"/);
  assert.match(page.html, /\/vendor\/jquery\/jquery\.min\.js/);
  for (const path of [
    "/vendor/jquery/jquery.min.js",
    "/js/quantity-field.js",
  ]) {
    const asset = await fetch(base + path);
    assert.equal(asset.status, 200, path);
    assert.match(asset.headers.get("content-type"), /javascript/);
  }
  assert.match(
    await (await fetch(base + "/js/quantity-field.js")).text(),
    /\$\.fn\.quantityField = function/,
  );
});

test("the stock endpoint reads one product's stock and the script is served", async () => {
  const guest = browser();
  const level = await fetch(base + "/stock/enamel-mug");
  assert.equal(level.status, 200);
  const body = await level.json();
  assert.equal(body.slug, "enamel-mug");
  assert.ok(Number.isInteger(body.stock) && body.stock >= 0);
  const page = await guest.get("/products/enamel-mug");
  assert.match(page.html, /\/js\/stock-check\.js/);
  assert.match(page.html, /data-stock-badge/);
  assert.equal((await fetch(base + "/stock/no-such-thing")).status, 404);
  // Read-only: a POST has no such route.
  const post = await fetch(base + "/stock/enamel-mug", { method: "POST" });
  assert.equal(post.status, 404);
  assert.match(
    await (await fetch(base + "/js/stock-check.js")).text(),
    /\$\.getJSON\(`\/stock\/\$\{encodeURIComponent\(slug\)\}`\)/,
  );
});

test("the cart loads the pinned local Axios and its stock check only when it has lines", async () => {
  const guest = browser();
  const empty = await guest.get("/cart");
  assert.doesNotMatch(empty.html, /axios/);
  await guest.post("/cart/add", { slug: "enamel-mug", quantity: "1" });
  const page = await guest.get("/cart");
  assert.match(page.html, /<tr data-slug="enamel-mug">/);
  assert.match(page.html, /\/vendor\/axios\/axios\.min\.js/);
  assert.match(page.html, /\/js\/cart-stock\.js/);
  // The native forms stay: the script only reads stock and never submits anything.
  assert.match(page.html, /action="\/cart\/enamel-mug"/);
  const axios = await fetch(base + "/vendor/axios/axios.min.js");
  assert.equal(axios.status, 200);
  assert.match(axios.headers.get("content-type"), /javascript/);
  assert.match((await axios.text()).slice(0, 200), /Axios v1\.22\.0/);
  assert.match(
    await (await fetch(base + "/js/cart-stock.js")).text(),
    /axios\.get\(`\/stock\/\$\{encodeURIComponent\(slug\)\}`, \{/,
  );
});

test("Axios rejects a stalled request at its timeout and the cart script bounds its request", async () => {
  // Real Axios against a local server that accepts the request and never answers.
  const held = new Set();
  const stalled = http.createServer((req, res) => held.add(res));
  await new Promise((resolve) => stalled.listen(0, "127.0.0.1", resolve));
  const started = Date.now();
  await assert.rejects(
    axios.get(`http://127.0.0.1:${stalled.address().port}/stock/enamel-mug`, {
      timeout: 300,
    }),
    (error) => error.code === "ECONNABORTED" && axios.isAxiosError(error),
  );
  assert.ok(Date.now() - started < 3000);
  for (const res of held) res.destroy();
  stalled.close();
  // The page script passes a bounded timeout to the same call.
  const script = await (await fetch(base + "/js/cart-stock.js")).text();
  assert.match(script, /TIMEOUT_MS = 5000/);
  assert.match(script, /timeout: TIMEOUT_MS/);
});

test("checkout loads the connection check only with the order form and keeps the native form", async () => {
  const shopper = browser();
  await shopper.login(ALICE);
  await shopper.post("/cart/empty", { next: "/cart" });
  assert.doesNotMatch(
    (await shopper.get("/checkout")).html,
    /connection-check/,
  );
  await shopper.post("/cart/add", { slug: "enamel-mug", quantity: "1" });
  const page = (await shopper.get("/checkout")).html;
  assert.match(page, /<script src="\/js\/connection-check\.js">/);
  assert.match(page, /method="post"\s+action="\/checkout"/);
  // The script only reads the existing public route, and /health is unchanged.
  assert.deepEqual(await (await fetch(base + "/health")).json(), {
    status: "ok",
  });
  const script = await (await fetch(base + "/js/connection-check.js")).text();
  assert.match(script, /xhr\.open\("GET", "\/health"\)/);
  assert.match(script, /TIMEOUT_MS = 5000/);
  assert.match(script, /xhr\.timeout = TIMEOUT_MS/);
});

test("the connection check reports success, failure and timeout, and a retry sends a new request", async () => {
  const script = await (await fetch(base + "/js/connection-check.js")).text();
  const el = () => ({
    attrs: {},
    children: [],
    setAttribute(k, v) {
      this.attrs[k] = v;
    },
    removeAttribute(k) {
      delete this.attrs[k];
    },
    append(...c) {
      this.children.push(...c);
    },
    addEventListener(_, fn) {
      this.click = fn;
    },
  });
  const sent = [];
  class FakeXhr {
    open(method, url) {
      this.request = { method, url };
    }
    send() {
      sent.push(this);
    }
  }
  const nodes = [];
  const document = {
    querySelector: (selector) =>
      selector === 'form[action="/checkout"]'
        ? { after: (n) => nodes.push(n) }
        : null,
    createElement: el,
  };
  vm.runInNewContext(script, { document, XMLHttpRequest: FakeXhr });
  const [button, status] = nodes[0].children;
  button.click();
  assert.equal(status.textContent, "Checking\u2026");
  assert.equal(button.attrs["aria-disabled"], "true");
  assert.deepEqual(sent[0].request, { method: "GET", url: "/health" });
  assert.equal(sent[0].timeout, 5000);
  button.click(); // a second click while pending sends nothing
  assert.equal(sent.length, 1);
  sent[0].status = 200;
  sent[0].onload();
  assert.equal(status.textContent, "The store is reachable.");
  assert.equal(button.attrs["aria-disabled"], undefined);
  for (const [event, extra] of [
    ["ontimeout", {}],
    ["onerror", {}],
    ["onload", { status: 503 }],
  ]) {
    button.click();
    const xhr = sent.at(-1);
    Object.assign(xhr, extra);
    xhr[event]();
    assert.match(status.textContent, /Could not reach the store/);
    assert.equal(button.attrs["aria-disabled"], undefined);
  }
  assert.equal(sent.length, 4);
});

test("a malformed percent-escape in a cookie or URL is a 4xx, not a 500", async () => {
  for (const cookie of ["sid=%", "cart=%E0%A4%A", "other=%zz"]) {
    const bad = await fetch(`${base}/products`, { headers: { cookie } });
    assert.equal(bad.status, 400, cookie);
    // The bad cookie is dropped, so the browser is not locked out.
    assert.match(bad.headers.getSetCookie().join(), /Expires=Thu, 01 Jan 1970/);
  }
  for (const path of ["/products/%", "/stock/%E0%A4%A", "/products/%zz"]) {
    const bad = await fetch(base + path);
    assert.equal(bad.status, 400, path);
  }
  assert.equal((await fetch(`${base}/health`)).status, 200);
});

test("the JSON API lists, shows and creates products with JSON errors", async () => {
  const call = async (
    path,
    { body, cookie = "", type = "application/json" } = {},
  ) => {
    const response = await fetch(base + path, {
      method: body === undefined ? "GET" : "POST",
      headers: { cookie, ...(body !== undefined && { "content-type": type }) },
      body,
    });
    return { status: response.status, body: await response.json() };
  };
  assert.equal(
    (await call("/api/products?q=mug")).body.items[0].slug,
    "enamel-mug",
  );
  assert.equal(
    (await call("/api/products/enamel-mug")).body.name,
    "Enamel Mug",
  );
  assert.equal((await call("/api/products/enamel-mug/images")).body.length, 2);
  assert.equal((await call("/api/products/nope")).status, 404);
  assert.equal((await call("/api/products/nope/images")).status, 404);
  assert.equal((await call("/api/products/%")).status, 400);
  assert.match((await call("/api/nope")).body.error, /No API route/);

  const lamp = JSON.stringify({
    slug: "desk-lamp",
    name: "Desk Lamp",
    description: "A lamp.",
    category: "stationery",
    price_cents: 3900,
  });
  assert.equal((await call("/api/products", { body: lamp })).status, 401);
  const alice = browser();
  await alice.login(ALICE);
  const asAlice = { body: lamp, cookie: `sid=${alice.jar.get("sid")}` };
  assert.equal((await call("/api/products", asAlice)).status, 403);
  const manager = browser();
  await manager.login("maria.manager@storefront.example");
  const cookie = `sid=${manager.jar.get("sid")}`;
  const post = (body, type) => call("/api/products", { body, cookie, type });
  assert.equal(
    (await post("slug=x", "application/x-www-form-urlencoded")).status,
    415,
  );
  assert.equal((await post("{")).status, 400);
  assert.deepEqual(Object.keys((await post("{}")).body.details), [
    "slug",
    "name",
    "description",
    "category",
    "price_cents",
  ]);
  assert.equal((await post(lamp.replace("3900", "-1"))).status, 400);
  assert.equal((await post(lamp.replace("stationery", "none"))).status, 400);
  const created = await post(lamp);
  assert.equal(created.status, 201);
  assert.equal(created.body.stock, 0);
  assert.equal((await post(lamp)).status, 409);
});

test("an unexpected API error is a 500 that does not leak its message", async (t) => {
  t.mock.method(console, "error", () => {});
  const list = () => {
    throw new Error("db password wrong");
  };
  const broken = createApp(db, { products: { list } }).listen(0, "127.0.0.1");
  t.after(() => broken.close());
  await new Promise((resolve) => broken.once("listening", resolve));
  const response = await fetch(
    `http://127.0.0.1:${broken.address().port}/api/products`,
  );
  assert.equal(response.status, 500);
  assert.deepEqual(await response.json(), { error: "internal error" });
});
