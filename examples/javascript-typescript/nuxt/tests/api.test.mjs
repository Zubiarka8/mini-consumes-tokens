import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { openDatabase } from "../server/lib/db.ts";
import { seedStore } from "../server/lib/seed.ts";

// Direct API rejections against the built server (npm run build first); skipped without a build.
const entry = fileURLToPath(
  new URL("../.output/server/index.mjs", import.meta.url),
);
const built = existsSync(entry);
const PORT = 3870 + Math.floor(Math.random() * 100);
const BASE = `http://127.0.0.1:${PORT}`;
let server;
let dir;

before(async () => {
  if (!built) return;
  dir = mkdtempSync(join(tmpdir(), "nuxt-store-api-"));
  const db = openDatabase(join(dir, "store.sqlite"));
  seedStore(db, "00123456");
  db.close();
  server = spawn(process.execPath, [entry], {
    env: {
      ...process.env,
      PORT: String(PORT),
      HOST: "127.0.0.1",
      STORE_DB_PATH: join(dir, "store.sqlite"),
    },
    stdio: "ignore",
  });
  for (let i = 0; i < 100; i++) {
    try {
      await fetch(`${BASE}/api/auth/me`);
      return;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
});

after(() => {
  server?.kill();
  if (dir) rmSync(dir, { recursive: true, force: true });
});

async function call(method, path, body, sid) {
  const res = await fetch(BASE + path, {
    method,
    headers: {
      "content-type": "application/json",
      ...(sid ? { cookie: `sid=${sid}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await res.json().catch(() => null);
  return {
    status: res.status,
    field: json?.data?.field ?? "",
    fields: json?.data?.fields ?? {},
    message: json?.message ?? "",
    body: json,
    sid: /sid=([^;]+)/.exec(res.headers.get("set-cookie") ?? "")?.[1],
  };
}

test(
  "API rejects bad registrations and accepts digit-only passwords with leading zeros",
  { skip: !built && "no build" },
  async () => {
    const ok = { email: "api@example.test", name: "Api", password: "00001234" };
    assert.deepEqual(
      [
        (await call("POST", "/api/auth/register", {})).status,
        (await call("POST", "/api/auth/register", {})).field,
      ],
      [400, "name"],
    );
    for (const password of [
      "abc12345",
      "1234 5678",
      "12#45678",
      "1234567",
      12345678,
    ]) {
      const res = await call("POST", "/api/auth/register", { ...ok, password });
      assert.deepEqual(
        [res.status, res.field],
        [400, "password"],
        String(password),
      );
    }
    assert.equal(
      (
        await call("POST", "/api/auth/register", {
          ...ok,
          password_confirm: "0001234",
        })
      ).field,
      "password_confirm",
    );
    assert.equal(
      (
        await call("POST", "/api/auth/register", {
          ...ok,
          password_confirm: "00001234",
        })
      ).status,
      200,
    );
    assert.equal((await call("POST", "/api/auth/register", ok)).status, 409);
    const tooLong = await call("POST", "/api/auth/register", {
      ...ok,
      email: "long@example.test",
      password: "1".repeat(65),
    });
    assert.deepEqual([tooLong.status, tooLong.field], [400, "password"]);
    assert.deepEqual(
      Object.keys(
        (await call("POST", "/api/auth/register", { password: "x" })).fields,
      ),
      ["name", "email", "password"],
    );
    // Login: format problems are field errors; unknown account and wrong
    // password get the same generic 401.
    const malformed = await call("POST", "/api/auth/login", {
      email: "nope",
      password: "1234",
    });
    assert.deepEqual(
      [malformed.status, Object.keys(malformed.fields)],
      [400, ["email", "password"]],
    );
    const wrong = await call("POST", "/api/auth/login", {
      email: ok.email,
      password: "99999999",
    });
    const unknown = await call("POST", "/api/auth/login", {
      email: "ghost@example.test",
      password: "00001234",
    });
    assert.deepEqual(
      [wrong.status, wrong.message, wrong.sid],
      [401, "Email or password is incorrect.", undefined],
    );
    assert.deepEqual(
      [unknown.status, unknown.message],
      [wrong.status, wrong.message],
    );
    assert.equal(
      (
        await call("POST", "/api/auth/login", {
          email: ok.email,
          password: "00001234",
        })
      ).status,
      200,
    );
  },
);

test(
  "API rejects malformed, out-of-range and forbidden requests",
  { skip: !built && "no build" },
  async () => {
    const customer = (
      await call("POST", "/api/auth/login", {
        email: "customer@example.test",
        password: "00123456",
      })
    ).sid;
    const member = (
      await call("POST", "/api/auth/login", {
        email: "member@example.test",
        password: "00123456",
      })
    ).sid;
    const manager = (
      await call("POST", "/api/auth/login", {
        email: "manager@example.test",
        password: "00123456",
      })
    ).sid;
    assert.equal((await call("GET", "/api/account")).status, 401);
    assert.equal(
      (await call("GET", "/api/orders/1", undefined, member)).status,
      403,
    );
    assert.equal(
      (await call("GET", "/api/orders/abc", undefined, customer)).status,
      404,
    );
    assert.equal(
      (await call("GET", "/api/admin/coupons", undefined, customer)).status,
      403,
    );
    assert.equal(
      (await call("POST", "/api/admin/returns/1", { approve: true }, customer))
        .status,
      403,
    );
    assert.equal(
      (
        await call("POST", "/api/cart/items", {
          productId: 5,
          quantity: -1,
          mode: "set",
        })
      ).status,
      400,
    );
    assert.equal(
      (await call("POST", "/api/cart/items", { productId: "abc" })).status,
      404,
    );
    assert.equal(
      (await call("POST", "/api/cart/items", { productId: 7 })).status,
      403,
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/admin/restock",
          { productId: 1, quantity: 0 },
          manager,
        )
      ).status,
      400,
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/admin/coupons",
          {
            code: "BIG",
            kind: "percent",
            value: 101,
            valid_from: "2026-01-01",
            valid_until: "2027-01-01",
          },
          manager,
        )
      ).status,
      400,
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/admin/policies",
          { window_days: 30, restocking_fee_percent: 150, summary: "x" },
          manager,
        )
      ).status,
      400,
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/admin/orders/1/shipment",
          { status: "packed" },
          manager,
        )
      ).status,
      409,
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/checkout",
          { idempotencyKey: "x", card: "4242424242424242" },
          customer,
        )
      ).message,
      "Your cart is empty",
    );
  },
);

test(
  "API rejects malformed direct calls with field details and writes nothing",
  { skip: !built && "no build" },
  async () => {
    const customer = (
      await call("POST", "/api/auth/login", {
        email: "customer@example.test",
        password: "00123456",
      })
    ).sid;
    const manager = (
      await call("POST", "/api/auth/login", {
        email: "manager@example.test",
        password: "00123456",
      })
    ).sid;
    const mug = (await call("GET", "/api/products/enamel-mug")).body.product;
    assert.equal(
      (
        await call(
          "POST",
          "/api/cart/items",
          { productId: mug.id, quantity: 2, mode: "set" },
          customer,
        )
      ).status,
      200,
    );
    for (const quantity of ["", null, -1, 1.5, "2x", true]) {
      const res = await call(
        "POST",
        "/api/cart/items",
        { productId: mug.id, quantity, mode: "set" },
        customer,
      );
      assert.deepEqual(
        [res.status, res.field],
        [400, "quantity"],
        String(quantity),
      );
    }
    assert.equal(
      (
        await call(
          "POST",
          "/api/cart/items",
          { productId: mug.id, quantity: -1 },
          customer,
        )
      ).status,
      400,
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/cart/items",
          { productId: mug.id, quantity: 1, mode: "drop" },
          customer,
        )
      ).field,
      "mode",
    );
    const line = (
      await call("GET", "/api/cart", undefined, customer)
    ).body.lines.find((item) => item.product_id === mug.id);
    assert.equal(line.quantity, 2, "malformed cart calls left the line alone");

    const addresses = (await call("GET", "/api/account", undefined, customer))
      .body.addresses.length;
    const address = await call(
      "POST",
      "/api/account/addresses",
      { line1: "Kale 1", city: "", postal_code: "!", country: "spain" },
      customer,
    );
    assert.deepEqual(
      [address.status, address.fields],
      [
        400,
        {
          city: "Fill in the city.",
          postal_code: "Use 2 to 10 letters, digits, spaces or hyphens.",
          country: "Use the two-letter country code in capitals, like ES.",
        },
      ],
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/account/profile",
          { name: { nested: true } },
          customer,
        )
      ).field,
      "name",
    );
    const account = (await call("GET", "/api/account", undefined, customer))
      .body;
    assert.deepEqual(
      [account.addresses.length, account.user.name],
      [addresses, "Ana Customer"],
    );

    const membership = await call(
      "POST",
      "/api/membership",
      { plan: "plus", card: "12" },
      customer,
    );
    assert.deepEqual([membership.status, membership.field], [400, "card"]);
    const orders = (await call("GET", "/api/orders", undefined, customer)).body
      .length;
    assert.equal(
      (
        await call(
          "POST",
          "/api/checkout",
          { idempotencyKey: "api-bad-card", card: "abc" },
          customer,
        )
      ).status,
      400,
    );
    assert.equal(
      (await call("GET", "/api/orders", undefined, customer)).body.length,
      orders,
    );

    const stockBefore = (await call("GET", "/api/products/enamel-mug")).body
      .product.stock;
    for (const body of [
      { productId: mug.id, quantity: true },
      { productId: mug.id, quantity: "" },
      { productId: mug.id, quantity: 1001 },
      { productId: "x", quantity: 5 },
    ]) {
      assert.equal(
        (await call("POST", "/api/admin/restock", body, manager)).status,
        400,
        JSON.stringify(body),
      );
    }
    assert.equal(
      (await call("GET", "/api/products/enamel-mug")).body.product.stock,
      stockBefore,
    );

    const policies = (
      await call("GET", "/api/admin/policies", undefined, manager)
    ).body.length;
    const policy = await call(
      "POST",
      "/api/admin/policies",
      {
        window_days: "",
        restocking_fee_percent: "5",
        summary: " ",
        activate: "yes",
      },
      manager,
    );
    assert.deepEqual(
      [policy.status, Object.keys(policy.fields)],
      [400, ["window_days", "summary", "activate"]],
    );
    assert.equal(
      (await call("GET", "/api/admin/policies", undefined, manager)).body
        .length,
      policies,
    );

    const coupon = await call(
      "POST",
      "/api/admin/coupons",
      {
        code: "NEW1",
        kind: "percent",
        value: "",
        valid_from: "2026-01-01",
        valid_until: "soon",
      },
      manager,
    );
    assert.deepEqual(
      [coupon.status, Object.keys(coupon.fields)],
      [400, ["value", "valid_until"]],
    );
    const coupons = (
      await call("GET", "/api/admin/coupons", undefined, manager)
    ).body;
    assert.equal(
      coupons.some((item) => item.code === "NEW1"),
      false,
    );
    const active = coupons.find((item) => item.active);
    assert.equal(
      (
        await call(
          "POST",
          `/api/admin/coupons/${active.code}`,
          { active: "false" },
          manager,
        )
      ).field,
      "active",
    );
    assert.equal(
      (await call("GET", "/api/admin/coupons", undefined, manager)).body.find(
        (item) => item.code === active.code,
      ).active,
      1,
    );
    assert.equal(
      (await call("POST", "/api/admin/returns/1", { approve: "yes" }, manager))
        .field,
      "approve",
    );
    assert.equal(
      (
        await call(
          "POST",
          "/api/orders/1/returns",
          { items: "all", reason: "" },
          customer,
        )
      ).status >= 400,
      true,
    );
  },
);
