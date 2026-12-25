// Indexes a disposable copy with mct-cli and checks exact rows. Set MCT_CLI to the binary
// (default: target/debug/mct-cli at the repository root).
// KNOWN GAPS are asserted as they behave today; an MCT fix makes them fail on purpose.
import { test, before } from "node:test";
import assert from "node:assert/strict";
import { indexCopy } from "../../indexing-test-helper.mjs";

let call;
before(() => {
  call = indexCopy(import.meta.url);
});
const rows = (output, expected) =>
  expected.forEach((row) =>
    assert.ok(output.includes(row), `missing row: ${row}\n${output}`),
  );

test("express indexing records the app factory call", () => {
  rows(call("find_calls", { function: "createApp" }), [
    "src/app.js,27,15,javascript_typescript,createApp,calls,express,1,unresolved,,0,",
    "src/app.js,30,20,javascript_typescript,createApp,calls,here,1,resolved,declared,1,L16",
  ]);
});

test("function definitions keep location, defaults and signature", () => {
  rows(call("find_symbol", { name: "placeOrder" }), [
    `src/domain/checkout.js,18,8,javascript_typescript,function,placeOrder,,,"function placeOrder( db, user, { addressId, cardNumber, couponCode = \\"\\", idempotencyKey }, now = new Date(), )"`,
  ]);
  rows(call("find_symbol", { name: "renderFailure" }), [
    'src/web/http.js,64,8,javascript_typescript,function,renderFailure,,,"function renderFailure(res, view, failure, locals = {})"',
  ]);
});

test("a module global and the parameter that shadows it are separate symbols", () => {
  rows(call("find_symbol", { name: "currency" }), [
    "src/shared/money.js,2,14,javascript_typescript,constant,currency,,,const currency",
    "src/shared/money.js,4,36,javascript_typescript,variable,currency,formatMoney,,",
  ]);
  // The same parameter name in three functions stays three symbols.
  rows(call("find_symbol", { name: "locals" }), [
    "src/controllers/account.js,82,48,javascript_typescript,variable,locals,accountPage,,",
    "src/controllers/orders.js,30,46,javascript_typescript,variable,locals,orderPage,,",
    "src/web/http.js,64,51,javascript_typescript,variable,locals,renderFailure,,",
  ]);
});

test("calls resolve within a file and across files", () => {
  rows(call("find_callers", { function: "checkoutPage" }), [
    "src/controllers/checkout.js,20,3,javascript_typescript,showCheckout,calls,checkoutPage,1,resolved,declared,1,L7",
    "src/controllers/checkout.js,53,5,javascript_typescript,submitOrder,calls,checkoutPage,1,resolved,declared,1,L7",
  ]);
  rows(call("find_callers", { function: "cartOwner" }), [
    "src/controllers/cart.js,22,5,javascript_typescript,showCart,calls,cartOwner,1,resolved,declared,1,src/web/http.js:56",
    "src/controllers/cart.js,87,40,javascript_typescript,clearCart,calls,cartOwner,1,resolved,declared,1,src/web/http.js:56",
    "src/controllers/checkout.js,11,30,javascript_typescript,checkoutPage,calls,cartOwner,1,resolved,declared,1,src/web/http.js:56",
  ]);
});

test("routes reach their handlers through import edges", () => {
  // `cartRouter.get('/', showCart)` passes the handler as a value, so the edge is the import.
  rows(call("find_references", { symbol: "showCart" }), [
    "src/routes/cart.js,6,3,javascript_typescript,cart,imports,showCart,1,resolved,declared,1,src/controllers/cart.js:17",
  ]);
  rows(call("find_references", { symbol: "indexProducts" }), [
    "src/routes/products.js,5,3,javascript_typescript,products,imports,indexProducts,1,resolved,declared,1,src/controllers/products.js:16",
  ]);
  // A handler used in the file that defines it is a `references` value.
  rows(call("find_references", { symbol: "health" }), [
    "src/app.js,49,22,javascript_typescript,createApp,references,health,1,resolved,declared,1,L18",
  ]);
  // Middleware shared by several routers resolves once per router.
  rows(call("find_references", { symbol: "requireLogin" }), [
    "src/routes/account.js,14,10,javascript_typescript,account,imports,requireLogin,1,resolved,declared,1,src/middleware/access.js:4",
    "src/routes/admin.js,3,10,javascript_typescript,admin,imports,requireLogin,1,resolved,declared,1,src/middleware/access.js:4",
    "src/routes/orders.js,11,10,javascript_typescript,orders,imports,requireLogin,1,resolved,declared,1,src/middleware/access.js:4",
    "src/routes/products.js,9,10,javascript_typescript,products,imports,requireLogin,1,resolved,declared,1,src/middleware/access.js:4",
  ]);
});

test("error classes form one hierarchy", () => {
  rows(call("type_hierarchy", { symbol: "AppError" }), [
    "1,src/domain/errors.js,2,javascript_typescript,AppError,extends,Error,unresolved,",
    "1,src/domain/errors.js,11,javascript_typescript,ValidationError,extends,AppError,resolved,L2",
    "1,src/domain/errors.js,17,javascript_typescript,AuthRequired,extends,AppError,resolved,L2",
    "1,src/domain/errors.js,23,javascript_typescript,PermissionDenied,extends,AppError,resolved,L2",
    "1,src/domain/errors.js,29,javascript_typescript,NotFound,extends,AppError,resolved,L2",
    "1,src/domain/errors.js,35,javascript_typescript,Conflict,extends,AppError,resolved,L2",
  ]);
});

test("import edges cover the app, the routers and the re-export module", () => {
  rows(call("get_dependency_graph", { module: "src/app.js" }), [
    "src/app.js,src/routes/products.js,1",
    "src/app.js,src/routes/cart.js,1",
    "src/app.js,src/middleware/session.js,1",
    "src/routes/products.js,src/controllers/products.js,",
  ]);
  rows(call("get_dependency_graph", { module: "src/domain/services.js" }), [
    "src/domain/services.js,src/domain/accounts.js,1",
    "src/domain/services.js,src/domain/checkout.js,1",
    "src/domain/services.js,src/domain/errors.js,1",
  ]);
});

// Known gaps, asserted as they behave today. The intended result is in each comment and in README.md.
test("known gaps", () => {
  // Intended: resolved to src/domain/checkout.js:18 through `export *` in src/domain/services.js.
  rows(call("find_references", { symbol: "placeOrder" }), [
    "src/controllers/checkout.js,43,23,javascript_typescript,submitOrder,calls,placeOrder,1,unresolved,,0,",
  ]);
  // Intended: each `include('partials/...')` and `res.render('...')` is an edge from the handler or
  // template to its .ejs file. Today the templates are unregistered files without symbols.
  rows(call("find_files", { path: "views/partials" }), [
    "views/partials/head.ejs,other,,",
    "unknown: unregistered extension .ejs",
  ]);
  assert.match(
    call("find_references", { symbol: "product-card" }),
    /No reference\(s\) found for `product-card`/,
  );
});

test("the jQuery quantity plugin is a method of jQuery.fn and its call links by receiver", () => {
  rows(call("find_symbol", { name: "quantityField" }), [
    "public/js/quantity-field.js,23,24,javascript_typescript,method,quantityField,jQuery.fn,,",
  ]);
  // The call is on a jQuery object, which no parser proves, so the single candidate stays ambiguous.
  rows(call("find_references", { symbol: "quantityField" }), [
    "public/js/quantity-field.js,43,33,javascript_typescript,quantity-field,calls,quantityField,1,ambiguous,receiver,1,L23 in jQuery.fn",
  ]);
  // Project helpers resolve; jQuery's own calls stay unresolved, never linked to project code.
  rows(call("find_calls", { function: "step" }), [
    "public/js/quantity-field.js,20,16,javascript_typescript,step,calls,clamp,1,resolved,declared,1,L12",
    "public/js/quantity-field.js,19,17,javascript_typescript,step,calls,capOf,1,resolved,declared,1,L6",
    "public/js/quantity-field.js,20,12,javascript_typescript,step,calls,val,1,unresolved,,0,",
    "public/js/quantity-field.js,20,58,javascript_typescript,step,calls,trigger,1,unresolved,,0,",
  ]);
});

test("a Lodash namespace call is external while a native array map stays unresolved", () => {
  // `_.map(rows, ...)` is the library's: external, no project `map` exists to link to.
  rows(call("find_references", { symbol: "map" }), [
    "src/domain/catalog.js,63,14,javascript_typescript,listProducts,calls,map,1,external,,0,",
    "src/domain/catalog.js,136,16,javascript_typescript,listFavorites,calls,map,1,unresolved,,0,",
  ]);
  assert.match(call("find_symbol", { name: "map" }), /No symbol named `map`/);
});

test("a jQuery $.getJSON call joins the Express route whose handler is in the same file", () => {
  // `$.getJSON(`/stock/${..}`)` and `productsRouter.get("/stock/:slug", stockLevel)` share the
  // endpoint `GET /stock/{}`, so the call resolves to the handler, which is the only caller edge.
  const callers = call("find_callers", { function: "stockLevel" });
  rows(callers, [
    "2 caller(s) of this function:",
    "public/js/cart-stock.js,8,12,javascript_typescript,readStock,calls,stockLevel,1,resolved,declared,1,src/routes/products.js:16",
    "public/js/stock-check.js,5,12,javascript_typescript,checkStock,calls,stockLevel,1,resolved,declared,1,src/routes/products.js:16",
  ]);
  // The jQuery method itself stays an unresolved library call.
  rows(call("find_calls", { function: "checkStock" }), [
    "public/js/stock-check.js,5,14,javascript_typescript,checkStock,calls,getJSON,1,unresolved,,0,",
  ]);
  // Handlers imported from a controller are not joined (same-file limit): no caller edge.
  rows(call("find_callers", { function: "showProduct" }), [
    "No caller(s) of this function found for `showProduct`.",
  ]);
});

test("an Axios axios.get call joins the same route; the Axios method stays unresolved", () => {
  // `axios.get(`/stock/${..}`)` in `readStock` shares the endpoint `GET /stock/{}` with the jQuery
  // call, so `stockLevel` has two caller edges. `get` is not linked to Axios (no definition).
  rows(call("find_calls", { function: "readStock" }), [
    "public/js/cart-stock.js,8,12,javascript_typescript,readStock,calls,stockLevel,1,resolved,declared,1,src/routes/products.js:16",
    "public/js/cart-stock.js,8,18,javascript_typescript,readStock,calls,get,1,unresolved,,0,",
    "public/js/cart-stock.js,8,32,javascript_typescript,readStock,calls,encodeURIComponent,1,external,,0,",
  ]);
  rows(call("find_callers", { function: "readStock" }), [
    "public/js/cart-stock.js,37,27,javascript_typescript,cart-stock,calls,readStock,1,resolved,declared,1,L7",
  ]);
});

test("an XMLHttpRequest xhr.open call joins the Express /health route declared in app.js", () => {
  // `xhr.open("GET", "/health")` and `app.get("/health", health)` share the endpoint `GET /health`.
  // `open` and `send` are never linked to the browser API, and `new XMLHttpRequest()` stays unresolved.
  rows(call("find_callers", { function: "health" }), [
    "1 caller(s) of this function:",
    "public/js/connection-check.js,9,5,javascript_typescript,checkConnection,calls,health,1,resolved,declared,1,src/app.js:18",
  ]);
  rows(call("find_calls", { function: "checkConnection" }), [
    "public/js/connection-check.js,8,21,javascript_typescript,checkConnection,calls,XMLHttpRequest,1,unresolved,,0,",
    "public/js/connection-check.js,9,5,javascript_typescript,checkConnection,calls,health,1,resolved,declared,1,src/app.js:18",
    "public/js/connection-check.js,9,9,javascript_typescript,checkConnection,calls,open,1,unresolved,,0,",
    "public/js/connection-check.js,11,24,javascript_typescript,checkConnection,calls,onResult,1,unresolved,,0,",
    "public/js/connection-check.js,12,55,javascript_typescript,checkConnection,calls,onResult,1,unresolved,,0,",
    "public/js/connection-check.js,13,9,javascript_typescript,checkConnection,calls,send,1,unresolved,,0,",
  ]);
});

test("the API composition root wires the service factory and the repository", () => {
  rows(call("find_references", { symbol: "createProductService" }), [
    "src/app.js,23,22,javascript_typescript,createServices,calls,createProductService,1,resolved,declared,1,src/domain/productService.js:6",
  ]);
  rows(call("find_references", { symbol: "createServices" }), [
    "src/app.js,26,42,javascript_typescript,createApp,calls,createServices,1,resolved,declared,1,L22",
  ]);
  rows(call("find_references", { symbol: "ProductRepository" }), [
    "src/app.js,22,53,javascript_typescript,createServices,calls,ProductRepository,1,resolved,declared,1,src/domain/productRepository.js:5",
  ]);
});

test("router and middleware factories resolve across files", () => {
  rows(call("find_references", { symbol: "productsApi" }), [
    "src/api/router.js,9,27,javascript_typescript,apiRouter,calls,productsApi,1,resolved,declared,1,src/api/products.js:13",
  ]);
  rows(call("find_references", { symbol: "imagesRouter" }), [
    "src/api/products.js,36,31,javascript_typescript,productsApi,calls,imagesRouter,1,resolved,declared,1,src/api/images.js:3",
  ]);
  rows(call("find_references", { symbol: "validateBody" }), [
    "src/api/products.js,29,11,javascript_typescript,productsApi,calls,validateBody,1,resolved,declared,1,src/api/validate.js:4",
  ]);
  // The named function the factory returns is not a symbol; `validate` is only the module.
  assert.match(
    call("find_symbol", { name: "validate" }),
    /1 definition\(s\)[\s\S]*src\/api\/validate\.js,1,1,javascript_typescript,module,validate,/,
  );
});

test("calls on injected objects link by receiver or not at all", () => {
  // A class method on the injected repository is a single ambiguous candidate.
  rows(call("find_references", { symbol: "insert" }), [
    "src/domain/productService.js,37,25,javascript_typescript,create,calls,insert,1,ambiguous,receiver,1,src/domain/productRepository.js:21 in ProductRepository",
  ]);
  // Methods of the object a factory returns are symbols, but calls through it are not linked.
  rows(call("find_symbol", { name: "gallery" }), [
    "src/domain/productService.js,14,5,javascript_typescript,function,gallery,",
  ]);
  rows(call("find_references", { symbol: "gallery" }), [
    "src/api/images.js,7,23,javascript_typescript,imagesRouter,calls,gallery,1,unresolved,,0,",
  ]);
  assert.doesNotMatch(
    call("find_references", { symbol: "get", limit: 200 }),
    /,resolved,/,
  );
});

test("values passed as callbacks and `instanceof` are references", () => {
  rows(call("find_references", { symbol: "shutdown" }), [
    "src/server.js,40,25,javascript_typescript,server,references,shutdown,1,resolved,declared,1,L34",
    "src/server.js,41,24,javascript_typescript,server,references,shutdown,1,resolved,declared,1,L34",
  ]);
  rows(call("find_references", { symbol: "AppError", limit: 100 }), [
    "src/api/errors.js,10,36,javascript_typescript,apiErrorHandler,references,AppError,1,resolved,name,1,src/domain/errors.js:2",
    "src/domain/errors.js,13,5,javascript_typescript,constructor,calls,AppError,1,resolved,name,1,L2",
  ]);
});

test("the graph reaches two levels, without cycles or dead code", () => {
  const graph = call("get_dependency_graph", { module: "src/app.js" });
  rows(graph, [
    "src/app.js,src/api/router.js,1",
    "src/api/router.js,src/api/products.js,2",
    "src/routes/orders.js,src/middleware/access.js,2",
    "circular dependencies: none",
    // KNOWN GAP: names imported through `export *` in src/domain/services.js are listed as
    // external. Intended: only Router, express, fileURLToPath and node:url.
    "external imports (8):",
    "  Router",
    "  activeMembership",
    "  express",
  ]);
  assert.match(
    call("find_dead_code", { path: "src" }),
    /status: no_candidates/,
  );
  assert.match(
    call("get_indexing_status", {}),
    /Dependencies: 1 manifests, 7 declared/,
  );
});
