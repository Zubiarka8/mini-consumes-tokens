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
const SKIP = new Set(["node_modules", "dist", "data", ".angular"]);
let root;

// Index a temporary copy so the run never creates or touches an index inside the repository.
before(() => {
  root = mkdtempSync(join(tmpdir(), "mct-angular-storefront-"));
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

test("import edges cover the re-export module and the static route imports", () => {
  rows(call("get_dependency_graph", { module: "server/services.js" }), [
    "server/services.js,server/accounts.js,1",
    "server/services.js,server/returns.js,1",
    "server/services.js,server/errors.js,1",
  ]);
  rows(call("get_dependency_graph", { module: "src/app/app.routes.ts" }), [
    "src/app/app.routes.ts,src/app/core/guards.ts,1",
    "src/app/app.routes.ts,src/app/pages/catalog.component.ts,1",
  ]);
});

test("templateUrl links a component to its HTML template", () => {
  rows(
    call("get_dependency_graph", {
      module: "src/app/shared/header.component.ts",
    }),
    [
      "src/app/shared/header.component.ts,src/app/shared/header.component.html,1",
    ],
  );
  rows(
    call("get_dependency_graph", { module: "src/app/pages/cart.component.ts" }),
    ["src/app/pages/cart.component.ts,src/app/pages/cart.component.html,1"],
  );
  // The generic counter fixture keeps its template and stylesheet links.
  rows(call("get_dependency_graph", { module: "src/counter.component.ts" }), [
    "src/counter.component.ts,src/counter.component.html,1",
  ]);
});

test("class members, services and the error class are indexed", () => {
  rows(call("find_symbol", { name: "request" }), [
    "src/app/core/api.service.ts,62,3,javascript_typescript,method,request,ApiService,,",
  ]);
  rows(call("type_hierarchy", { symbol: "ApiError" }), [
    "1,src/app/core/api.service.ts,5,javascript_typescript,ApiError,extends,Error,unresolved,",
  ]);
  rows(call("find_references", { symbol: "rejectIfInvalid" }), [
    "src/app/pages/cart.component.ts,42,5,javascript_typescript,change,calls,rejectIfInvalid,1,resolved,declared,1,src/app/core/api.service.ts:16",
  ]);
  rows(call("find_references", { symbol: "authGuard" }), [
    "src/app/app.routes.ts,2,10,javascript_typescript,app.routes,imports,authGuard,1,resolved,declared,1,src/app/core/guards.ts:6",
  ]);
});

test("same-file calls resolve and a shared method name stays ambiguous", () => {
  rows(call("find_callers", { function: "load" }), [
    "src/app/core/cart.service.ts,48,16,javascript_typescript,add,calls,load,1,resolved,declared,1,L34 in CartService",
    "src/app/core/guards.ts,9,17,javascript_typescript,authGuard,calls,load,1,ambiguous,receiver,2,",
  ]);
});

// Known gaps, asserted as they behave today. The intended result is in each comment and in README.md.
test("known gaps", () => {
  // Intended: `inject(CartService)` is a relation from the injecting class to the service; today
  // only the import is recorded.
  const injectors = call("find_references", { symbol: "CartService" });
  assert.match(injectors, /app\.component,imports,CartService/);
  assert.doesNotMatch(injectors, /,injects,|,uses,/);
  // Intended: each lazy `loadComponent: () => import("./pages/…")` is an import edge from the
  // routes file; today only the static imports are.
  assert.doesNotMatch(
    call("get_dependency_graph", { module: "src/app/app.routes.ts" }),
    /pages\/cart\.component\.ts,1/,
  );
  // Intended: both templates parse; today the new control-flow syntax `@let` and `@if (…; as x)`
  // is reported as a syntax error and the file contributes no symbols.
  const status = execFileSync(cli, ["--root", root, "status"], {
    encoding: "utf8",
  });
  assert.match(
    status,
    /src\/app\/pages\/catalog\.component\.html: line \d+: syntax error/,
  );
  assert.match(
    status,
    /src\/app\/pages\/order-detail\.component\.html: line \d+: syntax error/,
  );
  // Intended: resolved to server/orders.js through `import * as store` and its `export *`.
  rows(call("find_references", { symbol: "getOrder" }), [
    "server/http.js,160,11,javascript_typescript,createApi,calls,getOrder,1,unresolved,,0,",
  ]);
});

// The pre-storefront fixture assertion, kept as generic coverage.
test("counter component template and stylesheet resolve", () => {
  rows(call("get_dependency_graph", { module: "src/counter.component.ts" }), [
    "src/counter.component.ts,src/counter.component.css,1",
  ]);
});

test("an Underscore namespace call is external while native reduce calls stay unresolved", () => {
  // `_.reduce(lines, ...)` is the library's; the two native `.reduce` calls are unproven receivers.
  rows(call("find_references", { symbol: "reduce" }), [
    "server/promotions.js,117,22,javascript_typescript,priceLines,calls,reduce,1,external,,0,",
    "src/app/core/cart.service.ts,31,29,javascript_typescript,count,calls,reduce,1,unresolved,,0,",
    "src/app/utils/catalog.ts,13,15,javascript_typescript,cartTotal,calls,reduce,1,unresolved,,0,",
  ]);
  assert.match(
    call("find_symbol", { name: "reduce" }),
    /No symbol named `reduce`/,
  );
  // The wrapped function stays a resolved project call for its callers.
  rows(call("find_callers", { function: "priceLines" }), [
    "server/cart.js,69,29,javascript_typescript,cartSummary,calls,priceLines,1,resolved,declared,1,server/promotions.js:116",
    "server/checkout.js,49,20,javascript_typescript,placeOrder,calls,priceLines,1,resolved,declared,1,server/promotions.js:116",
  ]);
});
