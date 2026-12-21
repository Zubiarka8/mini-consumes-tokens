import { test } from "node:test";
import assert from "node:assert/strict";
import { openDb, all, one } from "../lib/db.ts";
import { seed, SEED_CARD } from "../lib/seed.ts";
import { login, register, userById } from "../lib/auth.ts";
import {
  addAddress,
  joinMembership,
  listAddresses,
  setDefaultAddress,
} from "../lib/account.ts";
import {
  addToCart,
  cartForToken,
  cartForUser,
  cartLines,
  mergeGuestCart,
} from "../lib/cart.ts";
import { findProduct, listFavorites, toggleFavorite } from "../lib/catalog.ts";
import {
  advanceShipment,
  canViewOrder,
  cancelOrder,
  checkout,
  decideReturn,
  getOrder,
  requestReturn,
} from "../lib/orders.ts";
import {
  activatePolicy,
  createCoupon,
  createPolicy,
  restock,
} from "../lib/admin.ts";
import { outbox } from "../lib/mail.ts";
import {
  CouponError,
  PaymentDeclined,
  StockError,
  TransitionError,
  ValidationError,
  StoreError,
} from "../lib/errors.ts";

const NOW = new Date("2026-12-10T12:00:00Z");
const DECLINED = "4000 0000 0000 0002";

function shop() {
  const db = openDb(":memory:");
  seed(db, "seed-password", NOW);
  return db;
}
const id = (db, slug) => findProduct(slug, db).id;
const stock = (db, slug) => findProduct(slug, db).stock;
const payments = (db, kind) =>
  all(
    db,
    "SELECT amount_cents FROM payments WHERE kind = ? ORDER BY id",
    kind,
  ).map((p) => p.amount_cents);
function newCustomer(db, email = "new@shop.test") {
  const user = register(db, {
    email,
    name: "New Customer",
    password: "long-password",
  });
  const addressId = addAddress(db, user.id, {
    label: "Home",
    line1: "1 Main St",
    city: "Sligo",
    postal_code: "F91 1AA",
  });
  return { user, addressId, cart: cartForUser(db, user.id) };
}

test("error classes share one base so pages can show their message", () => {
  for (const Kind of [
    CouponError,
    PaymentDeclined,
    StockError,
    TransitionError,
    ValidationError,
  ])
    assert.ok(new Kind("x") instanceof StoreError);
});

test("registration requires a unique valid email and login checks the password", () => {
  const db = shop();
  assert.throws(
    () =>
      register(db, {
        email: "CUSTOMER@shop.test",
        name: "X",
        password: "long-password",
      }),
    /already exists/,
  );
  assert.throws(
    () => register(db, { email: "nope", name: "X", password: "long-password" }),
    /valid email/,
  );
  assert.throws(
    () => register(db, { email: "a@b.test", name: "X", password: "short" }),
    /at least 8/,
  );
  assert.throws(
    () => login(db, "customer@shop.test", "wrong-password"),
    /incorrect/,
  );
  assert.equal(
    login(db, "Customer@Shop.test", "seed-password").user.role,
    "customer",
  );
});

test("addresses always keep exactly one default", () => {
  const db = shop();
  const { user, addressId } = newCustomer(db);
  const second = addAddress(db, user.id, {
    label: "Work",
    line1: "2 Dock Rd",
    city: "Sligo",
    postal_code: "F91 2BB",
  });
  assert.deepEqual(
    listAddresses(db, user.id).map((a) => [a.id, a.is_default]),
    [
      [addressId, 1],
      [second, 0],
    ],
  );
  setDefaultAddress(db, user.id, second);
  assert.deepEqual(
    listAddresses(db, user.id)
      .filter((a) => a.is_default)
      .map((a) => a.id),
    [second],
  );
  assert.throws(() => setDefaultAddress(db, 2, second), /not found/);
});

test("favorites are stored per account", () => {
  const db = shop();
  assert.equal(toggleFavorite(db, 1, id(db, "enamel-mug")), true);
  assert.deepEqual(
    listFavorites(db, 1).map((p) => p.slug),
    ["enamel-mug"],
  );
  assert.deepEqual(listFavorites(db, 2), []);
  assert.equal(toggleFavorite(db, 1, id(db, "enamel-mug")), false);
  assert.deepEqual(listFavorites(db, 1), []);
});

test("cart enforces stock and members-only rules", () => {
  const db = shop();
  const { cart } = newCustomer(db);
  assert.equal(
    addToCart(db, cart, id(db, "compact-tent"), 2),
    "Added 2 × Compact tent to your cart.",
  );
  assert.throws(
    () => addToCart(db, cart, id(db, "compact-tent"), 4),
    /Only 5 of Compact tent/,
  );
  assert.throws(
    () => addToCart(db, cart, id(db, "archival-ink-set")),
    /out of stock/,
  );
  assert.throws(
    () => addToCart(db, cart, id(db, "field-binoculars")),
    /members only/,
  );
  assert.match(
    addToCart(db, cart, id(db, "field-binoculars"), 1, true),
    /Added/,
  );
});

test("guest cart merges into the account cart on login, capped at stock", () => {
  const db = shop();
  const { user, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "compact-tent"), 3);
  const guest = cartForToken(db, "guest-token", true);
  addToCart(db, guest, id(db, "compact-tent"), 4);
  addToCart(db, guest, id(db, "enamel-mug"), 1);
  assert.equal(mergeGuestCart(db, "guest-token", user.id), cart);
  assert.deepEqual(
    cartLines(db, cart).map((l) => [l.slug, l.quantity]),
    [
      ["compact-tent", 5],
      ["enamel-mug", 1],
    ],
  );
  assert.equal(cartForToken(db, "guest-token"), null);
});

test("each coupon rejection has its own message", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "enamel-mug"), 1);
  const attempt = (couponCode, key = couponCode) =>
    checkout(db, {
      userId: user.id,
      addressId,
      couponCode,
      cardNumber: SEED_CARD,
      idempotencyKey: key,
      now: NOW,
    });
  assert.throws(() => attempt("NOPE"), /Coupon NOPE does not exist/);
  assert.throws(() => attempt("SPRING20"), /SPRING20 has expired/);
  assert.throws(() => attempt("SAVE5"), /needs a subtotal of at least €40.00/);
  assert.throws(() => attempt("MEMBERS15"), /MEMBERS15 is for members only/);
  createCoupon(db, {
    code: "ONCE",
    kind: "fixed",
    value: 100,
    minSubtotalCents: 0,
    membersOnly: false,
    usageLimit: 1,
    endsAt: null,
  });
  one(db, "SELECT 1"); // keep the connection warm for the following inserts
  db.prepare("UPDATE coupons SET active = 0 WHERE code = 'WELCOME10'").run();
  assert.throws(() => attempt("WELCOME10"), /no longer active/);
  db.prepare("UPDATE coupons SET active = 1 WHERE code = 'WELCOME10'").run();
  attempt("WELCOME10", "k1");
  addToCart(db, cart, id(db, "enamel-mug"), 1);
  assert.throws(
    () => attempt("WELCOME10", "k2"),
    /already used coupon WELCOME10/,
  );
  attempt("ONCE", "k3");
  const other = newCustomer(db, "other@shop.test");
  addToCart(db, other.cart, id(db, "enamel-mug"), 1);
  assert.throws(
    () =>
      checkout(db, {
        userId: other.user.id,
        addressId: other.addressId,
        couponCode: "ONCE",
        cardNumber: SEED_CARD,
        idempotencyKey: "k4",
        now: NOW,
      }),
    /usage limit/,
  );
});

test("checkout reserves stock, charges once and a retry returns the first order", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "pour-over-kettle"), 2);
  const before = payments(db, "charge").length;
  const input = {
    userId: user.id,
    addressId,
    couponCode: "welcome10",
    cardNumber: SEED_CARD,
    idempotencyKey: "form-1",
    now: NOW,
  };
  const first = checkout(db, input);
  const again = checkout(db, input);
  assert.deepEqual(
    [first.replay, again.replay, again.orderId],
    [false, true, first.orderId],
  );
  assert.equal(payments(db, "charge").length, before + 1);
  const order = getOrder(db, first.orderId);
  assert.deepEqual(
    [
      order.subtotal_cents,
      order.discount_cents,
      order.shipping_cents,
      order.total_cents,
    ],
    [10800, 1080, 0, 9720],
  );
  assert.equal(stock(db, "pour-over-kettle"), 8);
  assert.deepEqual(cartLines(db, cart), []);
  assert.deepEqual(
    outbox(db).map((m) => [m.to_email, m.subject]),
    [["new@shop.test", `Order ${order.number} confirmed`]],
  );
  assert.ok(!canViewOrder({ id: 1, role: "customer" }, order));
  assert.ok(
    canViewOrder({ id: 3, role: "support" }, order) &&
      canViewOrder(user, order),
  );
});

test("a declined payment rolls the whole checkout back", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "enamel-mug"), 3);
  assert.throws(
    () =>
      checkout(db, {
        userId: user.id,
        addressId,
        couponCode: "WELCOME10",
        cardNumber: DECLINED,
        idempotencyKey: "f",
        now: NOW,
      }),
    PaymentDeclined,
  );
  assert.equal(stock(db, "enamel-mug"), 49);
  assert.equal(cartLines(db, cart).length, 1);
  assert.equal(
    one(db, "SELECT COUNT(*) AS n FROM orders WHERE user_id = ?", user.id).n,
    0,
  );
  assert.equal(
    one(
      db,
      "SELECT COUNT(*) AS n FROM coupon_redemptions WHERE user_id = ?",
      user.id,
    ).n,
    0,
  );
  assert.ok(
    checkout(db, {
      userId: user.id,
      addressId,
      cardNumber: SEED_CARD,
      idempotencyKey: "f",
      now: NOW,
    }).orderId,
  );
});

test("membership discounts, free shipping and members-only products", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  assert.throws(
    () => joinMembership(db, user.id, "plus", DECLINED, NOW),
    PaymentDeclined,
  );
  assert.equal(userById(db, user.id).plan_id, null);
  joinMembership(db, user.id, "plus", SEED_CARD, NOW);
  addToCart(db, cart, id(db, "field-binoculars"), 1, true);
  const { orderId } = checkout(db, {
    userId: user.id,
    addressId,
    couponCode: "MEMBERS15",
    cardNumber: SEED_CARD,
    idempotencyKey: "m",
    now: NOW,
  });
  const order = getOrder(db, orderId);
  // 10% member discount, then 15% coupon on the rest, no shipping.
  assert.deepEqual(
    [order.discount_cents, order.shipping_cents, order.total_cents],
    [1290 + 1742, 0, 9868],
  );
});

test("every stock change is a movement and stock never goes negative", () => {
  const db = shop();
  restock(db, id(db, "archival-ink-set"), 5);
  assert.throws(
    () => restock(db, id(db, "archival-ink-set"), 0),
    /between 1 and 1000/,
  );
  assert.throws(
    () =>
      db
        .prepare("UPDATE products SET stock = -1 WHERE slug = 'enamel-mug'")
        .run(),
    /CHECK constraint/,
  );
  const reasons = all(
    db,
    "SELECT reason, SUM(delta) AS total FROM stock_movements GROUP BY reason ORDER BY reason",
  );
  assert.deepEqual(
    reasons.map((r) => [r.reason, r.total]),
    [
      ["restock", 5],
      ["sale", -3],
    ],
  );
});

test("shipments move forward only, record events and get a tracking number in transit", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "wool-beanie"), 2);
  const { orderId } = checkout(db, {
    userId: user.id,
    addressId,
    cardNumber: SEED_CARD,
    idempotencyKey: "s",
    now: NOW,
  });
  assert.throws(
    () => advanceShipment(db, orderId, "delivered"),
    /from Pending to Delivered/,
  );
  advanceShipment(db, orderId, "packed");
  advanceShipment(db, orderId, "in_transit");
  assert.throws(() => cancelOrder(db, orderId), /not been dispatched/);
  advanceShipment(db, orderId, "delivered");
  const order = getOrder(db, orderId);
  assert.equal(order.tracking_number, `TRK${String(orderId).padStart(9, "0")}`);
  assert.deepEqual(
    order.events.map((e) => e.status),
    ["pending", "packed", "in_transit", "delivered"],
  );
});

test("cancellation before dispatch releases stock and refunds in full", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "wool-beanie"), 2);
  const { orderId } = checkout(db, {
    userId: user.id,
    addressId,
    cardNumber: SEED_CARD,
    idempotencyKey: "c",
    now: NOW,
  });
  advanceShipment(db, orderId, "packed");
  cancelOrder(db, orderId);
  const order = getOrder(db, orderId);
  assert.deepEqual(
    [order.status, order.refunded_cents],
    ["cancelled", order.total_cents],
  );
  assert.equal(stock(db, "wool-beanie"), 30);
  assert.deepEqual(payments(db, "refund"), [5799]);
});

test("partial returns use the order policy, pro rata minus fee, restock on approval", () => {
  const db = shop();
  // seeded: 2 notebooks + 1 mug, delivered two days ago under policy v2
  const order = getOrder(db, 1);
  createPolicy(db, 7, 50); // a later policy must not affect the earlier order
  const notebook = order.lines.find((l) => l.name === "Dot grid notebook");
  assert.throws(
    () => requestReturn(db, 1, new Map([[notebook.id, 3]]), NOW),
    /at most 2/,
  );
  assert.throws(() => requestReturn(db, 1, new Map(), NOW), /at least one/);
  const returnId = requestReturn(db, 1, new Map([[notebook.id, 1]]), NOW);
  const request = getOrder(db, 1).returns[0];
  // one notebook paid in full, minus the 5% fee of policy v2
  assert.equal(request.refund_cents, 1450 - 73);
  decideReturn(db, returnId, true);
  assert.throws(() => decideReturn(db, returnId, false), /already decided/);
  assert.equal(stock(db, "dot-grid-notebook"), 39);
  assert.equal(getOrder(db, 1).refunded_cents, 1377);
  assert.equal(
    getOrder(db, 1).lines.find((l) => l.id === notebook.id).returnable,
    1,
  );
  const late = new Date(NOW.getTime() + 40 * 86_400_000);
  assert.throws(
    () => requestReturn(db, 1, new Map([[notebook.id, 1]]), late),
    /30-day return window of policy v2 has closed/,
  );
});

test("returns open only after delivery and policies keep a single active version", () => {
  const db = shop();
  const { user, addressId, cart } = newCustomer(db);
  addToCart(db, cart, id(db, "enamel-mug"), 1);
  const { orderId } = checkout(db, {
    userId: user.id,
    addressId,
    cardNumber: SEED_CARD,
    idempotencyKey: "r",
    now: NOW,
  });
  assert.throws(
    () =>
      requestReturn(
        db,
        orderId,
        new Map([[getOrder(db, orderId).lines[0].id, 1]]),
        NOW,
      ),
    /only after delivery/,
  );
  activatePolicy(db, 1);
  assert.deepEqual(
    all(db, "SELECT version FROM return_policies WHERE active = 1").map(
      (p) => p.version,
    ),
    [1],
  );
  assert.throws(() => createPolicy(db, 0, 5), /1 to 365/);
});
