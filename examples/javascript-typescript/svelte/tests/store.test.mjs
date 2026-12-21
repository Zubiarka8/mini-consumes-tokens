import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { formatPrice } from "../src/lib/format.js";
import { allocateDiscount } from "../src/lib/server/pricing.js";
import { SEED_CARD, SEED_DATE, seed } from "../src/lib/server/seed.js";
import {
  DECLINED_CARD,
  Outbox,
  addAddress,
  addItem,
  advanceShipment,
  authenticate,
  cancelOrder,
  cartCount,
  cartFor,
  decideReturn,
  findProduct,
  findValidCoupon,
  getCartLines,
  getOrder,
  getSessionUser,
  createSession,
  joinPlan,
  listAddresses,
  listFavorites,
  activatePolicy,
  activePolicy,
  couponFormValues,
  getCoupon,
  listCoupons,
  listPolicies,
  publishPolicy,
  saveCoupon,
  listProducts,
  makeDefault,
  mergeGuestCart,
  openDatabase,
  placeOrder,
  register,
  requestReturn,
  restock,
  stockMovements,
  toggleFavorite,
} from "../src/lib/server/index.js";

const PASSWORD = "fixture-password-1";
const at = new Date("2026-12-10T12:00:00Z");

function store() {
  const db = openDatabase(":memory:");
  const ids = seed(db, PASSWORD);
  const product = (slug) => ids.productIds[slug];
  const user = (index) => ({
    ...authenticate(
      db,
      ["customer", "other", "support", "manager"][index] + "@example.test",
      PASSWORD,
    ),
  });
  return { db, ids, product, user };
}

function checkout(db, customer, extra = {}) {
  const cartId = cartFor(db, { userId: customer.id });
  const addressId = listAddresses(db, customer.id)[0].id;
  return placeOrder(
    db,
    {
      user: customer,
      cartId,
      card: SEED_CARD,
      idempotencyKey: `k-${Math.random()}`,
      addressId,
      ...extra,
    },
    undefined,
    at,
  );
}

const stockOf = (db, id) =>
  db.prepare("SELECT stock FROM products WHERE id = ?").get(id).stock;

test("seed is deterministic and the database keeps its migrations", () => {
  const { db, ids } = store();
  assert.equal(listProducts(db).total, 12);
  assert.equal(db.prepare("SELECT count(*) AS n FROM categories").get().n, 3);
  assert.equal(
    db.prepare("SELECT max(version) AS v FROM schema_migrations").get().v,
    2,
  );
  const order = getOrder(db, ids.orderId, {
    id: ids.userIds[0],
    role: "customer",
  });
  assert.deepEqual(
    [order.status, order.total_cents, order.tracking_number],
    ["delivered", 4675, "TRK00000001"],
  );
  assert.equal(formatPrice(order.total_cents), "€46.75");
});

test("registration rejects duplicate emails and bad input; sessions resolve users", () => {
  const { db } = store();
  assert.throws(
    () =>
      register(db, {
        email: "CUSTOMER@example.test",
        name: "X",
        password: "longenough",
      }),
    (e) => e.fields.email === "An account with this email already exists.",
  );
  assert.throws(
    () => register(db, { email: "nope", name: "", password: "short" }),
    (e) => Object.keys(e.fields).join() === "email,name,password",
  );
  const id = register(db, {
    email: "new@example.test",
    name: "New",
    password: "longenough",
  });
  assert.equal(authenticate(db, "new@example.test", "wrong-password"), null);
  assert.equal(
    getSessionUser(db, createSession(db, id, at), at).email,
    "new@example.test",
  );
});

test("an account always has exactly one default address", () => {
  const { db, user } = store();
  const customer = user(0);
  const second = addAddress(db, customer.id, {
    label: "Work",
    line1: "2 Sample Road",
    city: "Testville",
    postcode: "00002",
    country: "Spain",
  });
  assert.equal(
    listAddresses(db, customer.id).filter((a) => a.is_default).length,
    1,
  );
  makeDefault(db, customer.id, second);
  assert.deepEqual(
    listAddresses(db, customer.id).map((a) => [a.label, a.is_default]),
    [
      ["Work", 1],
      ["Home", 0],
    ],
  );
  assert.throws(() => makeDefault(db, user(1).id, second), { status: 404 });
});

test("catalog search, filters, sort, pagination and photo fallback", () => {
  const { db } = store();
  assert.deepEqual(
    listProducts(db, { q: "NIB" }).items.map((p) => p.slug),
    ["fountain-pen"],
  );
  assert.deepEqual(
    listProducts(db, {
      category: "outdoors",
      inStock: true,
      sort: "price_asc",
    }).items.map((p) => p.slug),
    ["wool-beanie", "field-binoculars", "compact-tent"],
  );
  assert.deepEqual(listProducts(db, { page: 99 }).page, 2);
  assert.equal(
    findProduct(db, "linen-tea-towel").photos[0].src,
    "/placeholder.svg",
  );
  assert.equal(findProduct(db, "compact-tent").photos.length, 2);
  assert.equal(findProduct(db, "missing"), null);
});

test("favorites are stored per account", () => {
  const { db, product, user } = store();
  assert.equal(toggleFavorite(db, user(0).id, product("enamel-mug")), true);
  assert.deepEqual(
    listFavorites(db, user(0).id).map((p) => p.slug),
    ["enamel-mug"],
  );
  assert.deepEqual(listFavorites(db, user(1).id), []);
  assert.equal(toggleFavorite(db, user(0).id, product("enamel-mug")), false);
});

test("cart enforces stock and members-only, and merges a guest cart capped at stock", () => {
  const { db, product, user } = store();
  const guest = cartFor(db, { token: "guest-token" });
  assert.throws(() => addItem(db, guest, product("brass-pencil-case")), {
    message: "Brass Pencil Case is out of stock.",
  });
  assert.throws(() => addItem(db, guest, product("fountain-pen")), {
    message: "Fountain Pen is for members only.",
  });
  assert.equal(
    addItem(db, guest, product("compact-tent"), 2),
    "Added 2 × Compact Tent to your cart.",
  );
  assert.throws(() => addItem(db, guest, product("compact-tent"), 2), {
    message: "Only 3 of Compact Tent left in stock.",
  });
  const customer = user(0);
  addItem(db, cartFor(db, { userId: customer.id }), product("compact-tent"), 2);
  mergeGuestCart(db, "guest-token", customer.id);
  assert.deepEqual(
    getCartLines(db, cartFor(db, { userId: customer.id })).map((l) => [
      l.slug,
      l.quantity,
    ]),
    [["compact-tent", 3]],
  );
  assert.equal(
    db.prepare("SELECT 1 FROM carts WHERE token = ?").get("guest-token"),
    undefined,
  );
});

test("each coupon rule has its own rejection message", () => {
  const { db, user } = store();
  const check = (code, context, when = at) =>
    assert.throws(() => findValidCoupon(db, code, context, when), {
      name: "CouponError",
    });
  check("NOPE", {});
  check("SPRING20", {});
  check("WELCOME10", {}, new Date("2025-06-01"));
  check("SAVE5", { subtotal: 2999 });
  check("MEMBERS15", { subtotal: 5000 });
  assert.throws(() => findValidCoupon(db, "SAVE5", { subtotal: 2999 }, at), {
    message: "This coupon needs a subtotal of at least €30.00.",
  });
  assert.equal(
    findValidCoupon(db, "welcome10", { userId: user(0).id }, at).code,
    "WELCOME10",
  );
});

test("checkout charges once per idempotency key and records sales", () => {
  const { db, product, user } = store();
  const customer = user(0);
  addItem(db, cartFor(db, { userId: customer.id }), product("wool-beanie"), 2);
  const first = checkout(db, customer, {
    idempotencyKey: "retry-me",
    couponCode: "WELCOME10",
  });
  const retry = checkout(db, customer, {
    idempotencyKey: "retry-me",
    couponCode: "WELCOME10",
  });
  assert.deepEqual(retry, { orderId: first.orderId, replayed: true });
  assert.equal(
    db
      .prepare(
        "SELECT count(*) AS n FROM payments WHERE kind = 'charge' AND order_id = ?",
      )
      .get(first.orderId).n,
    1,
  );
  const order = getOrder(db, first.orderId, customer);
  assert.deepEqual(
    [
      order.subtotal_cents,
      order.discount_cents,
      order.shipping_cents,
      order.total_cents,
    ],
    [5000, 500, 0, 4500],
  );
  assert.equal(stockOf(db, product("wool-beanie")), 16);
  assert.deepEqual(stockMovements(db, product("wool-beanie")).at(-1), {
    delta: -2,
    reason: "sale",
    order_id: first.orderId,
  });
  assert.equal(
    new Outbox(db).messagesFor(customer.email).at(-1).subject,
    `Order #${first.orderId} confirmed`,
  );
  addItem(db, cartFor(db, { userId: customer.id }), product("wool-beanie"), 1);
  assert.throws(() => checkout(db, customer, { couponCode: "WELCOME10" }), {
    message: "You have already used this coupon.",
  });
});

test("a declined card rolls back the whole order", () => {
  const { db, product, user } = store();
  const customer = user(0);
  const cartId = cartFor(db, { userId: customer.id });
  addItem(db, cartId, product("enamel-mug"), 3);
  assert.throws(() => checkout(db, customer, { card: DECLINED_CARD }), {
    status: 402,
  });
  assert.equal(stockOf(db, product("enamel-mug")), 24);
  assert.equal(cartCount(db, cartId), 3);
  assert.equal(db.prepare("SELECT count(*) AS n FROM orders").get().n, 1);
});

test("membership gives a discount, free shipping and members-only access", () => {
  const { db, product, user } = store();
  const customer = user(0);
  assert.throws(
    () => joinPlan(db, customer.id, "plus", DECLINED_CARD, undefined, at),
    { status: 402 },
  );
  joinPlan(db, customer.id, "plus", SEED_CARD, undefined, at);
  addItem(
    db,
    cartFor(db, { userId: customer.id }),
    product("fountain-pen"),
    1,
    true,
  );
  const order = getOrder(
    db,
    checkout(db, customer, { couponCode: "MEMBERS15" }).orderId,
    customer,
  );
  assert.deepEqual(
    [order.discount_cents, order.shipping_cents, order.total_cents],
    [640 + 864, 0, 4896],
  );
});

test("authorization: other customers get 404, support views, only staff ship", () => {
  const { db, ids, user } = store();
  assert.throws(() => getOrder(db, ids.orderId, user(1)), { status: 404 });
  assert.equal(getOrder(db, ids.orderId, user(2)).id, ids.orderId);
  assert.throws(() => advanceShipment(db, ids.orderId, "packed", user(0)), {
    status: 403,
  });
  assert.throws(() => requestReturn(db, ids.orderId, user(2), {}, "", at), {
    status: 403,
  });
  assert.throws(() => decideReturn(db, 1, true, user(2), at), { status: 403 });
});

test("shipment moves follow the state machine and cancellation releases stock", () => {
  const { db, product, user } = store();
  const customer = user(0);
  const staff = user(2);
  addItem(
    db,
    cartFor(db, { userId: customer.id }),
    product("pour-over-kettle"),
    2,
  );
  const { orderId } = checkout(db, customer);
  assert.throws(() => advanceShipment(db, orderId, "delivered", staff, at), {
    message: "An order cannot move from pending to delivered.",
  });
  advanceShipment(db, orderId, "packed", staff, at);
  assert.equal(cancelOrder(db, orderId, customer, at), 9600);
  assert.equal(stockOf(db, product("pour-over-kettle")), 7);
  assert.deepEqual(
    getOrder(db, orderId, customer).events.map((e) => e.to_status),
    ["pending", "packed", "cancelled"],
  );
  assert.throws(() => cancelOrder(db, orderId, customer, at), {
    message: "Orders can only be cancelled before dispatch.",
  });
});

test("partial return refunds pro rata minus the restocking fee and restocks on approval", () => {
  const { db, ids, product, user } = store();
  const customer = user(0);
  const order = getOrder(db, ids.orderId, customer);
  const notebook = order.lines.find(
    (line) => line.name === "Dot Grid Notebook",
  );
  assert.throws(
    () =>
      requestReturn(db, ids.orderId, customer, { [notebook.id]: 3 }, "", at),
    { message: "You can return at most 2 of Dot Grid Notebook." },
  );
  assert.throws(
    () =>
      requestReturn(
        db,
        ids.orderId,
        customer,
        { [notebook.id]: 1 },
        "",
        new Date("2027-01-04T10:00:00Z"),
      ),
    { message: "The return window closed on 2027-01-03." },
  );
  const { returnId, refund, fee } = requestReturn(
    db,
    ids.orderId,
    customer,
    { [notebook.id]: 1 },
    "Too many",
    at,
  );
  assert.deepEqual([refund, fee], [1161, 129]);
  decideReturn(db, returnId, true, user(3), at);
  assert.equal(stockOf(db, product("dot-grid-notebook")), 39);
  assert.equal(getOrder(db, ids.orderId, customer).refunded_cents, 1161);
  assert.throws(() => decideReturn(db, returnId, false, user(3), at), {
    message: "This return was already decided.",
  });
  restock(db, product("brass-pencil-case"), 5, at);
  assert.deepEqual(stockMovements(db, product("brass-pencil-case")), [
    { delta: 5, reason: "restock", order_id: null },
  ]);
  assert.ok(SEED_DATE < at);
});

test("discount allocation never loses or invents a cent", () => {
  assert.deepEqual(allocateDiscount([1000, 1000, 1000], 100), [966, 967, 967]);
  const paid = allocateDiscount([999, 1, 500], 151);
  assert.equal(
    paid.reduce((a, b) => a + b, 0),
    1500 - 151,
  );
});

const couponForm = (overrides = {}) => ({
  code: "winter8",
  kind: "fixed",
  amount: "8",
  startsAt: "2026-12-01",
  endsAt: "2027-02-28",
  minSubtotal: "20",
  membersOnly: "",
  usageLimit: "",
  ...overrides,
});

test("managers create and edit coupons with validation, duplicates and date ranges", () => {
  const { db, user } = store();
  const manager = user(3);
  const fieldsOf = (work) => {
    try {
      work();
    } catch (failure) {
      return failure.fields;
    }
    assert.fail("expected a validation error");
  };
  assert.throws(() => saveCoupon(db, couponForm(), user(2)), { status: 403 });
  assert.throws(() => saveCoupon(db, couponForm(), user(0)), { status: 403 });
  assert.deepEqual(
    fieldsOf(() =>
      saveCoupon(
        db,
        couponForm({
          code: "x",
          kind: "percent",
          amount: "120",
          startsAt: "2027-02-30",
          endsAt: "",
          minSubtotal: "-1",
          usageLimit: "0",
        }),
        manager,
      ),
    ),
    {
      code: "Use 3 to 32 letters, digits, - or _.",
      amount: "A percentage must be a whole number from 1 to 100.",
      startsAt: "Enter a valid start date.",
      endsAt: "Enter a valid end date.",
      minSubtotal: "Enter €0.00 or more.",
      usageLimit: "Leave empty for unlimited, or use a whole number from 1.",
    },
  );
  assert.deepEqual(
    fieldsOf(() =>
      saveCoupon(db, couponForm({ startsAt: "2027-03-01" }), manager),
    ),
    { endsAt: "The end date must be on or after the start date." },
  );
  assert.deepEqual(
    fieldsOf(() => saveCoupon(db, couponForm({ code: "Welcome10" }), manager)),
    { code: "Another coupon already uses this code." },
  );

  const id = saveCoupon(db, couponForm(), manager);
  const created = getCoupon(db, id);
  assert.deepEqual(
    [created.code, created.amount, created.min_subtotal_cents, created.ends_at],
    ["WINTER8", 800, 2000, "2027-02-28T23:59:59.999Z"],
  );
  assert.deepEqual(
    couponFormValues(created),
    couponForm({ code: "WINTER8", amount: "8.00", minSubtotal: "20.00" }),
  );
  saveCoupon(
    db,
    couponForm({ code: "WINTER8", kind: "percent", amount: "25" }),
    manager,
    id,
  );
  assert.equal(getCoupon(db, id).amount, 25);
  assert.throws(() => saveCoupon(db, couponForm(), manager, 999), {
    status: 404,
  });
  assert.equal(listCoupons(db).length, 5);
});

test("coupon limit cannot drop below redemptions, and an edited coupon applies at checkout", () => {
  const { db, product, user } = store();
  const [customer, manager] = [user(0), user(3)];
  const save5 = listCoupons(db).find((coupon) => coupon.code === "SAVE5");
  saveCoupon(
    db,
    { ...couponFormValues(save5), amount: "8", minSubtotal: "20" },
    manager,
    save5.id,
  );
  addItem(db, cartFor(db, { userId: customer.id }), product("enamel-mug"), 2);
  const { orderId } = checkout(db, customer, { couponCode: "save5" });
  const order = getOrder(db, orderId, customer);
  assert.deepEqual(
    [
      order.subtotal_cents,
      order.discount_cents,
      order.shipping_cents,
      order.total_cents,
      order.coupon_id,
    ],
    [3200, 800, 495, 2895, save5.id],
  );
  const other = user(1);
  addItem(db, cartFor(db, { userId: other.id }), product("enamel-mug"), 2);
  checkout(db, other, { couponCode: "SAVE5" });
  assert.throws(
    () =>
      saveCoupon(
        db,
        { ...couponFormValues(getCoupon(db, save5.id)), usageLimit: "1" },
        manager,
        save5.id,
      ),
    (e) =>
      e.fields.usageLimit ===
      "Already used 2 times; the limit cannot be lower.",
  );
  saveCoupon(
    db,
    { ...couponFormValues(getCoupon(db, save5.id)), usageLimit: "2" },
    manager,
    save5.id,
  );
  assert.throws(
    () =>
      findValidCoupon(db, "SAVE5", { userId: manager.id, subtotal: 9000 }, at),
    { message: "This coupon has reached its usage limit." },
  );
  saveCoupon(
    db,
    { ...couponFormValues(getCoupon(db, save5.id)), amount: "1" },
    manager,
    save5.id,
  );
  assert.equal(
    getOrder(db, orderId, customer).discount_cents,
    800,
    "past orders keep their discount",
  );
});

test("return policy versions are immutable snapshots; new orders use the active one", () => {
  const { db, ids, product, user } = store();
  const [customer, manager] = [user(0), user(3)];
  assert.throws(
    () => publishPolicy(db, { windowDays: "7", feePercent: "0" }, user(2)),
    { status: 403 },
  );
  assert.throws(
    () => publishPolicy(db, { windowDays: "0", feePercent: "60" }, manager),
    (e) => Object.keys(e.fields).join() === "windowDays,feePercent",
  );
  assert.throws(
    () => publishPolicy(db, { windowDays: "30", feePercent: "10" }, manager),
    { message: "The active policy already has these terms." },
  );
  assert.deepEqual(
    publishPolicy(db, { windowDays: "7", feePercent: "0" }, manager),
    { id: 3, version: 3 },
  );
  assert.deepEqual(
    listPolicies(db).map((p) => [p.version, p.active, p.orders]),
    [
      [3, 1, 0],
      [2, 0, 1],
      [1, 0, 0],
    ],
  );
  assert.throws(
    () =>
      db
        .prepare(
          "UPDATE return_policies SET window_days = 99 WHERE version = 2",
        )
        .run(),
    /immutable/,
  );
  assert.throws(
    () => db.prepare("DELETE FROM return_policies WHERE version = 2").run(),
    /referenced by orders/,
  );
  assert.throws(
    () =>
      db
        .prepare("UPDATE return_policies SET active = 1 WHERE version = 1")
        .run(),
    /UNIQUE/,
  );

  // The seed order was paid under v2 (30 days, 10% fee): still returnable on day 9 with the v2 fee.
  const notebook = getOrder(db, ids.orderId, customer).lines.find(
    (line) => line.name === "Dot Grid Notebook",
  );
  assert.deepEqual(
    requestReturn(db, ids.orderId, customer, { [notebook.id]: 1 }, "", at),
    { returnId: 1, refund: 1161, fee: 129 },
  );

  addItem(db, cartFor(db, { userId: customer.id }), product("wool-beanie"), 1);
  const { orderId } = checkout(db, customer);
  assert.equal(getOrder(db, orderId, customer).policy_id, 3);
  ["packed", "in_transit", "delivered"].forEach((status) =>
    advanceShipment(db, orderId, status, manager, at),
  );
  const line = getOrder(db, orderId, customer).lines[0];
  assert.throws(
    () =>
      requestReturn(
        db,
        orderId,
        customer,
        { [line.id]: 1 },
        "",
        new Date("2026-12-18T12:00:00Z"),
      ),
    { message: "The return window closed on 2026-12-17." },
  );
  assert.deepEqual(
    requestReturn(db, orderId, customer, { [line.id]: 1 }, "", at).fee,
    0,
  );
  activatePolicy(db, 1, manager);
  assert.equal(activePolicy(db).version, 1);
  assert.throws(() => activatePolicy(db, 42, manager), { status: 404 });
});

test("coupons and policies persist in the database file across connections", () => {
  const dir = mkdtempSync(join(tmpdir(), "svelte-store-"));
  const file = join(dir, "store.db");
  try {
    const first = openDatabase(file);
    seed(first, PASSWORD);
    const manager = {
      ...authenticate(first, "manager@example.test", PASSWORD),
    };
    saveCoupon(first, couponForm(), manager);
    publishPolicy(first, { windowDays: "21", feePercent: "5" }, manager);
    first.close();
    const second = openDatabase(file);
    assert.equal(
      second.prepare("SELECT max(version) AS v FROM schema_migrations").get().v,
      2,
    );
    assert.ok(listCoupons(second).some((coupon) => coupon.code === "WINTER8"));
    assert.deepEqual(
      [activePolicy(second).version, activePolicy(second).window_days],
      [3, 21],
    );
    second.close();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("ineligible returns are rejected and rejected returns free the quantity again", () => {
  const { db, ids, product, user } = store();
  const [customer, manager] = [user(0), user(3)];
  addItem(db, cartFor(db, { userId: customer.id }), product("enamel-mug"), 1);
  const { orderId } = checkout(db, customer);
  assert.throws(() => requestReturn(db, orderId, customer, { 1: 1 }, "", at), {
    message: "Returns open once the order is delivered.",
  });
  assert.throws(() => requestReturn(db, ids.orderId, user(1), {}, "", at), {
    status: 404,
  });
  assert.throws(() => requestReturn(db, ids.orderId, customer, {}, "", at), {
    message: "Choose at least one item to return.",
  });
  const mug = getOrder(db, ids.orderId, customer).lines.find(
    (line) => line.name === "Enamel Mug",
  );
  assert.throws(
    () => requestReturn(db, ids.orderId, customer, { [mug.id]: 0.5 }, "", at),
    { message: "You can return at most 1 of Enamel Mug." },
  );
  const { returnId } = requestReturn(
    db,
    ids.orderId,
    customer,
    { [mug.id]: 1 },
    "Chipped",
    at,
  );
  assert.throws(
    () => requestReturn(db, ids.orderId, customer, { [mug.id]: 1 }, "", at),
    { message: "You can return at most 0 of Enamel Mug." },
  );
  decideReturn(db, returnId, false, manager, at);
  assert.equal(getOrder(db, ids.orderId, customer).refunded_cents, 0);
  assert.equal(
    requestReturn(db, ids.orderId, customer, { [mug.id]: 1 }, "", at).refund,
    1440,
  );
});
