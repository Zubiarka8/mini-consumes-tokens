import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

const project = fileURLToPath(new URL(".", import.meta.url));
const cli =
  process.env.MCT_CLI ||
  fileURLToPath(new URL("../../../target/debug/mct-cli", import.meta.url));
const SKIP = new Set(["node_modules", "dist", "data"]);
let root;

// Index a temporary copy so the run never creates or touches an index inside the repository.
before(() => {
  root = mkdtempSync(join(tmpdir(), "mct-vue-storefront-"));
  cpSync(project, root, {
    recursive: true,
    filter: (source) => !SKIP.has(basename(source)),
  });
  execFileSync(cli, ["--root", root, "init"], { encoding: "utf8" });
});
after(() => rmSync(root, { recursive: true, force: true }));

const call = (tool, args) =>
  execFileSync(
    cli,
    ["--root", root, "call", "--tool", tool, "--args", JSON.stringify(args)],
    { encoding: "utf8" },
  );
const rows = (output, expected) =>
  expected.forEach((row) =>
    assert.ok(output.includes(row), `missing row: ${row}\n${output}`),
  );

test("function definitions keep location and signature with defaults", () => {
  rows(call("find_symbol", { name: "placeOrder" }), [
    `server/checkout.js,18,8,javascript_typescript,function,placeOrder,,,"function placeOrder( db, user, { addressId, cardNumber, couponCode = \\"\\", idempotencyKey }, now = new Date(), )"`,
  ]);
  rows(call("find_symbol", { name: "getOrder" }), [
    'server/orders.js,52,8,javascript_typescript,function,getOrder,,,"function getOrder(db, user, orderId)"',
  ]);
});

test("a module global and the parameter that shadows it are separate symbols", () => {
  rows(call("find_symbol", { name: "currency" }), [
    "shared/money.js,2,14,javascript_typescript,constant,currency,,,const currency",
    "shared/money.js,4,36,javascript_typescript,variable,currency,formatMoney,,",
  ]);
});

test("calls resolve within a file and across files", () => {
  rows(call("find_callers", { function: "moveStock" }), [
    "server/catalog.js,162,12,javascript_typescript,restock,calls,moveStock,1,resolved,declared,1,server/inventory.js:8",
    "server/checkout.js,84,7,javascript_typescript,placeOrder,calls,moveStock,1,resolved,declared,1,server/inventory.js:8",
    "server/orders.js,200,7,javascript_typescript,cancelOrder,calls,moveStock,1,resolved,declared,1,server/inventory.js:8",
    "server/returns.js,155,9,javascript_typescript,decideReturn,calls,moveStock,1,resolved,declared,1,server/inventory.js:8",
  ]);
  rows(call("find_references", { symbol: "getOrder" }), [
    "server/orders.js,145,17,javascript_typescript,advanceShipment,calls,getOrder,1,resolved,declared,1,L52",
    "server/returns.js,29,17,javascript_typescript,requestReturn,calls,getOrder,1,resolved,declared,1,server/orders.js:52",
  ]);
});

test("error classes form one hierarchy", () => {
  rows(call("type_hierarchy", { symbol: "AppError" }), [
    "1,server/errors.js,2,javascript_typescript,AppError,extends,Error,unresolved,",
    "1,server/errors.js,11,javascript_typescript,ValidationError,extends,AppError,resolved,L2",
    "1,server/errors.js,23,javascript_typescript,PermissionDenied,extends,AppError,resolved,L2",
    "1,server/errors.js,41,javascript_typescript,PaymentDeclined,extends,AppError,resolved,L2",
  ]);
});

test("import edges cover the re-export module, SFCs and lazy routes", () => {
  rows(call("get_dependency_graph", { module: "server/services.js" }), [
    "server/services.js,server/accounts.js,1",
    "server/services.js,server/returns.js,1",
    "server/services.js,server/errors.js,1",
  ]);
  rows(call("get_dependency_graph", { module: "src/main.js" }), [
    "src/main.js,src/App.vue,1",
    "src/main.js,src/router/index.js,1",
    "src/App.vue,src/components/AppHeader.vue,2",
    "src/router/index.js,src/stores/session.js,2",
  ]);
  rows(call("get_dependency_graph", { module: "src/router/index.js" }), [
    "src/router/index.js,src/views/ProductView.vue,1",
  ]);
});

test("SFC template event handlers and script calls resolve", () => {
  rows(call("find_references", { symbol: "toggle" }), [
    "src/components/FavoriteButton.vue,36,15,javascript_typescript,FavoriteButton,references,toggle,1,resolved,declared,1,L15",
  ]);
  rows(call("find_references", { symbol: "useResource" }), [
    "src/views/CatalogView.vue,14,5,javascript_typescript,CatalogView,calls,useResource,1,resolved,declared,1,src/composables/useResource.js:8",
  ]);
});

// Known gaps, asserted as they behave today. The intended result is in each comment and in README.md.
test("known gaps", () => {
  // Intended: resolved to server/orders.js:42 through `import * as store from './services.js'` and its `export *`.
  rows(call("find_references", { symbol: "getOrder" }), [
    "server/http.js,160,11,javascript_typescript,createApi,calls,getOrder,1,unresolved,,0,",
  ]);
  // Intended: `{{ formatMoney(...) }}` in ProductCard's template is a resolved call; today only the import is recorded.
  const money = call("find_references", { symbol: "formatMoney" })
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.startsWith("src/components/ProductCard.vue"));
  assert.deepEqual(money, [
    "src/components/ProductCard.vue,2,10,javascript_typescript,ProductCard,imports,formatMoney,1,resolved,declared,1,shared/money.js:4",
  ]);
  // Intended: the named import resolves to the function only; today it is ambiguous with the same-named module.
  rows(call("find_references", { symbol: "useResource" }), [
    'src/views/CatalogView.vue,6,10,javascript_typescript,CatalogView,imports,useResource,1,ambiguous,candidates,2,"src/composables/useResource.js:1, src/composables/useResource.js:8"',
  ]);
});
