import { test } from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import * as store from "../server/services.ts";
import { seed } from "../server/seed.ts";
import { createApp } from "../server/http.ts";

const PASSWORD = "seed-pass-123";

function seeded() {
  const db = store.openDatabase();
  seed(db, PASSWORD);
  const as = (name: string) =>
    store.authenticate(db, `${name}@storefront.example`, PASSWORD);
  return {
    db,
    alice: as("alice"),
    bruno: as("bruno"),
    sam: as("sam.support"),
    maria: as("maria.manager"),
  };
}

function checkout(
  db: store.Database,
  user: store.User,
  extra: Partial<store.CheckoutInput> = {},
  gateway = new store.SimulatedGateway(),
) {
  const address = store.listAddresses(db, user)[0];
  return store.placeOrder(
    db,
    user,
    {
      addressId: address.id,
      cardNumber: store.TEST_CARD,
      idempotencyKey: "k1",
      ...extra,
    },
    gateway,
  );
}

const stock = (db: store.Database, slug: string) =>
  store.getProduct(db, slug).stock;

test("seed builds the contract catalog and is repeatable", () => {
  const { db } = seeded();
  seed(db, PASSWORD);
  assert.equal(store.listCategories(db).length, 3);
  assert.equal(store.searchProducts(db, {}).total, 12);
  assert.equal(store.searchProducts(db, { inStock: true }).total, 11);
  assert.equal(
    store.listOrders(
      db,
      store.authenticate(db, "maria.manager@storefront.example", PASSWORD),
    ).length,
    1,
  );
  assert.match(
    store.getProduct(db, "fountain-pen").images[0].credit,
    /ElooKoN.*CC BY-SA 4\.0/,
  );
  assert.equal(
    store.getProduct(db, "copper-saucepan").images[0].path,
    store.PLACEHOLDER_IMAGE.path,
  );
});

test("catalog searches name and description, filters, sorts and paginates", () => {
  const { db } = seeded();
  assert.deepEqual(
    store.searchProducts(db, { q: "KETTLE" }).items.map((p) => p.slug),
    ["pour-over-kettle"],
  );
  assert.equal(store.searchProducts(db, { q: "kitchen range" }).total, 4);
  assert.deepEqual(
    store
      .searchProducts(db, { category: "outdoors", sort: "-price" })
      .items.map((p) => p.priceCents),
    [18900, 9500, 2200, 1600],
  );
  const last = store.searchProducts(db, { page: 99 });
  assert.deepEqual([last.page, last.pages, last.items.length], [2, 2, 6]);
  assert.throws(() => store.getProduct(db, "missing"), { status: 404 });
});

test("registration needs a unique valid email and login rejects wrong passwords", () => {
  const { db } = seeded();
  assert.throws(
    () => store.createUser(db, "ALICE@storefront.example", "Dup", "longenough"),
    { status: 409 },
  );
  assert.throws(() => store.createUser(db, "not-an-email", "X", "longenough"), {
    status: 400,
  });
  assert.throws(
    () => store.authenticate(db, "alice@storefront.example", "wrong"),
    { status: 401 },
  );
  const user = store.createUser(db, "new@example.test", "New", "longenough");
  const token = store.startSession(db, user);
  assert.equal(store.sessionUser(db, token)?.email, "new@example.test");
  store.endSession(db, token);
  assert.equal(store.sessionUser(db, token), null);
});

test("addresses keep exactly one default", () => {
  const { db, alice } = seeded();
  const input = {
    label: "Work",
    fullName: "Alice",
    line1: "2 Side St",
    city: "Bilbao",
    postalCode: "48002",
    country: "ES",
  };
  const saved = store.saveAddress(db, alice, { ...input, isDefault: true });
  assert.deepEqual(
    saved.map((a) => [a.label, a.is_default]),
    [
      ["Work", 1],
      ["Home", 0],
    ],
  );
  assert.throws(() => store.saveAddress(db, alice, { ...input, city: "" }), {
    status: 400,
  });
});

test("favorites are stored per account", () => {
  const { db, alice, bruno } = seeded();
  store.setFavorite(db, alice, "wool-beanie", true);
  store.setFavorite(db, alice, "wool-beanie", true);
  assert.deepEqual(
    store.listFavorites(db, alice).map((p) => p.slug),
    ["wool-beanie"],
  );
  assert.equal(store.getProduct(db, "wool-beanie", alice).favorite, true);
  assert.deepEqual(store.listFavorites(db, bruno), []);
  store.setFavorite(db, alice, "wool-beanie", false);
  assert.deepEqual(store.listFavorites(db, alice), []);
});

test(
  "cart enforces stock and members-only, and the guest cart merges on login capped at " +
    "stock",
  () => {
    const { db, alice, bruno } = seeded();
    const guest: store.CartOwner = { user: null };
    store.setQuantity(db, guest, "compact-tent", 2, true);
    assert.throws(() => store.setQuantity(db, guest, "compact-tent", 1, true), {
      status: 409,
      message: /Only 2/,
    });
    assert.throws(
      () => store.setQuantity(db, guest, "brass-pencil-case", 1, true),
      { message: /out of stock/ },
    );
    assert.throws(
      () => store.setQuantity(db, { user: alice }, "copper-saucepan", 1, true),
      { status: 403 },
    );
    assert.equal(
      store.setQuantity(db, { user: bruno }, "copper-saucepan", 1, true).count,
      1,
    );
    store.setQuantity(db, { user: alice }, "compact-tent", 1, true);
    store.mergeGuestCart(db, guest.token, alice);
    assert.deepEqual(
      store
        .viewCart(db, { user: alice })
        .lines.map((l) => [l.slug, l.quantity]),
      [["compact-tent", 2]],
    );
    assert.equal(store.viewCart(db, guest).count, 0);
    store.setQuantity(db, { user: alice }, "compact-tent", 0);
    assert.equal(store.viewCart(db, { user: alice }).count, 0);
  },
);

test("coupons reject each failure with its own message and members get their discount", () => {
  const { db, alice, bruno } = seeded();
  const reject = (
    code: string,
    user: store.User,
    subtotal: number,
    message: RegExp,
  ) =>
    assert.throws(() => store.priceCart(db, user, subtotal, code), { message });
  reject("NOPE", alice, 5000, /does not exist/);
  reject("EXPIRED5", alice, 5000, /expired/);
  reject("BIG20", alice, 9999, /at least 100\.00/);
  reject("PLUS15", alice, 5000, /members only/);
  assert.deepEqual(store.priceCart(db, alice, 4000, "welcome10"), {
    subtotalCents: 4000,
    memberDiscountCents: 0,
    couponDiscountCents: 400,
    discountCents: 400,
    shippingCents: 495,
    totalCents: 4095,
    couponCode: "WELCOME10",
  });
  const plus = store.priceCart(db, bruno, 4000, "PLUS15");
  assert.deepEqual(
    [
      plus.memberDiscountCents,
      plus.couponDiscountCents,
      plus.shippingCents,
      plus.totalCents,
    ],
    [400, 540, 0, 3060],
  );
});

test(
  "checkout reserves stock, charges once per key, records the coupon and mails after " +
    "commit",
  () => {
    const { db, alice } = seeded();
    const gateway = new store.SimulatedGateway();
    store.setQuantity(db, { user: alice }, "field-binoculars", 2);
    const first = checkout(db, alice, { couponCode: "WELCOME10" }, gateway);
    const retry = checkout(db, alice, { couponCode: "WELCOME10" }, gateway);
    assert.equal(first.created, true);
    assert.equal(retry.created, false);
    assert.equal(retry.order.number, first.order.number);
    assert.equal(gateway.charges, 1);
    assert.equal(first.order.total_cents, 17100);
    assert.equal(stock(db, "field-binoculars"), 2);
    assert.deepEqual(
      store
        .stockMovements(db, "field-binoculars")
        .map((m) => [m.delta, m.reason]),
      [[-2, "sale"]],
    );
    assert.equal(
      store.outbox(db).at(-1)?.subject,
      `Order ${first.order.number} confirmed`,
    );
    store.setQuantity(db, { user: alice }, "enamel-mug", 1);
    assert.throws(
      () =>
        checkout(db, alice, { couponCode: "WELCOME10", idempotencyKey: "k2" }),
      { message: /already used/ },
    );
  },
);

test("a declined card rolls the whole checkout back", () => {
  const { db, alice } = seeded();
  store.setQuantity(db, { user: alice }, "compact-tent", 2);
  const mails = store.outbox(db).length;
  assert.throws(
    () => checkout(db, alice, { cardNumber: store.DECLINED_CARD }),
    { status: 402 },
  );
  assert.equal(stock(db, "compact-tent"), 2);
  assert.equal(store.viewCart(db, { user: alice }).count, 2);
  assert.equal(store.listOrders(db, alice).length, 1);
  assert.equal(store.outbox(db).length, mails);
});

test(
  "shipments follow pending, packed, in transit, delivered; cancellation only before " +
    "dispatch",
  () => {
    const { db, alice, sam } = seeded();
    store.setQuantity(db, { user: alice }, "wool-beanie", 3);
    const { order } = checkout(db, alice);
    assert.throws(
      () => store.advanceShipment(db, sam, order.number, "delivered"),
      { status: 409 },
    );
    store.advanceShipment(db, sam, order.number, "packed");
    const moving = store.advanceShipment(db, sam, order.number, "in_transit");
    assert.equal(
      moving.tracking_number,
      `TRK${String(moving.id).padStart(8, "0")}`,
    );
    assert.throws(() => store.cancelOrder(db, alice, order.number), {
      status: 409,
      message: /before dispatch/,
    });
    assert.deepEqual(
      store
        .advanceShipment(db, sam, order.number, "delivered")
        .events.map((e: { status: string }) => e.status),
      ["pending", "packed", "in_transit", "delivered"],
    );

    store.setQuantity(db, { user: alice }, "wool-beanie", 2);
    const second = checkout(db, alice, { idempotencyKey: "k2" }).order;
    const cancelled = store.cancelOrder(db, alice, second.number);
    assert.deepEqual(
      [cancelled.status, cancelled.shipment_status, cancelled.refunded_cents],
      ["cancelled", "cancelled", second.total_cents],
    );
    assert.equal(stock(db, "wool-beanie"), 15);
  },
);

test("partial returns refund pro rata minus the restocking fee and approval restocks", () => {
  const { db, alice, bruno } = seeded();
  const [order] = store.listOrders(db, alice);
  const detail = store.getOrder(db, alice, order.number);
  const [notebook] = detail.lines;
  assert.throws(
    () =>
      store.requestReturn(
        db,
        alice,
        order.number,
        { [notebook.id]: 3 },
        "Too many",
      ),
    { message: /at most 2/ },
  );
  assert.throws(
    () =>
      store.requestReturn(db, alice, order.number, { [notebook.id]: 1 }, " "),
    { message: /why/ },
  );
  assert.throws(
    () =>
      store.requestReturn(db, bruno, order.number, { [notebook.id]: 1 }, "x"),
    { status: 403 },
  );
  const late = new Date(Date.parse(detail.returnDeadline) + 1000);
  assert.throws(
    () =>
      store.requestReturn(
        db,
        alice,
        order.number,
        { [notebook.id]: 1 },
        "Late",
        late,
      ),
    { message: /policy v2/ },
  );
  const request = store.requestReturn(
    db,
    alice,
    order.number,
    { [notebook.id]: 1 },
    "Changed my mind",
  );
  const before = stock(db, "dot-grid-notebook");
  const refunded = store.decideReturn(db, request.id, true);
  assert.equal(refunded.refund_cents, 495);
  assert.equal(stock(db, "dot-grid-notebook"), before + 1);
  assert.throws(() => store.decideReturn(db, request.id, true), {
    status: 409,
  });
  assert.equal(
    store.getOrder(db, alice, order.number).lines[0].returned_quantity,
    1,
  );
  assert.equal(
    store.refundAmount(
      {
        subtotal_cents: 1000,
        discount_cents: 0,
        total_cents: 1000,
        refunded_cents: 950,
      },
      [[{ unit_price_cents: 1000 }, 1]],
      0,
    ),
    50,
  );
});

test("HTTP layer enforces login, roles, ownership and JSON errors", async () => {
  const { db } = seeded();
  const server = createApp(db).listen(0);
  const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const call = async (
    path: string,
    init: RequestInit & { cookie?: string } = {},
  ) => {
    const res = await fetch(base + path, {
      ...init,
      headers: {
        "content-type": "application/json",
        cookie: init.cookie ?? "",
      },
    });
    return {
      status: res.status,
      body: await res.json(),
      cookie: res.headers
        .getSetCookie()
        .map((c) => c.split(";")[0])
        .join("; "),
    };
  };
  const login = async (email: string, cookie = "") =>
    (
      await call("/api/login", {
        method: "POST",
        body: JSON.stringify({ email, password: PASSWORD }),
        cookie,
      })
    ).cookie;
  try {
    assert.equal((await call("/api/favorites")).status, 401);
    assert.equal(
      (await call("/api/login", { method: "POST", body: "{bad" })).status,
      400,
    );
    const guest = await call("/api/cart/enamel-mug", {
      method: "POST",
      body: '{"quantity":2}',
    });
    assert.equal(guest.body.count, 2);
    const alice = await login("alice@storefront.example", guest.cookie);
    assert.equal(
      (await call("/api/session", { cookie: alice })).body.cartCount,
      2,
    );
    const bruno = await login("bruno@storefront.example");
    const [order] = (await call("/api/orders", { cookie: alice })).body;
    assert.equal(
      (await call(`/api/orders/${order.number}`, { cookie: bruno })).status,
      403,
    );
    assert.equal(
      (await call("/api/admin/returns", { cookie: alice })).status,
      403,
    );
    const sam = await login("sam.support@storefront.example");
    assert.equal(
      (await call(`/api/orders/${order.number}`, { cookie: sam })).status,
      200,
    );
    assert.equal(
      (
        await call("/api/admin/products/enamel-mug/restock", {
          method: "POST",
          body: '{"quantity":5}',
          cookie: sam,
        })
      ).status,
      403,
    );
    const maria = await login("maria.manager@storefront.example");
    assert.deepEqual(
      (
        await call("/api/admin/products/enamel-mug/restock", {
          method: "POST",
          body: '{"quantity":5}',
          cookie: maria,
        })
      ).body,
      { stock: 33 },
    );
    assert.equal((await call("/api/nowhere")).status, 404);
  } finally {
    server.close();
  }
});
