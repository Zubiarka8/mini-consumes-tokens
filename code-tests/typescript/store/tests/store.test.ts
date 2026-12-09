import { test } from "node:test";
import assert from "node:assert/strict";
import { Catalog } from "../src/catalog.ts";
import { Store, PaymentGateway } from "../src/orders.ts";

test("search, checkout, cancel and return", () => {
  const catalog = new Catalog();
  const store = new Store(catalog);
  assert.equal(catalog.search("BOOK")[0].id, "book");
  const first = store.checkout("book", 2);
  assert.equal(first.total, 24);
  assert.equal(catalog.find("book").stock, 1);
  assert.equal(store.revenue(), 24);
  store.cancel(first);
  assert.equal(catalog.find("book").stock, 3);
  assert.throws(() => store.cancel(first));
  const second = store.checkout("pen", 1);
  store.returnOrder(second);
  assert.equal(store.revenue(), 0);
  assert.equal(catalog.find("pen").stock, 5);
  assert.throws(() => store.checkout("book", 4));
  assert.throws(() => store.checkout("book", 0));
});

test("declined payment leaves stock unchanged", () => {
  class Declined extends PaymentGateway {
    charge() {
      return false;
    }
  }
  const catalog = new Catalog();
  assert.throws(() => new Store(catalog, new Declined()).checkout("book", 1));
  assert.equal(catalog.find("book").stock, 3);
});

test("declined refunds preserve the order and stock", () => {
  class DeclinedRefund extends PaymentGateway {
    refund() {
      return false;
    }
  }
  const catalog = new Catalog();
  const store = new Store(catalog, new DeclinedRefund());
  const order = store.checkout("book", 1);
  assert.throws(() => store.cancel(order), /Refund declined/);
  assert.throws(() => store.returnOrder(order), /Refund declined/);
  assert.equal(order.status, "paid");
  assert.equal(catalog.find("book").stock, 2);
  assert.equal(store.revenue(), 12);
});
