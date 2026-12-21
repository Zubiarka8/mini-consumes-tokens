import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { createApi } from "../server/http.js";
import { seededStore, PASSWORD } from "./helpers.mjs";

let server;
let base;

before(async () => {
  const { db } = seededStore();
  const api = createApi(db);
  server = createServer((req, res) =>
    api(req, res, () => res.writeHead(404).end()),
  );
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  base = `http://127.0.0.1:${server.address().port}`;
});
after(() => server.close());

// A tiny cookie-keeping client, one per simulated browser.
function browser() {
  const jar = new Map();
  return async (method, path, body) => {
    const response = await fetch(base + path, {
      method,
      headers: {
        "Content-Type": "application/json",
        Cookie: [...jar].map(([key, value]) => `${key}=${value}`).join("; "),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    for (const cookie of response.headers.getSetCookie()) {
      const [pair] = cookie.split(";");
      const [key, value] = pair.split("=");
      if (value) jar.set(key, value);
      else jar.delete(key);
    }
    return { status: response.status, body: await response.json() };
  };
}

test("anonymous users get 401 on protected endpoints", async () => {
  const guest = browser();
  for (const path of [
    "/api/orders",
    "/api/favorites",
    "/api/addresses",
    "/api/admin/returns",
  ]) {
    assert.equal((await guest("GET", path)).status, 401, path);
  }
  assert.equal((await guest("GET", "/api/products?q=kettle")).body.total, 1);
});

test("guest cart merges into the account cart on login", async () => {
  const shopper = browser();
  assert.equal(
    (await shopper("POST", "/api/cart", { slug: "fountain-pen", quantity: 2 }))
      .status,
    200,
  );
  assert.equal(
    (await shopper("POST", "/api/cart", { slug: "copper-saucepan" })).status,
    403,
  );
  const login = await shopper("POST", "/api/login", {
    email: "bruno@storefront.example",
    password: PASSWORD,
  });
  assert.equal(login.body.membership.code, "plus");
  const cart = await shopper("GET", "/api/cart?coupon=PLUS15");
  assert.deepEqual(
    cart.body.lines.map((line) => [line.slug, line.quantity]),
    [["fountain-pen", 2]],
  );
  assert.equal(cart.body.coupon_discount_cents, 756);
});

test("roles map to 403 and other customers orders to 404", async () => {
  const alice = browser();
  const bruno = browser();
  await alice("POST", "/api/login", {
    email: "alice@storefront.example",
    password: PASSWORD,
  });
  await bruno("POST", "/api/login", {
    email: "bruno@storefront.example",
    password: PASSWORD,
  });
  const [order] = (await alice("GET", "/api/orders")).body;
  assert.equal((await alice("GET", `/api/orders/${order.id}`)).status, 200);
  assert.equal((await bruno("GET", `/api/orders/${order.id}`)).status, 404);
  assert.equal((await alice("GET", "/api/admin/returns")).status, 403);
  assert.equal(
    (
      await alice("POST", `/api/orders/${order.id}/shipment`, {
        status: "packed",
      })
    ).status,
    403,
  );
  assert.equal(
    (
      await alice("POST", "/api/register", {
        email: "alice@storefront.example",
        name: "A",
        password: "0123456789",
      })
    ).status,
    409,
  );
  const invalid = await alice("POST", "/api/register", {
    email: "bad",
    name: "",
    password: "x",
  });
  assert.deepEqual(Object.keys(invalid.body.details).sort(), [
    "email",
    "name",
    "password",
  ]);
});

test(
  "checkout over HTTP: 201 then 200 for the same idempotency key; non-JSON is " +
    "rejected",
  async () => {
    const alice = browser();
    await alice("POST", "/api/login", {
      email: "alice@storefront.example",
      password: PASSWORD,
    });
    await alice("POST", "/api/cart", { slug: "enamel-mug", quantity: 1 });
    const [address] = (await alice("GET", "/api/addresses")).body;
    const form = {
      address_id: address.id,
      card_number: "4242424242424242",
      idempotency_key: "http-1",
    };
    const first = await alice("POST", "/api/checkout", form);
    const retry = await alice("POST", "/api/checkout", form);
    assert.deepEqual(
      [first.status, retry.status, retry.body.id],
      [201, 200, first.body.id],
    );
    const raw = await fetch(`${base}/api/login`, {
      method: "POST",
      body: "email=x",
      headers: { "Content-Type": "application/x-www-form-urlencoded" },
    });
    assert.equal(raw.status, 415);
  },
);

test(
  "login: malformed input gets field errors, unknown and wrong accounts one generic message, " +
    "no session",
  async () => {
    const guest = browser();
    const malformed = await guest("POST", "/api/login", {
      email: "randomuser",
      password: "abc 123!",
    });
    assert.equal(malformed.status, 400);
    assert.deepEqual(malformed.body.details, {
      email: "Enter an email address like name@example.com.",
      password: "Use digits 0-9 only, with no letters, spaces or symbols.",
    });
    const empty = await guest("POST", "/api/login", {});
    assert.deepEqual(empty.body.details, {
      email: "Enter your email address.",
      password: "Enter your password.",
    });
    const unknown = await guest("POST", "/api/login", {
      email: "nobody@example.com",
      password: "12345678",
    });
    const wrong = await guest("POST", "/api/login", {
      email: "alice@storefront.example",
      password: "12345678",
    });
    // Same status and text whether or not the account exists, and no field is singled out.
    for (const response of [unknown, wrong])
      assert.deepEqual(
        [response.status, response.body.error, response.body.details],
        [400, "Email or password is incorrect.", undefined],
      );
    assert.equal((await guest("GET", "/api/session")).body.user, null);
    const ok = await guest("POST", "/api/login", {
      email: "alice@storefront.example",
      password: PASSWORD,
    });
    assert.equal(ok.body.user.email, "alice@storefront.example");
  },
);

test(
  "registration: 8 to 64 ASCII digits, leading zeros kept, rejected input creates " +
    "nothing",
  async () => {
    const guest = browser();
    const cases = [
      ["abcd1234", "Use digits 0-9 only, with no letters, spaces or symbols."],
      ["1234 5678", "Use digits 0-9 only, with no letters, spaces or symbols."],
      ["+12345678", "Use digits 0-9 only, with no letters, spaces or symbols."],
      ["١٢٣٤٥٦٧٨", "Use digits 0-9 only, with no letters, spaces or symbols."],
      ["1234567", "Use at least 8 digits."],
      ["1".repeat(65), "Use at most 64 digits."],
    ];
    for (const [password, message] of cases) {
      const response = await guest("POST", "/api/register", {
        email: "new.digits@example.com",
        name: "Dee",
        password,
      });
      assert.deepEqual(
        [response.status, response.body.details],
        [400, { password: message }],
        password,
      );
    }
    assert.equal(
      (
        await guest("POST", "/api/login", {
          email: "new.digits@example.com",
          password: "12345678",
        })
      ).body.error,
      "Email or password is incorrect.",
    );
    const created = await guest("POST", "/api/register", {
      email: "new.digits@example.com",
      name: "Dee",
      password: "00012345",
    });
    assert.equal(created.status, 200);
    const other = browser();
    assert.equal(
      (
        await other("POST", "/api/login", {
          email: "new.digits@example.com",
          password: "12345000",
        })
      ).status,
      400,
    );
    assert.equal(
      (
        await other("POST", "/api/login", {
          email: "new.digits@example.com",
          password: "00012345",
        })
      ).status,
      200,
    );
    const duplicate = await other("POST", "/api/register", {
      email: "NEW.DIGITS@example.com",
      name: "Dee",
      password: "00012345",
    });
    assert.deepEqual(
      [duplicate.status, Object.keys(duplicate.body.details)],
      [409, ["email"]],
    );
  },
);

test("addresses: malformed fields get per-field 400 details and nothing is saved", async () => {
  const alice = browser();
  await alice("POST", "/api/login", {
    email: "alice@storefront.example",
    password: PASSWORD,
  });
  const before = (await alice("GET", "/api/addresses")).body.length;
  const bad = await alice("POST", "/api/addresses", {
    label: "H",
    full_name: "A",
    line1: "x".repeat(101),
    city: "",
    postal_code: "!!",
    country: "ZZZZ",
  });
  assert.deepEqual(
    [bad.status, bad.body.details],
    [
      400,
      {
        line1: "Use at most 100 characters.",
        city: "Required.",
        postal_code: "Use 2 to 10 letters, digits, spaces or hyphens.",
        country: "Use the two-letter country code in capitals, like ES.",
      },
    ],
  );
  assert.equal((await alice("GET", "/api/addresses")).body.length, before);
  const ok = await alice("POST", "/api/addresses", {
    label: "Office",
    full_name: "Alice",
    line1: "Calle 1",
    city: "Bilbao",
    postal_code: "48001",
    country: "ES",
  });
  assert.equal(ok.status, 200);
});

test("malformed direct API calls change nothing and name the field", async () => {
  const shopper = browser();
  await shopper("POST", "/api/register", {
    email: "malformed@example.com",
    name: "Mal",
    password: "12345678",
  });
  await shopper("POST", "/api/cart", { slug: "fountain-pen", quantity: 2 });
  const quantities = async () =>
    (await shopper("GET", "/api/cart")).body.lines.map((line) => line.quantity);
  for (const quantity of ["", null, 1.5, -1, "abc", true]) {
    const put = await shopper("PUT", "/api/cart/fountain-pen", { quantity });
    assert.equal(put.status, 400, `PUT quantity ${JSON.stringify(quantity)}`);
    assert.ok(put.body.details.quantity);
    assert.equal(
      (await shopper("POST", "/api/cart", { slug: "fountain-pen", quantity }))
        .status,
      400,
    );
  }
  assert.deepEqual(await quantities(), [2]);
  assert.equal(
    (await shopper("PUT", "/api/cart/fountain-pen", { quantity: "3" })).status,
    200,
  );
  assert.deepEqual(await quantities(), [3]);

  assert.equal(
    (await shopper("GET", "/api/cart?coupon=bad%20code!")).body.coupon_error,
    "Coupon codes are up to 32 letters, digits or hyphens.",
  );
  assert.equal(
    (await shopper("GET", "/api/cart?coupon=NOPE")).body.coupon_error,
    "This coupon code does not exist.",
  );
  assert.equal(
    (await shopper("PUT", "/api/profile", { name: "  " })).body.details.name,
    "Enter your name.",
  );

  const address = await shopper("POST", "/api/addresses", {
    label: "Home",
    full_name: "Mal",
    line1: "Calle 1",
    city: "Bilbao",
    postal_code: "48001",
    country: "ES",
  });
  const form = {
    address_id:
      address.body.id ?? (await shopper("GET", "/api/addresses")).body[0].id,
    idempotency_key: "malformed-1",
  };
  const short = await shopper("POST", "/api/checkout", {
    ...form,
    card_number: "4242",
  });
  assert.deepEqual(
    [short.status, short.body.details],
    [
      400,
      { card_number: "Enter the 16 digits of the card; spaces are allowed." },
    ],
  );
  const declined = await shopper("POST", "/api/checkout", {
    ...form,
    card_number: "4000 0000 0000 0002",
  });
  assert.deepEqual(
    [declined.status, declined.body.details],
    [402, { card_number: "This card was declined. Use a different card." }],
  );
  assert.equal((await shopper("GET", "/api/orders")).body.length, 0);
  // The same form key still places exactly one order once the card is corrected.
  const placed = await shopper("POST", "/api/checkout", {
    ...form,
    card_number: "4242 4242 4242 4242",
  });
  assert.equal(placed.status, 201);
  assert.equal(
    (
      await shopper("POST", "/api/membership", {
        plan: "plus",
        card_number: "4242 4242",
      })
    ).body.details.card_number,
    "Enter the 16 digits of the card; spaces are allowed.",
  );
  assert.equal((await shopper("GET", "/api/session")).body.membership, null);

  const alice = browser();
  await alice("POST", "/api/login", {
    email: "alice@storefront.example",
    password: PASSWORD,
  });
  const delivered = (await alice("GET", "/api/orders")).body.find(
    (order) => order.shipment_status === "delivered",
  );
  const [item] = (await alice("GET", `/api/orders/${delivered.id}`)).body.items;
  assert.equal(
    (
      await alice("POST", `/api/orders/${delivered.id}/returns`, {
        lines: "all",
        reason: "x",
      })
    ).status,
    400,
  );
  const bad = await alice("POST", `/api/orders/${delivered.id}/returns`, {
    lines: [{ itemId: item.id, quantity: 1.5 }],
    reason: "",
  });
  assert.deepEqual(bad.body.details, {
    reason: "Tell us why you are returning these items.",
    [`item-${item.id}`]: "Enter a whole number, like 2.",
  });
  assert.equal(
    (await alice("GET", `/api/orders/${delivered.id}`)).body.returns.length,
    0,
  );

  const maria = browser();
  await maria("POST", "/api/login", {
    email: "maria.manager@storefront.example",
    password: PASSWORD,
  });
  const stock = async () =>
    (await maria("GET", "/api/products/enamel-mug")).body.stock;
  const before = await stock();
  for (const quantity of [0, -5, "2.5", "x", 1001])
    assert.ok(
      (
        await maria("POST", "/api/admin/products/enamel-mug/restock", {
          quantity,
        })
      ).body.details.quantity,
    );
  const unknown = await maria(
    "POST",
    "/api/admin/products/no-such-thing/restock",
    { quantity: 5 },
  );
  assert.deepEqual(
    [unknown.status, unknown.body.details],
    [404, { slug: "No product has this slug." }],
  );
  assert.equal(
    (
      await maria("POST", "/api/admin/products/Bad%20Slug/restock", {
        quantity: 5,
      })
    ).status,
    400,
  );
  assert.equal(await stock(), before);
  assert.equal(
    (await maria("GET", "/api/orders?status=lost")).body.details.status,
    "Choose a shipment status from the list.",
  );
  assert.equal(
    (
      await maria("POST", `/api/orders/${delivered.id}/shipment`, {
        status: "packed",
        note: { x: 1 },
      })
    ).status,
    400,
  );

  await alice("POST", `/api/orders/${delivered.id}/returns`, {
    lines: [{ itemId: item.id, quantity: 1 }],
    reason: "Chipped",
  });
  const [request] = (await maria("GET", "/api/admin/returns")).body;
  assert.equal(
    (
      await maria("POST", `/api/admin/returns/${request.id}`, {
        decision: "aprove",
      })
    ).status,
    400,
  );
  assert.equal(
    (await maria("GET", "/api/admin/returns")).body[0].status,
    "requested",
  );
});
