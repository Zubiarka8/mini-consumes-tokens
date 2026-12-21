import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { openDatabase, type Database } from "../src/lib/db.ts";
import { seedStore } from "../src/lib/seed.ts";
import {
  ForbiddenError,
  PaymentDeclinedError,
  ValidationError,
} from "../src/lib/errors.ts";
import { SimulatedGateway } from "../src/lib/payments.ts";
import { stockMovements } from "../src/lib/inventory.ts";
import { outbox } from "../src/lib/mail.ts";
import {
  addAddress,
  addToCart,
  advanceShipment,
  authenticate,
  cancelOrder,
  cartLines,
  decideReturn,
  galleryImage,
  joinPlan,
  listAddresses,
  listFavorites,
  listOrders,
  mergeGuestCart,
  orderFor,
  placeOrder,
  productBySlug,
  registerUser,
  requestReturn,
  restock,
  searchProducts,
  setDefaultAddress,
  setFavorite,
  validateCoupon,
  priceQuote,
  membershipPlan,
} from "../src/lib/store.ts";
import type { User } from "../src/lib/types.ts";

const PASSWORD = "local-demo-pass";
const NOW = new Date("2026-06-01T10:00:00.000Z");
let db: Database;
let gateway: SimulatedGateway;
const login = (email: string): User => authenticate(db, email, PASSWORD)!;
const product = (slug: string) => productBySlug(db, slug);
const owner = (user: User) => ({ userId: user.id, token: null });
const checkout = (
  user: User,
  key: string,
  card: string = "4242424242424242",
  couponCode: string = "",
) =>
  placeOrder(
    db,
    user,
    {
      addressId: listAddresses(db, user.id)[0].id,
      cardNumber: card,
      couponCode,
      idempotencyKey: key,
    },
    gateway,
    NOW,
  );

beforeEach(() => {
  db = openDatabase(":memory:");
  seedStore(db, PASSWORD, NOW);
  gateway = new SimulatedGateway();
});

test("seed is repeatable and matches the contract", () => {
  seedStore(db, PASSWORD, NOW);
  assert.equal(searchProducts(db, {}, 100).total, 12);
  assert.equal(product("brass-pencil-case").stock, 0);
  assert.ok(product("copper-saucepan").membersOnly);
  assert.equal(product("copper-saucepan").images[0].src, "/icon.svg");
  assert.equal(
    listOrders(db, login("alice@example.test").id)[0].status,
    "delivered",
  );
});

test("registration needs a unique valid email and login checks the password", () => {
  registerUser(db, "new@example.test", "Nora", "long-password");
  assert.throws(
    () => registerUser(db, "NEW@example.test", "Nora", "long-password"),
    /already registered/,
  );
  assert.throws(
    () => registerUser(db, "bad-email", "Nora", "long-password"),
    /valid email/,
  );
  assert.equal(authenticate(db, "new@example.test", "wrong-password"), null);
  assert.equal(
    authenticate(db, "new@example.test", "long-password")?.name,
    "Nora",
  );
});

test("a customer keeps exactly one default address", () => {
  const alice = login("alice@example.test");
  const office = addAddress(db, alice.id, {
    label: "Office",
    line1: "2 Test Road",
    city: "Bilbao",
    postalCode: "48002",
    country: "es",
  });
  setDefaultAddress(db, alice.id, office);
  const addresses = listAddresses(db, alice.id);
  assert.deepEqual(
    addresses
      .filter((address) => address.isDefault)
      .map((address) => address.id),
    [office],
  );
  assert.equal(addresses[0].country, "ES");
  assert.throws(
    () => setDefaultAddress(db, login("bruno@example.test").id, office),
    /not found/,
  );
});

test("catalog search, filters, sort, pagination and gallery fallback", () => {
  assert.deepEqual(
    searchProducts(db, { search: "kettle" }).items.map((item) => item.slug),
    ["pour-over-kettle"],
  );
  assert.deepEqual(
    searchProducts(db, {
      search: "stationery range",
      inStock: true,
      sort: "price_asc",
    }).items.map((item) => item.slug),
    ["dot-grid-notebook", "fountain-pen", "archival-ink-set"],
  );
  const page = searchProducts(
    db,
    { category: "outdoors", sort: "price_desc", page: 9 },
    3,
  );
  assert.deepEqual(
    [page.page, page.pages, page.items[0].slug],
    [2, 2, "trail-water-bottle"],
  );
  assert.equal(galleryImage(product("fountain-pen"), 7).index, 0);
  assert.equal(
    galleryImage(product("fountain-pen"), 1).image.src,
    "/photos/fountain-pen-2.jpg",
  );
});

test("favorites are stored per account", () => {
  const alice = login("alice@example.test");
  setFavorite(db, alice.id, product("wool-beanie").id, true);
  setFavorite(db, alice.id, product("wool-beanie").id, true);
  assert.deepEqual(
    listFavorites(db, alice.id).map((item) => item.slug),
    ["wool-beanie"],
  );
  assert.deepEqual(listFavorites(db, login("bruno@example.test").id), []);
  setFavorite(db, alice.id, product("wool-beanie").id, false);
  assert.deepEqual(listFavorites(db, alice.id), []);
});

test("cart enforces stock and members-only products", () => {
  const alice = login("alice@example.test");
  assert.throws(
    () => addToCart(db, owner(alice), product("brass-pencil-case").id),
    /out of stock/,
  );
  assert.throws(
    () => addToCart(db, owner(alice), product("compact-tent").id, 3),
    /Only 2 of Compact Tent/,
  );
  assert.throws(
    () => addToCart(db, owner(alice), product("copper-saucepan").id),
    ForbiddenError,
  );
  assert.equal(
    addToCart(
      db,
      owner(login("bruno@example.test")),
      product("copper-saucepan").id,
    ),
    1,
  );
});

test("guest cart merges into the account cart on login, capped at stock", () => {
  const alice = login("alice@example.test");
  addToCart(db, owner(alice), product("compact-tent").id, 1);
  const guest = { userId: null, token: "guest-token" };
  addToCart(db, guest, product("compact-tent").id, 2);
  addToCart(db, guest, product("enamel-mug").id, 1);
  mergeGuestCart(db, "guest-token", alice.id);
  assert.deepEqual(
    cartLines(db, owner(alice)).map((line) => [line.slug, line.quantity]),
    [
      ["enamel-mug", 1],
      ["compact-tent", 2],
    ],
  );
  assert.deepEqual(cartLines(db, guest), []);
});

test("each coupon rejection has its own message and quotes apply member pricing", () => {
  const alice = login("alice@example.test");
  const bruno = login("bruno@example.test");
  const plan = membershipPlan(db, bruno.id);
  assert.throws(
    () => validateCoupon(db, "NOPE", alice.id, 5000, null, NOW),
    /does not exist/,
  );
  assert.throws(
    () => validateCoupon(db, "EXPIRED5", alice.id, 5000, null, NOW),
    /has expired/,
  );
  assert.throws(
    () => validateCoupon(db, "BIG20", alice.id, 5000, null, NOW),
    /at least/,
  );
  assert.throws(
    () => validateCoupon(db, "PLUS15", alice.id, 5000, null, NOW),
    /members only/,
  );
  const coupon = validateCoupon(db, "plus15", bruno.id, 10000, plan, NOW);
  assert.deepEqual(priceQuote(10000, plan, coupon), {
    subtotalCents: 10000,
    memberDiscountCents: 1000,
    couponDiscountCents: 1350,
    shippingCents: 0,
    totalCents: 7650,
  });
  addToCart(db, owner(alice), product("enamel-mug").id);
  checkout(alice, "first", undefined, "WELCOME10");
  assert.throws(
    () => validateCoupon(db, "WELCOME10", alice.id, 5000, null, NOW),
    /already used/,
  );
});

test("checkout reserves stock, charges once and a retry returns the first order", () => {
  const alice = login("alice@example.test");
  addToCart(db, owner(alice), product("fountain-pen").id, 2);
  const first = checkout(alice, "key-1");
  const retry = checkout(alice, "key-1");
  assert.deepEqual(
    [first.created, retry.created, retry.order.id],
    [true, false, first.order.id],
  );
  assert.equal(first.order.totalCents, 2 * 2800 + 495);
  assert.equal(gateway.charges.length, 1);
  assert.equal(product("fountain-pen").stock, 10);
  assert.deepEqual(stockMovements(db, product("fountain-pen").id).at(-1), {
    delta: -2,
    reason: "sale",
    reference: `order ${first.order.id}`,
  });
  assert.deepEqual(cartLines(db, owner(alice)), []);
  assert.equal(
    outbox(db, alice.email).at(-1)?.subject,
    `Order #${first.order.id} confirmed`,
  );
});

test("a declined card rolls the whole checkout back", () => {
  const alice = login("alice@example.test");
  addToCart(db, owner(alice), product("fountain-pen").id, 1);
  assert.throws(
    () => checkout(alice, "key-2", "4000000000000002", "WELCOME10"),
    PaymentDeclinedError,
  );
  assert.equal(product("fountain-pen").stock, 12);
  assert.equal(cartLines(db, owner(alice)).length, 1);
  assert.equal(listOrders(db, alice.id).length, 1);
  assert.doesNotThrow(() =>
    validateCoupon(db, "WELCOME10", alice.id, 5000, null, NOW),
  );
});

test("customers cannot see other orders; support can", () => {
  const aliceOrder = listOrders(db, login("alice@example.test").id)[0];
  assert.throws(
    () => orderFor(db, login("bruno@example.test"), aliceOrder.id),
    ForbiddenError,
  );
  assert.equal(
    orderFor(db, login("sam.support@example.test"), aliceOrder.id).id,
    aliceOrder.id,
  );
});

test("shipments follow the state machine and cancellation releases stock and refunds", () => {
  const alice = login("alice@example.test");
  const sam = login("sam.support@example.test");
  addToCart(db, owner(alice), product("field-binoculars").id, 1);
  const { order } = checkout(alice, "key-3");
  assert.throws(
    () => advanceShipment(db, order.id, "delivered", sam),
    ValidationError,
  );
  assert.equal(advanceShipment(db, order.id, "packed", sam).status, "packed");
  const cancelled = cancelOrder(db, alice, order.id, gateway);
  assert.deepEqual(
    [
      cancelled.status,
      cancelled.refundedCents,
      product("field-binoculars").stock,
    ],
    ["cancelled", order.totalCents, 4],
  );
  assert.deepEqual(gateway.refunds, [
    { ref: order.paymentRef, amountCents: order.totalCents },
  ]);
  addToCart(db, owner(alice), product("field-binoculars").id, 1);
  const second = checkout(alice, "key-4").order;
  advanceShipment(db, second.id, "packed", sam);
  const transit = advanceShipment(db, second.id, "in_transit", sam);
  assert.equal(
    transit.trackingNumber,
    `TRK${String(second.id).padStart(8, "0")}`,
  );
  assert.throws(
    () => cancelOrder(db, alice, second.id, gateway),
    /before dispatch/,
  );
  assert.deepEqual(
    transit.events.map((event) => event.status),
    ["pending", "packed", "in_transit"],
  );
});

test("partial return refunds pro rata minus the fee and approval restocks", () => {
  const alice = login("alice@example.test");
  const order = listOrders(db, alice.id)[0];
  const mug = order.lines.find((line) => line.name === "Enamel Mug")!;
  const request = requestReturn(
    db,
    alice,
    order.id,
    new Map([[mug.id, 1]]),
    NOW,
  );
  assert.equal(request.refundCents, 1080);
  assert.throws(
    () => requestReturn(db, alice, order.id, new Map([[mug.id, 2]]), NOW),
    /at most 1/,
  );
  const before = product("enamel-mug").stock;
  assert.equal(decideReturn(db, request.id, true, gateway).status, "approved");
  assert.equal(product("enamel-mug").stock, before + 1);
  assert.equal(orderFor(db, alice, order.id).refundedCents, 1080);
  assert.throws(
    () => decideReturn(db, request.id, false, gateway),
    /already decided/,
  );
  const late = new Date(NOW.getTime() + 31 * 86_400_000);
  assert.throws(
    () => requestReturn(db, alice, order.id, new Map([[mug.id, 1]]), late),
    /window closed/,
  );
});

test("membership is paid through the gateway; restock logs a movement", () => {
  const alice = login("alice@example.test");
  assert.throws(
    () => joinPlan(db, alice, "plus", "4000000000000002", gateway),
    PaymentDeclinedError,
  );
  assert.equal(membershipPlan(db, alice.id), null);
  assert.equal(
    joinPlan(db, alice, "basic", "4242424242424242", gateway).code,
    "basic",
  );
  assert.equal(restock(db, product("brass-pencil-case").id, 5), 5);
  assert.throws(
    () => restock(db, product("brass-pencil-case").id, -1),
    /positive/,
  );
});
