import { test } from "node:test";
import assert from "node:assert/strict";
import { openDatabase } from "../server/lib/db.ts";
import { seedStore } from "../server/lib/seed.ts";
import {
  addAddress,
  getUser,
  listAddresses,
  login,
  registerUser,
  requireRole,
  setDefaultAddress,
} from "../server/lib/accounts.ts";
import {
  addToCart,
  cartFor,
  cartLines,
  mergeGuestCart,
  setCartItem,
} from "../server/lib/cart.ts";
import { adjustStock, stockMovements } from "../server/lib/inventory.ts";
import { joinPlan, quote } from "../server/lib/pricing.ts";
import {
  advanceShipment,
  cancelOrder,
  checkout,
  decideReturn,
  getOrder,
  orderForViewer,
  refundFor,
  requestReturn,
} from "../server/lib/orders.ts";
import {
  activatePolicy,
  createPolicy,
  saveCoupon,
} from "../server/lib/admin.ts";
import { listOutbox } from "../server/lib/mail.ts";

const CARD = "4242424242424242";
const DAY = (day) => new Date(Date.UTC(2026, 11, day, 12));
const stock = (db, slug) =>
  db.prepare("SELECT id, stock FROM products WHERE slug = ?").get(slug);

function store() {
  const db = openDatabase();
  seedStore(db, "00123456");
  const users = {
    customer: getUser(db, 1),
    member: getUser(db, 2),
    support: getUser(db, 3),
    manager: getUser(db, 4),
  };
  addAddress(db, users.member.id, {
    line1: "Gran Via 2",
    city: "Bilbao",
    postal_code: "48002",
    country: "ES",
  });
  return { db, users };
}

function fill(db, user, items) {
  const cartId = cartFor(db, { userId: user.id }, true);
  for (const [slug, quantity] of items)
    addToCart(db, cartId, stock(db, slug).id, quantity, user);
  return cartId;
}

test("seed is deterministic: roles, policies and a delivered sample order", () => {
  const { db, users } = store();
  assert.deepEqual(
    Object.values(users).map(
      (user) => `${user.email}:${user.role}:${user.plan_code}`,
    ),
    [
      "customer@example.test:customer:null",
      "member@example.test:customer:plus",
      "support@example.test:support:null",
      "manager@example.test:manager:null",
    ],
  );
  const order = getOrder(db, 1);
  assert.deepEqual(
    [
      order.status,
      order.total_cents,
      order.tracking_number,
      order.policy.version,
    ],
    ["delivered", 4540, "TRK-000001", 2],
  );
  assert.deepEqual(
    order.events.map((event) => event.status),
    ["pending", "packed", "in_transit", "delivered"],
  );
  assert.throws(() => seedStore(db), /already seeded/);
});

test("accounts: unique email, login, exactly one default address, role checks", () => {
  const { db, users } = store();
  assert.throws(
    () =>
      registerUser(db, {
        email: "CUSTOMER@example.test",
        name: "Dup",
        password: "12345678",
      }),
    /already exists/,
  );
  assert.throws(
    () => registerUser(db, { email: "bad", name: "X", password: "12345678" }),
    /valid email/,
  );
  // Format problems are field errors; a wrong password and an unknown account
  // share one generic message.
  assert.throws(
    () => login(db, "customer@example.test", "wrong"),
    (error) => error.status === 400 && error.field === "password",
  );
  assert.throws(
    () => login(db, "not-an-email", "00123456"),
    (error) => error.status === 400 && error.field === "email",
  );
  assert.throws(
    () => login(db, "customer@example.test", "99999999"),
    (error) =>
      error.status === 401 &&
      error.message === "Email or password is incorrect.",
  );
  assert.throws(
    () => login(db, "nobody@example.test", "00123456"),
    (error) =>
      error.status === 401 &&
      error.message === "Email or password is incorrect.",
  );
  assert.equal(login(db, "customer@example.test", "00123456").user.id, 1);
  const second = addAddress(
    db,
    1,
    { line1: "Plaza 3", city: "Getxo", postal_code: "48990", country: "ES" },
    true,
  );
  setDefaultAddress(db, 1, second.id);
  assert.deepEqual(
    listAddresses(db, 1).map((address) => address.is_default),
    [0, 1],
  );
  assert.throws(() => setDefaultAddress(db, 2, second.id), /Address not found/);
  assert.throws(() => requireRole(null), /Log in/);
  assert.throws(
    () => requireRole(users.customer, ["manager"]),
    (error) => error.status === 403,
  );
});

test("authorization: another customer gets 403, staff can read any order", () => {
  const { db, users } = store();
  const intruder = registerUser(db, {
    email: "eve@example.test",
    name: "Eve",
    password: "12345678",
  });
  assert.throws(
    () => orderForViewer(db, intruder, 1),
    (error) => error.status === 403,
  );
  assert.equal(orderForViewer(db, users.support, 1).id, 1);
  assert.throws(
    () => advanceShipment(db, users.customer, 1, "packed"),
    (error) => error.status === 403,
  );
  assert.throws(
    () => decideReturn(db, users.support, 1, true),
    (error) => error.status === 403,
  );
});

test("cart: stock and members-only checks, guest cart merges capped at stock", () => {
  const { db, users } = store();
  const guest = cartFor(db, { guestToken: "guest-1" }, true);
  assert.throws(
    () => addToCart(db, guest, stock(db, "archival-ink-set").id),
    /out of stock/,
  );
  assert.throws(
    () => addToCart(db, guest, stock(db, "walnut-cutting-board").id),
    (error) => error.status === 403,
  );
  assert.throws(
    () => setCartItem(db, guest, stock(db, "compact-tent").id, 4),
    /Only 3/,
  );
  addToCart(db, guest, stock(db, "compact-tent").id, 2);
  fill(db, users.customer, [["compact-tent", 2]]);
  assert.equal(mergeGuestCart(db, "guest-1", users.customer.id), 1);
  assert.deepEqual(
    cartLines(db, cartFor(db, { userId: 1 })).map((line) => [
      line.slug,
      line.quantity,
    ]),
    [["compact-tent", 3]],
  );
  assert.equal(cartFor(db, { guestToken: "guest-1" }), null);
});

test("coupons: each rejection has its own message", () => {
  const { db, users } = store();
  const lines = [{ quantity: 1, unit_price_cents: 1000 }];
  const at = DAY(10);
  assert.throws(
    () => quote(db, users.customer, lines, "NOPE", at),
    /not found/,
  );
  assert.throws(
    () => quote(db, users.customer, lines, "SPRING25", at),
    /expired/,
  );
  assert.throws(
    () => quote(db, users.customer, lines, "SPRING25", new Date("2025-01-01")),
    /not valid yet/,
  );
  assert.throws(
    () => quote(db, users.customer, lines, "FIVEOFF", at),
    /at least 40.00 EUR/,
  );
  assert.throws(
    () => quote(db, users.customer, lines, "PLUS15", at),
    /members only/,
  );
  saveCoupon(db, {
    code: "OFF",
    kind: "fixed",
    value: 100,
    valid_from: "2026-01-01",
    valid_until: "2027-01-01",
  });
  db.prepare("UPDATE coupons SET active = 0 WHERE code = 'OFF'").run();
  assert.throws(
    () => quote(db, users.customer, lines, "off", at),
    /no longer active/,
  );
  assert.equal(
    quote(db, users.customer, lines, "welcome10", at).total_cents,
    1390,
  );
  fill(db, users.customer, [["enamel-mug", 1]]);
  checkout(
    db,
    users.customer,
    { idempotencyKey: "c1", card: CARD, coupon: "WELCOME10" },
    at,
  );
  assert.throws(
    () => quote(db, users.customer, lines, "WELCOME10", at),
    /already used/,
  );
  const big = [{ quantity: 1, unit_price_cents: 5000 }];
  for (const [index, email] of ["a@example.test", "b@example.test"].entries()) {
    const user = registerUser(db, {
      email,
      name: "Buyer",
      password: "12345678",
    });
    addAddress(db, user.id, {
      line1: "Street",
      city: "City",
      postal_code: "48001",
      country: "ES",
    });
    fill(db, user, [["fountain-pen", 1]]);
    checkout(
      db,
      user,
      { idempotencyKey: `f${index}`, card: CARD, coupon: "FIVEOFF" },
      at,
    );
  }
  assert.throws(
    () => quote(db, users.member, big, "FIVEOFF", at),
    /usage limit/,
  );
});

test("membership: discount, free shipping, members-only coupon; declined join is a no-op", () => {
  const { db, users } = store();
  const totals = quote(
    db,
    users.member,
    [{ quantity: 2, unit_price_cents: 1000 }],
    "PLUS15",
    DAY(10),
  );
  assert.deepEqual(
    [
      totals.member_discount_cents,
      totals.coupon_discount_cents,
      totals.shipping_cents,
      totals.total_cents,
    ],
    [200, 270, 0, 1530],
  );
  assert.throws(
    () => joinPlan(db, users.customer, "basic", "4000000000000002"),
    /declined/,
  );
  assert.equal(getUser(db, 1).plan_code, null);
  assert.equal(joinPlan(db, users.customer, "basic", CARD).code, "basic");
  assert.equal(getUser(db, 1).plan_code, "basic");
});

test("checkout: decline rolls back, same key returns the first order, email after commit", () => {
  const { db, users } = store();
  fill(db, users.member, [
    ["walnut-cutting-board", 1],
    ["enamel-mug", 2],
  ]);
  const before = stock(db, "walnut-cutting-board").stock;
  assert.throws(
    () =>
      checkout(
        db,
        users.member,
        { idempotencyKey: "k1", card: "4000000000000002" },
        DAY(10),
      ),
    (error) => error.status === 402,
  );
  assert.equal(stock(db, "walnut-cutting-board").stock, before);
  assert.equal(
    cartLines(db, cartFor(db, { userId: users.member.id })).length,
    2,
  );
  const order = checkout(
    db,
    users.member,
    { idempotencyKey: "k2", card: CARD },
    DAY(10),
  );
  const again = checkout(
    db,
    users.member,
    { idempotencyKey: "k2", card: CARD },
    DAY(10),
  );
  assert.equal(again.id, order.id);
  assert.equal(again.payments.length, 1);
  assert.deepEqual(
    [
      order.subtotal_cents,
      order.discount_cents,
      order.shipping_cents,
      order.total_cents,
    ],
    [8300, 830, 0, 7470],
  );
  assert.deepEqual(
    order.lines.map((line) => line.paid_cents),
    [2520, 4950],
  );
  assert.equal(stock(db, "walnut-cutting-board").stock, before - 1);
  assert.deepEqual(
    listOutbox(db, "member@example.test").map((mail) => mail.subject),
    [`Order #${order.id} confirmed`],
  );
  assert.throws(
    () =>
      checkout(db, users.member, { idempotencyKey: "k3", card: CARD }, DAY(10)),
    /cart is empty/,
  );
});

test("inventory: never negative, every change is a movement with a reason", () => {
  const { db } = store();
  const tent = stock(db, "compact-tent");
  assert.throws(() => adjustStock(db, tent.id, -4, "sale"), /Only 3/);
  assert.equal(stock(db, "compact-tent").stock, 3);
  assert.deepEqual(
    stockMovements(db, stock(db, "enamel-mug").id).map(
      (move) => `${move.reason}:${move.delta}`,
    ),
    ["restock:30", "sale:-2"],
  );
});

test("shipments: valid moves only, tracking events, cancel before dispatch frees stock", () => {
  const { db, users } = store();
  fill(db, users.member, [["compact-tent", 1]]);
  const order = checkout(
    db,
    users.member,
    { idempotencyKey: "s1", card: CARD },
    DAY(10),
  );
  assert.throws(
    () => advanceShipment(db, users.support, order.id, "delivered"),
    /from pending to delivered/,
  );
  advanceShipment(db, users.support, order.id, "packed", DAY(11));
  const cancelled = cancelOrder(db, users.member, order.id, DAY(11));
  assert.deepEqual(
    [
      cancelled.status,
      cancelled.refunded_cents,
      stock(db, "compact-tent").stock,
    ],
    ["cancelled", 17010, 3],
  );
  assert.deepEqual(
    cancelled.events.map((event) => event.status),
    ["pending", "packed", "cancelled"],
  );
  assert.throws(() => cancelOrder(db, users.customer, 1), /before dispatch/);
  assert.throws(
    () => advanceShipment(db, users.manager, 1, "in_transit"),
    /from delivered to in_transit/,
  );
});

test("returns: partial, pro rata minus restocking fee, inside the policy window", () => {
  const { db, users } = store();
  assert.equal(refundFor({ paid_cents: 2800, quantity: 2 }, 1, 10), 1260);
  assert.throws(
    () =>
      requestReturn(
        db,
        users.customer,
        1,
        [{ lineId: 2, quantity: 3 }],
        "too many",
        DAY(10),
      ),
    /at most 2/,
  );
  // A later policy change does not affect the order: it keeps v2 (30 days, 10%).
  activatePolicy(
    db,
    createPolicy(db, {
      window_days: 1,
      restocking_fee_percent: 50,
      summary: "Strict",
    }).id,
  );
  const order = requestReturn(
    db,
    users.customer,
    1,
    [{ lineId: 2, quantity: 1 }],
    "Chipped",
    DAY(20),
  );
  assert.deepEqual(
    order.returns.map((item) => [
      item.quantity,
      item.refund_cents,
      item.status,
    ]),
    [[1, 1260, "requested"]],
  );
  const mugs = stock(db, "enamel-mug").stock;
  const approved = decideReturn(
    db,
    users.manager,
    order.returns[0].id,
    true,
    DAY(21),
  );
  assert.deepEqual(
    [approved.refunded_cents, stock(db, "enamel-mug").stock],
    [1260, mugs + 1],
  );
  assert.throws(
    () => decideReturn(db, users.manager, order.returns[0].id, true),
    /already decided/,
  );
  assert.throws(
    () =>
      requestReturn(
        db,
        users.customer,
        1,
        [{ lineId: 2, quantity: 1 }],
        "Late",
        new Date("2027-01-04T00:00:00Z"),
      ),
    /window/,
  );
  fill(db, users.member, [["enamel-mug", 1]]);
  const fresh = checkout(
    db,
    users.member,
    { idempotencyKey: "r1", card: CARD },
    DAY(10),
  );
  assert.throws(
    () =>
      requestReturn(
        db,
        users.member,
        fresh.id,
        [{ lineId: fresh.lines[0].id, quantity: 1 }],
        "x",
        DAY(10),
      ),
    /after delivery/,
  );
});

test("validation: missing, malformed, out-of-range, forbidden inputs get field messages", () => {
  const { db, users } = store();
  const field = (fn) => {
    try {
      fn();
    } catch (error) {
      return `${error.status}:${error.field}`;
    }
    return "accepted";
  };
  const base = { email: "new@example.test", name: "New", password: "00012345" };
  assert.equal(
    field(() => registerUser(db, {})),
    "400:name",
  );
  assert.deepEqual(
    Object.keys(
      (() => {
        try {
          registerUser(db, {});
        } catch (error) {
          return error.fields;
        }
      })(),
    ),
    ["name", "email", "password"],
  );
  assert.equal(
    field(() => registerUser(db, { ...base, name: " " })),
    "400:name",
  );
  for (const password of [
    "abc12345",
    "1234 5678",
    "1234-5678",
    "1234567",
    "１２３４５６７８",
    "٠١٢٣٤٥٦٧",
    "1".repeat(65),
    12345678,
    undefined,
  ]) {
    assert.equal(
      field(() => registerUser(db, { ...base, password })),
      "400:password",
      String(password),
    );
  }
  assert.equal(
    field(() => registerUser(db, { ...base, password_confirm: "00012346" })),
    "400:password_confirm",
  );
  assert.equal(
    registerUser(db, { ...base, password_confirm: "00012345" }).email,
    "new@example.test",
  );
  assert.equal(
    login(db, "new@example.test", "00012345").user.email,
    "new@example.test",
  );
  assert.throws(() => login(db, "new@example.test", "00012346"), /incorrect/);
  assert.equal(
    registerUser(db, {
      ...base,
      email: "long@example.test",
      password: `0${"9".repeat(63)}`,
    }).email,
    "long@example.test",
  );
  assert.throws(
    () =>
      addAddress(db, 1, {
        line1: "x",
        city: "",
        postal_code: "1",
        country: "ES",
      }),
    /Fill in/,
  );
  const cartId = cartFor(db, { userId: 1 }, true);
  assert.throws(
    () => setCartItem(db, cartId, stock(db, "enamel-mug").id, -1),
    /whole number/,
  );
  assert.throws(
    () => setCartItem(db, cartId, stock(db, "enamel-mug").id, 1.5),
    /whole number/,
  );
  assert.throws(
    () => setCartItem(db, cartId, Number("abc"), 1),
    (error) => error.status === 404,
  );
  assert.throws(
    () =>
      saveCoupon(db, {
        code: "BIG",
        kind: "percent",
        value: 101,
        valid_from: "2026-01-01",
        valid_until: "2027-01-01",
      }),
    /at most 100/,
  );
  assert.throws(
    () =>
      saveCoupon(db, {
        code: "x",
        kind: "percent",
        value: 5,
        valid_from: "2026-01-01",
        valid_until: "2027-01-01",
      }),
    /3 to 20/,
  );
  assert.throws(
    () =>
      saveCoupon(db, {
        code: "BACK",
        kind: "fixed",
        value: 5,
        valid_from: "2027-01-01",
        valid_until: "2026-01-01",
      }),
    /end after/,
  );
  assert.throws(
    () =>
      createPolicy(db, {
        window_days: 30,
        restocking_fee_percent: 150,
        summary: "x",
      }),
    /0 to 100/,
  );
  assert.throws(
    () =>
      createPolicy(db, {
        window_days: -1,
        restocking_fee_percent: 0,
        summary: "x",
      }),
    /0 to 365/,
  );
  assert.throws(
    () =>
      checkout(db, users.customer, {
        idempotencyKey: "",
        card: "4242424242424242",
      }),
    /checkout key/,
  );
  fill(db, users.member, [["enamel-mug", 1]]);
  assert.throws(
    () => checkout(db, users.member, { idempotencyKey: "v1", card: "42" }),
    /12 to 19 digits/,
  );
});
