import { test } from "node:test";
import assert from "node:assert/strict";
import { openDb } from "../lib/db.ts";
import { seed } from "../lib/seed.ts";
import {
  coverImage,
  findProduct,
  listProducts,
  searchProducts,
} from "../lib/products.ts";

const db = openDb(":memory:");
seed(db, "seed-password", new Date("2026-12-10T12:00:00Z"));

test("catalogue resolves product slugs and missing products", () => {
  assert.equal(findProduct("dot-grid-notebook", db).name, "Dot grid notebook");
  assert.equal(findProduct("unknown", db), undefined);
  assert.equal(listProducts(db).length, 12);
});

test("search covers name and description, filters, sort and pagination", () => {
  assert.deepEqual(
    searchProducts({ q: "merino" }, db).items.map((p) => p.slug),
    ["wool-beanie"],
  );
  assert.equal(searchProducts({ category: "kitchen" }, db).total, 4);
  assert.ok(
    searchProducts({ inStock: true }, db).items.every((p) => p.stock > 0),
  );
  assert.equal(searchProducts({ inStock: true }, db).total, 11);
  assert.equal(
    searchProducts({ sort: "price-desc" }, db).items[0].slug,
    "compact-tent",
  );
  const last = searchProducts({ page: 99 }, db);
  assert.deepEqual([last.page, last.pages, last.items.length], [2, 2, 6]);
  assert.equal(searchProducts({ q: "%" }, db).total, 0);
});

test("photos keep alt text and products without photos use the placeholder", () => {
  assert.deepEqual(
    { ...coverImage(findProduct("fountain-pen", db)) },
    {
      file: "/photos/fountain-pen-1.jpg",
      alt: "Fountain pen: Fountain pen nib",
    },
  );
  assert.deepEqual(coverImage(findProduct("copper-saucepan", db)), {
    file: "/icon.svg",
    alt: "Copper saucepan (no photo yet)",
  });
});
