import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

// Indexes a temporary copy so dependencies, build output, photos and the SQLite
// file never enter the index
// and no index is written inside the repository.
const project = fileURLToPath(new URL(".", import.meta.url));
const SKIP = new Set([
  "node_modules",
  ".next",
  "data",
  "public",
  ".mct-index",
  "next-env.d.ts",
]);
const copy = mkdtempSync(join(tmpdir(), "mct-nextjs-"));
cpSync(project, copy, {
  recursive: true,
  filter: (source) =>
    !relative(project, source)
      .split(sep)
      .some((part) => SKIP.has(part) || part.endsWith(".tsbuildinfo")),
});
const cli =
  process.env.MCT_CLI ||
  fileURLToPath(new URL("../../../target/debug/mct-cli", import.meta.url));
const run = (...args) =>
  execFileSync(cli, ["--root", copy, ...args], { encoding: "utf8" });
run("init");
const call = (tool, args) =>
  run("call", "--tool", tool, "--args", JSON.stringify(args));
const has = (output, ...rows) =>
  rows.forEach((row) =>
    assert.ok(output.includes(row), `Expected row:\n${row}\nin:\n${output}`),
  );
test.after(() => rmSync(copy, { recursive: true, force: true }));

test("only project sources are indexed", () => {
  const files = call("get_file_tree", {});
  for (const excluded of [
    "node_modules",
    ".next",
    "store.db",
    "fountain-pen-1.jpg",
  ])
    assert.ok(!files.includes(excluded), `${excluded} was indexed`);
});

test("app router entry points and the catalog page component import stay resolved", () => {
  has(
    call("find_dead_code", { path: "app" }),
    "possible entry point (next.js, app-router-file-convention)",
    "function,GET,app/api/products/route.ts,3,13,",
  );
  has(
    call("get_dependency_graph", { module: "app/products/page.tsx" }),
    "app/products/page.tsx,components/ProductCard.tsx,1",
  );
});

test("function and method definitions keep location, signature and return annotation", () => {
  has(
    call("find_symbol", { name: "formatPrice" }),
    `lib/money.ts,4,8,javascript_typescript,function,formatPrice,,,` +
      `"function formatPrice(cents: number,` +
      ` locale: string = \\"en-IE\\"): string"`,
  );
  has(
    call("find_symbol", { name: "rejection" }),
    "lib/pricing.ts,47,3,javascript_typescript,method,rejection,CouponRule," +
      ',"rejection(subtotalCents: number, usage: CouponUsage): string | null"',
  );
  has(
    call("find_symbol", { name: "CouponRule" }),
    "lib/pricing.ts,41,8,javascript_typescript,class,CouponRule,,,class CouponRule",
  );
});

test("a module global and the parameter that shadows it are separate symbols", () => {
  has(
    call("find_symbol", { name: "locale" }),
    "lib/money.ts,1,14,javascript_typescript,constant,locale,,,const locale",
    "lib/money.ts,4,44,javascript_typescript,variable,locale,formatPrice,,",
  );
});

test("calls resolve across files", () => {
  has(
    call("find_callers", { function: "moveStock" }),
    "lib/admin.ts,39,25,javascript_typescript,restock,calls,moveStock,1," +
      "resolved,declared,1,lib/inventory.ts:6",
    "lib/orders.ts,223,7,javascript_typescript,checkout,calls,moveStock,1," +
      "resolved,declared,1,lib/inventory.ts:6",
    "lib/orders.ts,350,7,javascript_typescript,cancelOrder,calls,moveStock," +
      "1,resolved,declared,1,lib/inventory.ts:6",
    "lib/orders.ts,533,9,javascript_typescript,decideReturn,calls," +
      "moveStock,1,resolved,declared,1,lib/inventory.ts:6",
  );
  const calls = call("find_calls", { function: "checkout" });
  has(
    calls,
    "lib/orders.ts,172,18,javascript_typescript,checkout,calls,CouponRule," +
      "1,resolved,declared,1,lib/pricing.ts:41",
    "lib/orders.ts,191,19,javascript_typescript,checkout,calls,quote,1," +
      "resolved,declared,1,lib/pricing.ts:86",
  );
  // Known gap: `rule` is typed `CouponRule | null`, so the method call is
  // reported as ambiguous; intended: resolved.
  has(
    calls,
    "lib/orders.ts,173,12,javascript_typescript,checkout,calls,assertValid," +
      "1,ambiguous,receiver,1,lib/pricing.ts:72 in CouponRule",
  );
});

test("class hierarchy lists every store error subclass", () => {
  const tree = call("type_hierarchy", { symbol: "StoreError" });
  for (const [line, name] of [
    [8, "ValidationError"],
    [9, "AuthError"],
    [10, "StockError"],
    [11, "CouponError"],
    [12, "PaymentDeclined"],
    [13, "TransitionError"],
  ]) {
    has(
      tree,
      `1,lib/errors.ts,${line},javascript_typescript,${name},extends,StoreError,resolved,L2`,
    );
  }
});

test("import edges include the re-export module", () => {
  has(
    call("get_dependency_graph", { module: "lib/products.ts" }),
    "lib/products.ts,lib/catalog.ts,1",
    "lib/products.ts,lib/money.ts,1",
    "lib/catalog.ts,lib/db.ts,2",
  );
});
