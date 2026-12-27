import { test } from "node:test";
import assert from "node:assert/strict";
import * as store from "../src/domain/services.js";
import { DECLINED_CARD } from "../src/domain/payments.js";
import { seed, TEST_CARD } from "../src/domain/seed.js";
import { seededStore, PASSWORD } from "./helpers.mjs";

const productId = (db, slug) =>
  db.prepare("SELECT id FROM products WHERE slug = ?").get(slug).id;
const stockOf = (db, slug) =>
  db.prepare("SELECT stock FROM products WHERE slug = ?").get(slug).stock;
const defaultAddress = (db, user) =>
  db
    .prepare("SELECT id FROM addresses WHERE user_id = ? AND is_default = 1")
    .get(user.id).id;

test("seed is repeatable and matches the contract", () => {
  const { db } = seededStore();
  seed(db, PASSWORD);
  const count = (table) =>
    db
      .prepare(
        `
      SELECT COUNT(*) AS n
      FROM ${table}
    `,
      )
      .get().n;
  assert.deepEqual(
    [
      count("categories"),
      count("products"),
      count("plans"),
      count("coupons"),
      count("users"),
      count("orders"),
    ],
    [3, 12, 2, 4, 4, 1],
  );
  assert.equal(
    db.prepare("SELECT version FROM return_policies WHERE is_active = 1").get()
      .version,
    2,
  );
  assert.equal(stockOf(db, "brass-pencil-case"), 0);
});

test("accounts: unique email, login, one default address", () => {
  const { db, users } = seededStore();
  assert.throws(
    () =>
      store.registerUser(db, {
        email: "ALICE@storefront.example",
        name: "A",
        password: "0123456789",
      }),
    /already exists/,
  );
  assert.throws(
    () => store.authenticate(db, "alice@storefront.example", "99999999"),
    /incorrect/,
  );
  assert.equal(
    store.authenticate(db, "alice@storefront.example", PASSWORD).role,
    "customer",
  );
  const alice = users.alice;
  const work = store.saveAddress(db, alice, {
    label: "Work",
    full_name: "Alice",
    line1: "2 Side St",
    city: "Bilbao",
    postal_code: "48002",
    country: "ES",
    is_default: true,
  });
  const defaults = store
    .listAddresses(db, alice)
    .filter((address) => address.is_default);
  assert.deepEqual(
    defaults.map((address) => address.id),
    [work.id],
  );
  store.deleteAddress(db, alice, work.id);
  assert.equal(
    store.listAddresses(db, alice).filter((address) => address.is_default)
      .length,
    1,
  );
  assert.throws(
    () => store.ownedAddress(db, users.bruno, work.id),
    /not found/,
  );
});

test("catalog search, filters, pagination and placeholder image", () => {
  const { db } = seededStore();
  assert.deepEqual(
    store
      .listProducts(db, { q: "kettle" })
      .items.map((product) => product.slug),
    ["pour-over-kettle"],
  );
  assert.equal(
    store.listProducts(db, { category: "kitchen", inStock: true }).total,
    4,
  );
  assert.equal(store.listProducts(db, { inStock: true }).total, 11);
  const page2 = store.listProducts(db, { sort: "-price", page: 2 });
  assert.equal(page2.pages, 2);
  assert.equal(page2.items.length, 6);
  assert.equal(store.listProducts(db, { page: 99 }).page, 2);
  assert.equal(
    store.getProduct(db, "copper-saucepan").images[0].path,
    "/icon.svg",
  );
  assert.throws(() => store.getProduct(db, "missing"), store.AppError);
});

test("the catalog page keeps the row order and the product shape", () => {
  const { db } = seededStore();
  const { items } = store.listProducts(db);
  assert.deepEqual(
    items.map((product) => product.slug),
    [
      "archival-ink-set",
      "brass-pencil-case",
      "compact-tent",
      "copper-saucepan",
      "dot-grid-notebook",
      "enamel-mug",
    ],
  );
  assert.deepEqual(Object.keys(items[0]), [
    "id",
    "slug",
    "name",
    "description",
    "category",
    "price_cents",
    "stock",
    "members_only",
    "images",
    "favorite",
  ]);
});

test("favorites are per account and require login", () => {
  const { db, users } = seededStore();
  assert.throws(() => store.setFavorite(db, null, "fountain-pen"), /log in/);
  store.setFavorite(db, users.alice, "fountain-pen");
  store.setFavorite(db, users.alice, "fountain-pen");
  assert.deepEqual(
    store.listFavorites(db, users.alice).map((product) => product.slug),
    ["fountain-pen"],
  );
  assert.deepEqual(store.listFavorites(db, users.bruno), []);
  store.setFavorite(db, users.alice, "fountain-pen", false);
  assert.deepEqual(store.listFavorites(db, users.alice), []);
});

test("cart enforces stock and members-only, and the guest cart merges capped at stock", () => {
  const { db, users } = seededStore();
  const guest = { user: null, guestToken: null };
  const { cart } = store.addToCart(db, guest, "compact-tent", 2);
  assert.throws(
    () =>
      store.addToCart(db, { guestToken: cart.guest_token }, "compact-tent", 1),
    /Only 2/,
  );
  assert.throws(
    () =>
      store.addToCart(
        db,
        { guestToken: cart.guest_token },
        "brass-pencil-case",
        1,
      ),
    /out of stock/,
  );
  assert.throws(
    () =>
      store.addToCart(
        db,
        { guestToken: cart.guest_token },
        "copper-saucepan",
        1,
      ),
    /members only/,
  );
  store.addToCart(db, { user: users.alice }, "compact-tent", 1);
  store.mergeGuestCart(db, users.alice, cart.guest_token);
  const lines = store.cartSummary(db, { user: users.alice }).lines;
  assert.deepEqual(
    lines.map((line) => [line.slug, line.quantity]),
    [["compact-tent", 2]],
  );
  assert.equal(store.findCart(db, { guestToken: cart.guest_token }), null);
  store.addToCart(db, { user: users.bruno }, "copper-saucepan", 1);
});

test("coupons reject with distinct messages and members get discounts", () => {
  const { db, users } = seededStore();
  const rejection = (code, user, subtotal) => {
    try {
      store.validateCoupon(db, code, user, subtotal);
    } catch (error) {
      return error.message;
    }
    assert.fail(`${code} was accepted`);
  };
  const messages = [
    rejection("NOPE", users.alice, 5000),
    rejection("EXPIRED5", users.alice, 5000),
    rejection("BIG20", users.alice, 5000),
    rejection("PLUS15", users.alice, 5000),
  ];
  assert.equal(new Set(messages).size, 4);
  const lines = [{ unit_price_cents: 10000, quantity: 1 }];
  const bruno = store.priceLines(db, lines, users.bruno, "PLUS15");
  assert.deepEqual(
    [
      bruno.member_discount_cents,
      bruno.coupon_discount_cents,
      bruno.shipping_cents,
      bruno.total_cents,
    ],
    [1000, 1350, 0, 7650],
  );
  const alice = store.priceLines(
    db,
    [{ unit_price_cents: 1000, quantity: 1 }],
    users.alice,
    "WELCOME10",
  );
  assert.deepEqual(
    [alice.discount_cents, alice.shipping_cents, alice.total_cents],
    [100, 495, 1395],
  );
});

test("checkout: decline rolls back, retry with the same key returns the first order once", () => {
  const { db, users } = seededStore();
  const alice = users.alice;
  store.addToCart(db, { user: alice }, "fountain-pen", 2);
  const request = {
    addressId: defaultAddress(db, alice),
    cardNumber: DECLINED_CARD,
    couponCode: "WELCOME10",
    idempotencyKey: "form-1",
  };
  assert.throws(() => store.placeOrder(db, alice, request), /declined/);
  assert.equal(stockOf(db, "fountain-pen"), 12);
  assert.equal(store.cartSummary(db, { user: alice }).lines.length, 1);
  assert.equal(
    db.prepare("SELECT times_used FROM coupons WHERE code = 'WELCOME10'").get()
      .times_used,
    0,
  );
  const first = store.placeOrder(db, alice, {
    ...request,
    cardNumber: TEST_CARD,
  });
  const retry = store.placeOrder(db, alice, {
    ...request,
    cardNumber: TEST_CARD,
  });
  assert.equal(first.created, true);
  assert.equal(retry.created, false);
  assert.equal(retry.order.id, first.order.id);
  assert.equal(
    db
      .prepare(
        "SELECT COUNT(*) AS n FROM payments WHERE kind = 'charge' AND description = ?",
      )
      .get(`Order ${first.order.number}`).n,
    1,
  );
  assert.equal(stockOf(db, "fountain-pen"), 10);
  assert.deepEqual(
    store
      .stockMovements(db, productId(db, "fountain-pen"))
      .map((move) => [move.delta, move.reason]),
    [[-2, "sale"]],
  );
  assert.equal(
    store.outbox(db).filter((mail) => mail.subject.includes(first.order.number))
      .length,
    1,
  );
  store.addToCart(db, { user: alice }, "enamel-mug", 1);
  assert.throws(
    () =>
      store.placeOrder(db, alice, {
        ...request,
        cardNumber: TEST_CARD,
        idempotencyKey: "form-2",
      }),
    /already used/,
  );
});

test(
  "authorization: customers see only their orders; support advances shipments; only managers " +
    "restock",
  () => {
    const { db, users } = seededStore();
    const [order] = store.listOrders(db, users.alice);
    assert.throws(() => store.getOrder(db, users.bruno, order.id), /not found/);
    assert.throws(() => store.getOrder(db, null, order.id), /log in/);
    assert.equal(
      store.getOrder(db, users["sam.support"], order.id).number,
      order.number,
    );
    assert.throws(
      () => store.advanceShipment(db, users.alice, order.id, "packed"),
      /permission/,
    );
    assert.throws(
      () => store.restock(db, users["sam.support"], "enamel-mug", 5),
      /permission/,
    );
    assert.equal(
      store.restock(db, users["maria.manager"], "brass-pencil-case", 5).stock,
      5,
    );
  },
);

test("shipment transitions, tracking number and cancellation before dispatch", () => {
  const { db, users } = seededStore();
  const alice = users.alice;
  const support = users["sam.support"];
  const place = (key) => {
    store.addToCart(db, { user: alice }, "wool-beanie", 1);
    return store.placeOrder(db, alice, {
      addressId: defaultAddress(db, alice),
      cardNumber: TEST_CARD,
      idempotencyKey: key,
    }).order;
  };
  const order = place("a");
  assert.throws(
    () => store.advanceShipment(db, support, order.id, "delivered"),
    /Cannot move a pending shipment/,
  );
  store.advanceShipment(db, support, order.id, "packed");
  const moving = store.advanceShipment(db, support, order.id, "in_transit");
  assert.match(moving.shipment.tracking_number, /^TRK\d{8}$/);
  assert.throws(
    () => store.cancelOrder(db, alice, order.id),
    /before dispatch/,
  );
  assert.deepEqual(
    moving.events.map((event) => event.status),
    ["pending", "packed", "in_transit"],
  );
  const other = place("b");
  const cancelled = store.cancelOrder(db, alice, other.id);
  assert.deepEqual(
    [cancelled.status, cancelled.shipment.status, cancelled.refunded_cents],
    ["cancelled", "cancelled", other.total_cents],
  );
  assert.equal(stockOf(db, "wool-beanie"), 17);
});

test("partial return: window, pro-rata refund minus restocking fee, approval restocks", () => {
  const { db, users } = seededStore();
  const alice = users.alice;
  const [{ id }] = store.listOrders(db, alice);
  const order = store.getOrder(db, alice, id);
  const mug = order.items.find((item) => item.name === "Enamel Mug");
  assert.throws(
    () =>
      store.requestReturn(
        db,
        alice,
        id,
        { lines: [{ itemId: mug.id, quantity: 1 }], reason: "Late" },
        new Date(Date.now() + 31 * 86_400_000),
      ),
    /window has closed/,
  );
  assert.throws(
    () =>
      store.requestReturn(db, alice, id, {
        lines: [{ itemId: mug.id, quantity: 3 }],
        reason: "Too many",
      }),
    (error) => /at most 2/.test(error.details[`item-${mug.id}`]),
  );
  assert.throws(
    () =>
      store.requestReturn(db, users.bruno, id, {
        lines: [{ itemId: mug.id, quantity: 1 }],
        reason: "x",
      }),
    /not found/,
  );
  const requested = store.requestReturn(db, alice, id, {
    lines: [{ itemId: mug.id, quantity: 1 }],
    reason: "Chipped",
  });
  const [request] = requested.returns;
  // 12.00 paid in full (no discount), minus the v2 policy's 10% restocking fee.
  assert.equal(request.refund_cents, 1080);
  assert.throws(
    () => store.decideReturn(db, users["sam.support"], request.id, true),
    /permission/,
  );
  const before = stockOf(db, "enamel-mug");
  store.decideReturn(db, users["maria.manager"], request.id, true);
  assert.equal(stockOf(db, "enamel-mug"), before + 1);
  assert.equal(store.getOrder(db, alice, id).refunded_cents, 1080);
  assert.throws(
    () => store.decideReturn(db, users["maria.manager"], request.id, false),
    /already been decided/,
  );
});

test("demo seed passwords follow the digits-only policy", () => {
  const { db } = seededStore();
  // A password from an older seed (letters) is refused before anything is written.
  assert.throws(
    () => seed(db, "test-password-1"),
    /Demo password: Use digits 0-9 only/,
  );
  assert.equal(
    store.authenticate(db, "alice@storefront.example", PASSWORD).name,
    "Alice",
  );
  const generated = seed(db).password;
  assert.match(generated, /^[0-9]{10}$/);
  assert.equal(
    store.authenticate(db, "alice@storefront.example", generated).name,
    "Alice",
  );
});

test("a return that repeats an order line cannot exceed what was bought", () => {
  const { db, users } = seededStore();
  const { id } = db
    .prepare("SELECT id FROM orders WHERE idempotency_key = 'seed-order-1'")
    .get();
  const [item] = store.getOrder(db, users.alice, id).items;
  const line = { itemId: item.id, quantity: item.quantity };
  const request = (lines) =>
    store.requestReturn(db, users.alice, id, { lines, reason: "Twice" });
  // A repeated form field arrives as an array of values.
  assert.throws(
    () => request([{ ...line, quantity: ["1", "1"] }]),
    (error) => error.status === 400,
  );
  request([line, { ...line, itemId: String(item.id) }]);
  const saved = db
    .prepare(
      `SELECT SUM(return_items.quantity) AS quantity, SUM(returns.refund_cents) AS refund
       FROM return_items JOIN returns ON returns.id = return_items.return_id
       WHERE order_item_id = ?`,
    )
    .get(item.id);
  assert.equal(saved.quantity, item.quantity);
  assert.ok(saved.refund <= item.unit_price_cents * item.quantity);
  assert.throws(
    () => request([line]),
    (error) => error.status === 400,
  );
});
