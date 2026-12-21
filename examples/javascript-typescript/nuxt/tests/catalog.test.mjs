import { test } from "node:test";
import assert from "node:assert/strict";
import { openDatabase } from "../server/lib/db.ts";
import { seedStore } from "../server/lib/seed.ts";
import {
  favoriteIds,
  findProduct,
  listProducts,
  addFavorite,
  removeFavorite,
} from "../server/lib/catalog.ts";
import { formatPrice } from "../app/composables/usePrice.ts";

const db = openDatabase();
seedStore(db, "00123456");

test("lists, searches, filters, sorts and paginates the seeded catalog", () => {
  const first = listProducts(db);
  assert.deepEqual([first.total, first.pages, first.items.length], [12, 2, 6]);
  assert.deepEqual(
    listProducts(db, { q: "pen" }).items.map((item) => item.slug),
    ["brass-pencil-case", "fountain-pen"],
  );
  assert.deepEqual(listProducts(db, { q: "kitchen range" }).total, 4);
  assert.deepEqual(
    listProducts(db, { category: "outdoors", inStock: true }).items.map(
      (item) => item.slug,
    ),
    ["compact-tent", "field-binoculars", "trail-water-bottle"],
  );
  assert.equal(
    listProducts(db, { sort: "price_desc" }).items[0].slug,
    "compact-tent",
  );
  assert.equal(listProducts(db, { page: 9 }).page, 2);
  assert.equal(listProducts(db, {}, 5).pages, 3);
});

test("product details carry credited photos, or none for the placeholder", () => {
  const pen = findProduct(db, "fountain-pen");
  assert.equal(pen.images.length, 2);
  assert.deepEqual(
    { ...pen.images[0] },
    {
      path: "/photos/fountain-pen-1.jpg",
      alt_text: "Two-tone fountain pen nib",
      credit: "ElooKoN, CC BY-SA 4.0",
    },
  );
  assert.equal(findProduct(db, "linen-tea-towel").image, null);
  assert.equal(findProduct(db, "missing"), null);
});

test("favorites are stored per account", () => {
  addFavorite(db, 1, 2);
  addFavorite(db, 1, 2);
  assert.deepEqual(favoriteIds(db, 1), [2]);
  assert.deepEqual(favoriteIds(db, 2), []);
  removeFavorite(db, 1, 2);
  assert.deepEqual(favoriteIds(db, 1), []);
});

test("formats cents with two decimals", () => {
  assert.equal(formatPrice(450), "4.50 EUR");
});
