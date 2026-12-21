import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

// Indexes an isolated copy: no index is created in the worktree, and generated
// dependencies, build output and databases are left out of the fixture.
const SKIP = new Set(["node_modules", ".nuxt", ".output", ".data"]);
const project = fileURLToPath(new URL(".", import.meta.url));
const cli =
  process.env.MCT_CLI ||
  fileURLToPath(new URL("../../../target/debug/mct-cli", import.meta.url));
let root;
let call;

before(() => {
  root = mkdtempSync(join(tmpdir(), "nuxt-store-index-"));
  cpSync(project, root, {
    recursive: true,
    filter: (source) =>
      !relative(project, source)
        .split(sep)
        .some((part) => SKIP.has(part) || part.endsWith(".sqlite")),
  });
  const run = (...args) =>
    execFileSync(cli, ["--root", root, ...args], { encoding: "utf8" });
  run("init");
  call = (name, args) =>
    run("call", "--tool", name, "--args", JSON.stringify(args));
});

after(() => rmSync(root, { recursive: true, force: true }));

const has = (output, ...rows) => {
  for (const row of rows)
    assert.ok(output.includes(row), `missing row: ${row}\n${output}`);
};

test("function and method definitions with location, signature and return annotation", () => {
  has(
    call("find_symbol", { name: "checkout" }),
    "server/lib/orders.ts,180,8,javascript_typescript,function,checkout,,," +
      '"function checkout( db: Db, user: User, input: CheckoutInput,' +
      ' now = new Date(), ): Order"',
    "app/pages/checkout.vue,1,1,javascript_typescript,module,checkout,,,",
  );
  has(
    call("find_symbol", { name: "validate" }),
    "server/lib/pricing.ts,108,3,javascript_typescript,method,validate," +
      'CouponValidator,,"validate( code: string, user: User | null,' +
      ' subtotalCents: number, now = new Date(), ): Coupon"',
  );
  has(
    call("find_symbol", { name: "refundFor" }),
    "server/lib/orders.ts,383,8,javascript_typescript,function,refundFor,,," +
      '"function refundFor( line: Pick<OrderLine,' +
      ' \\"paid_cents\\" | \\"quantity\\">, quantity: number, feePercent = 0,' +
      ' ): number"',
  );
});

test("a module global and the parameter that shadows it are separate symbols", () => {
  // Known gap: the shadowing parameter is a variable with no signature or default value.
  has(
    call("find_symbol", { name: "pageSize" }),
    "server/lib/catalog.ts,5,14,javascript_typescript,constant,pageSize,,,const pageSize",
    "server/lib/catalog.ts,62,3,javascript_typescript,variable,pageSize,listProducts,,",
  );
});

test("calls resolve across files through explicit imports", () => {
  has(
    call("find_calls", { function: "checkout" }),
    "server/lib/orders.ts,198,19,javascript_typescript,checkout,calls," +
      "cartLines,1,resolved,declared,1,server/lib/cart.ts:37",
    "server/lib/orders.ts,206,20,javascript_typescript,checkout,calls," +
      "quote,1,resolved,declared,1,server/lib/pricing.ts:182",
    "server/lib/orders.ts,207,20,javascript_typescript,checkout,calls," +
      "activePolicy,1,resolved,declared,1,server/lib/admin.ts:79",
    "server/lib/orders.ts,234,7,javascript_typescript,checkout,calls," +
      "adjustStock,1,resolved,declared,1,server/lib/inventory.ts:9",
  );
});

test("Nuxt auto-imports resolve by unique name and add no import edge", () => {
  // Intended: route -> server/utils/store.ts re-export -> lib. Today the call
  // links straight to the definition by name.
  has(
    call("find_references", { symbol: "listProducts" }),
    "server/api/products.get.ts,5,18,javascript_typescript,products.get," +
      "calls,listProducts,1,resolved,name,1,server/lib/catalog.ts:59",
    "server/utils/store.ts,28,3,javascript_typescript,store,references," +
      "listProducts,1,resolved,name,1,server/lib/catalog.ts:59",
    "tests/catalog.test.mjs,18,17,javascript_typescript,catalog.test,calls," +
      "listProducts,1,resolved,declared,1,server/lib/catalog.ts:59",
  );
  has(
    call("find_references", { symbol: "storeHandler" }),
    "server/api/account.get.ts,1,16,javascript_typescript,account.get," +
      "calls,storeHandler,1,resolved,name,1,server/utils/http.ts:6",
  );
  has(
    call("find_references", { symbol: "usePrice" }),
    "app/components/ProductCard.vue,16,25,javascript_typescript," +
      "ProductCard,calls,usePrice,1,resolved,name,1," +
      "app/composables/usePrice.ts:5",
  );
  has(
    call("get_dependency_graph", { module: "server/api/products.get.ts" }),
    "edges[0]",
  );
});

test("template links from pages to components", () => {
  has(
    call("find_references", { symbol: "ProductCard" }),
    "app/pages/index.vue,141,10,javascript_typescript,index,renders," +
      "ProductCard,1,resolved,name,1,app/components/ProductCard.vue:1",
    "app/pages/favorites.vue,31,8,javascript_typescript,favorites,renders," +
      "ProductCard,1,resolved,name,1,app/components/ProductCard.vue:1",
  );
});

test("class hierarchy", () => {
  // Known gap: the built-in Error parent stays unresolved.
  has(
    call("type_hierarchy", { symbol: "StoreError" }),
    "1,server/lib/errors.ts,1,javascript_typescript,StoreError,extends,Error,unresolved,",
    "1,server/lib/errors.ts,23,javascript_typescript,ValidationError," +
      "extends,StoreError,resolved,L1",
    "1,server/lib/errors.ts,34,javascript_typescript,NotFoundError,extends,StoreError,resolved,L1",
    "1,server/lib/errors.ts,40,javascript_typescript,ForbiddenError,extends,StoreError,resolved,L1",
    "1,server/lib/errors.ts,46,javascript_typescript,PaymentDeclined," +
      "extends,StoreError,resolved,L1",
  );
});

test("import edges, including the re-export module", () => {
  const lib = [
    "accounts",
    "admin",
    "cart",
    "catalog",
    "db",
    "errors",
    "inventory",
    "orders",
    "pricing",
  ];
  has(
    call("get_dependency_graph", { module: "server/utils/store.ts" }),
    ...lib.map((name) => `server/utils/store.ts,server/lib/${name}.ts,1`),
  );
  const imports = [
    "accounts",
    "admin",
    "cart",
    "db",
    "errors",
    "inventory",
    "mail",
    "money",
    "payments",
    "pricing",
  ];
  has(
    call("get_dependency_graph", { module: "server/lib/orders.ts" }),
    ...imports.map((name) => `server/lib/orders.ts,server/lib/${name}.ts,1`),
  );
});

test("Nuxt and h3 globals stay unresolved; the fixture excludes generated files", () => {
  has(
    call("find_references", { symbol: "defineEventHandler" }),
    "server/middleware/session.ts,1,16,javascript_typescript,session,calls," +
      "defineEventHandler,1,unresolved,,0,",
  );
  has(
    call("find_references", { symbol: "useFetch" }),
    "app/pages/account.vue,7,33,javascript_typescript,account,calls,useFetch,1,unresolved,,0,",
  );
  has(
    call("find_references", { symbol: "NuxtLink" }),
    "app/components/ProductCard.vue,22,6,javascript_typescript,ProductCard," +
      "renders,NuxtLink,1,unresolved,,0,",
  );
  const status = call("get_indexing_status", {});
  has(
    status,
    "Dependencies: 1 manifests, 2 declared (2 unique external).",
    "107 files indexed",
    "Files by role: production 102, test 5",
  );
});
