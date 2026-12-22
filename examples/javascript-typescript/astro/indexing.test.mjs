// Indexes a disposable copy of this project with mct-cli and checks exact rows.
// Set MCT_CLI to the binary (default: target/debug/mct-cli at the repository root).
// KNOWN GAPS are asserted as they behave today; an MCT fix makes them fail on purpose.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

const PROJECT = fileURLToPath(new URL(".", import.meta.url));
const CLI =
  process.env.MCT_CLI ||
  fileURLToPath(new URL("../../../target/debug/mct-cli", import.meta.url));
const SKIP = new Set(["node_modules", "dist", ".astro", ".mct-index"]);
let dir;
let root;

before(() => {
  dir = mkdtempSync(join(tmpdir(), "astro-index-"));
  root = join(dir, "storefront");
  cpSync(PROJECT, root, {
    recursive: true,
    filter: (source) =>
      !SKIP.has(basename(source)) && !source.endsWith(".sqlite"),
  });
  execFileSync(CLI, ["--root", root, "init"], { stdio: "ignore" });
});
after(() => rmSync(dir, { recursive: true, force: true }));

const call = (tool, args) =>
  execFileSync(
    CLI,
    ["--root", root, "call", "--tool", tool, "--args", JSON.stringify(args)],
    { encoding: "utf8" },
  );
const has = (output, ...rows) =>
  rows.forEach((row) =>
    assert.ok(output.includes(row), `Expected row:\n${row}\nin:\n${output}`),
  );
const TS = "javascript_typescript";

test("function definitions keep location, defaults and signature", () => {
  has(
    call("find_symbol", { name: "placeOrder" }),
    `src/lib/checkout.ts,31,8,javascript_typescript,function,placeOrder,,,"function placeOrder( db: Database, user: User, request: CheckoutRequest, gateway: PaymentGateway = defaultGateway, at: D…"`,
  );
  has(
    call("find_symbol", { name: "priceQuote" }),
    `src/lib/promotions.ts,147,8,javascript_typescript,function,priceQuote,,,"function priceQuote( subtotalCents: number, plan: Plan | null, coupon: Coupon | null = null, shippingFee: number = SHIPP…"`,
  );
});

test("method signature carries its return annotation", () => {
  has(
    call("find_symbol", { name: "move" }),
    `src/lib/shipping.ts,25,3,javascript_typescript,method,move,ShipmentFlow,,"move( orderId: number, to: ShipmentStatus, note: string = \\"\\", at: Date = new Date(), ): ShipmentStatus"`,
  );
});

test("a module global and the parameters that shadow it have their own scopes", () => {
  has(
    call("find_symbol", { name: "gateway" }),
    `src/lib/payments.ts,40,14,${TS},constant,gateway,,,const gateway: PaymentGateway`,
    `src/lib/checkout.ts,35,3,${TS},variable,gateway,placeOrder,,`,
    `src/lib/orders.ts,114,3,${TS},variable,gateway,cancelOrder,,`,
    `src/lib/promotions.ts,56,3,${TS},variable,gateway,joinPlan,,`,
    `src/lib/returns.ts,184,3,${TS},variable,gateway,decideReturn,,`,
  );
});

test("calls resolve within a file, across files and through an interface", () => {
  has(
    call("find_callers", { function: "moveStock" }),
    `src/lib/inventory.ts,46,10,${TS},restock,calls,moveStock,1,resolved,declared,1,L6`,
    `src/lib/checkout.ts,132,7,${TS},placeOrder,calls,moveStock,1,resolved,declared,1,src/lib/inventory.ts:6`,
    `src/lib/orders.ts,126,7,${TS},cancelOrder,calls,moveStock,1,resolved,declared,1,src/lib/inventory.ts:6`,
    `src/lib/returns.ts,207,7,${TS},decideReturn,calls,moveStock,1,resolved,declared,1,src/lib/inventory.ts:6`,
  );
  has(
    call("find_calls", { function: "placeOrder" }),
    `src/lib/checkout.ts,142,28,${TS},placeOrder,calls,charge,1,resolved,declared,1,src/lib/payments.ts:9 in PaymentGateway`,
    `src/lib/checkout.ts,155,5,${TS},placeOrder,calls,sendMail,1,resolved,declared,1,src/lib/mail.ts:4`,
  );
});

test("class hierarchy: error subclasses and an implemented interface", () => {
  has(
    call("type_hierarchy", { symbol: "StoreError" }),
    `1,src/lib/errors.ts,5,${TS},ValidationError,extends,StoreError,resolved,L2`,
    `1,src/lib/errors.ts,9,${TS},ForbiddenError,extends,StoreError,resolved,L2`,
    `1,src/lib/errors.ts,12,${TS},PaymentDeclinedError,extends,StoreError,resolved,L2`,
  );
  has(
    call("type_hierarchy", { symbol: "SimulatedGateway" }),
    `1,src/lib/payments.ts,14,${TS},SimulatedGateway,implements,PaymentGateway,resolved,L8`,
  );
});

test("import edges include the re-export module and page to component links", () => {
  has(
    call("get_dependency_graph", { module: "src/lib/store.ts" }),
    "src/lib/store.ts,src/lib/checkout.ts,1",
    "src/lib/store.ts,src/lib/returns.ts,1",
    "src/lib/store.ts,src/lib/shipping.ts,1",
  );
  has(
    call("get_dependency_graph", { module: "src/pages/products.astro" }),
    "src/pages/products.astro,src/components/ProductCard.astro,1",
    "src/pages/products.astro,src/lib/store.ts,1",
    "src/pages/products.astro,src/layouts/Layout.astro,1",
  );
  has(
    call("find_references", { symbol: "Greeting" }),
    `src/pages/products.astro,40,4,${TS},products,renders,Greeting,1,resolved,name,1,src/components/Greeting.astro:1`,
  );
  has(
    call("find_references", { symbol: "ProductCard" }),
    `src/pages/favorites.astro,16,12,${TS},favorites,renders,ProductCard,1,resolved,name,1,src/components/ProductCard.astro:1`,
  );
});

test("the Modernizr gate helper resolves from the .astro script, while the library itself leaves no edge", () => {
  const helper = `src/lib/favorites-client.ts:3`;
  has(
    call("find_references", { symbol: "canToggleInPlace" }),
    `src/components/FavoriteButton.astro,52,12,${TS},FavoriteButton,imports,canToggleInPlace,1,resolved,declared,1,${helper}`,
    `src/components/FavoriteButton.astro,56,7,${TS},FavoriteButton,calls,canToggleInPlace,1,resolved,declared,1,${helper}`,
  );
  // The page's global `fetch` call is not captured by the test stub that only sets a property.
  has(
    call("find_references", { symbol: "fetch" }),
    `src/components/FavoriteButton.astro,65,30,${TS},FavoriteButton,calls,fetch,1,unresolved,,0,`,
  );
  // `Modernizr.fetch` is a property read inside the helper: no call, reference or import is recorded.
  has(
    call("find_references", { symbol: "Modernizr" }),
    "No reference(s) found for `Modernizr`.",
  );
  has(
    call("get_dependency_graph", { module: "scripts/build-modernizr.mjs" }),
    "  modernizr\n",
  );
  has(
    call("get_indexing_status", {}),
    "Dependencies: 1 manifests, 6 declared (6 unique external).",
  );
});

test("the Modernizr methods in the test control are recorded as external calls", () => {
  const control = "tests/controls/modernizr-methods.js";
  for (const [method, line, column] of [
    ["addTest", 5, 11],
    ["mq", 9, 34],
    ["prefixed", 10, 31],
  ])
    has(
      call("find_references", { symbol: method }),
      `${control},${line},${column},${TS},modernizr-methods,calls,${method},1,external,,0,`,
    );
  has(
    call("find_references", { symbol: "on" }),
    `${control},6,11,${TS},modernizr-methods,calls,on,1,external,,0,`,
  );
});

test("KNOWN GAPS: behaviour pinned until MCT supports these cases", () => {
  // Intended: resolved to src/lib/checkout.ts:30 through the re-export in src/lib/store.ts.
  has(
    call("find_callers", { function: "placeOrder" }),
    `src/pages/checkout.astro,26,32,${TS},checkout,calls,placeOrder,1,unresolved,,0,`,
  );
  // Intended: external (built-in Error).
  has(
    call("type_hierarchy", { symbol: "StoreError" }),
    `1,src/lib/errors.ts,2,${TS},StoreError,extends,Error,unresolved,`,
  );
  // Intended: external to node:sqlite's DatabaseSync.prepare.
  has(
    call("find_calls", { function: "placeOrder" }),
    `src/lib/checkout.ts,44,8,${TS},placeOrder,calls,prepare,1,unresolved,,0,`,
  );
});
