import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// Index an isolated copy of the sources only. Unlike the shared helper, this copy also drops the
// top-level data/ (local database) and build/ (adapter output) folders.
const source = fileURLToPath(new URL(".", import.meta.url));
const project = join(mkdtempSync(join(tmpdir(), "mct-svelte-")), "svelte");
cpSync(source, project, {
  recursive: true,
  filter: (path) =>
    !/^\/?(node_modules|\.svelte-kit|data|build)(\/|$)/.test(
      path.slice(source.length),
    ),
});
const cli =
  process.env.MCT_CLI ||
  fileURLToPath(new URL("../../../target/debug/mct-cli", import.meta.url));
const run = (...args) =>
  execFileSync(cli, ["--root", project, ...args], { encoding: "utf8" });
run("init");
const call = (tool, args) =>
  run("call", "--tool", tool, "--args", JSON.stringify(args));
const has = (output, row) =>
  assert.ok(output.includes(row), `Expected row:\n${row}\nin:\n${output}`);

test("route load resolves domain calls through the #lib package.json imports map", () => {
  const calls = call("find_calls", {
    function: "load",
    path: "src/routes/+page.server.js",
  });
  has(
    calls,
    "src/routes/+page.server.js,16,17,javascript_typescript,load,calls," +
      "listCategories,1,resolved,declared,1,src/lib/server/products.js:96",
  );
  has(
    calls,
    "src/routes/+page.server.js,17,14,javascript_typescript,load,calls," +
      "listProducts,1,resolved,declared,1,src/lib/server/products.js:11",
  );
  has(
    calls,
    "src/routes/+page.server.js,18,20,javascript_typescript,load,calls," +
      "favoriteIds,1,resolved,declared,1,src/lib/server/favorites.js:29",
  );
});

test("definitions keep signatures with defaults, and calls resolve across files", () => {
  has(
    call("find_symbol", { name: "placeOrder" }),
    "src/lib/server/checkout.js,19,8,javascript_typescript,function," +
      'placeOrder,,,"function placeOrder( db, { user, cartId,' +
      ' couponCode = \\"\\", card = \\"\\", idempotencyKey = \\"\\",' +
      ' addressId = 0, }, gateway = de…"',
  );
  const calls = call("find_calls", { function: "placeOrder" });
  has(
    calls,
    "src/lib/server/checkout.js,33,15,javascript_typescript,placeOrder," +
      "calls,ValidationError,1,resolved,declared,1," +
      "src/lib/server/errors.js:10",
  );
  has(
    calls,
    "src/lib/server/checkout.js,47,16,javascript_typescript,placeOrder," +
      "calls,getMembership,1,resolved,declared,1," +
      "src/lib/server/membership.js:17",
  );
  has(
    calls,
    "src/lib/server/checkout.js,49,19,javascript_typescript,placeOrder," +
      "calls,transaction,1,resolved,declared,1,src/lib/server/db.js:252",
  );
});

test("the module-level db is shadowed by locals and parameters", () => {
  const defs = call("find_symbol", { name: "db", limit: 100 });
  assert.match(
    defs,
    /src\/lib\/server\/db\.js,\d+,\d+,javascript_typescript,variable,db,,/,
  );
  assert.match(
    defs,
    /src\/lib\/server\/db\.js,\d+,\d+,javascript_typescript,variable,db,openDatabase,/,
  );
  has(
    defs,
    "src/lib/server/accounts.js,26,3,javascript_typescript,variable,db,register,,",
  );
});

test("error class hierarchy; known gap: built-in Error resolves to App.Error in app.d.ts", () => {
  const tree = call("type_hierarchy", { symbol: "ValidationError" });
  has(
    tree,
    "1,src/lib/server/errors.js,10,javascript_typescript,ValidationError," +
      "extends,DomainError,resolved,L2",
  );
  has(
    tree,
    "1,src/lib/server/errors.js,18,javascript_typescript,CouponError," +
      "extends,ValidationError,resolved,L10",
  );
  // Intended: `extends Error` is the JavaScript built-in (external), not the
  // ambient `App.Error` interface.
  has(
    tree,
    "2,src/lib/server/errors.js,2,javascript_typescript,DomainError," +
      "extends,Error,resolved,src/app.d.ts:8",
  );
});

test("re-export module edges, rune call and uncatalogued .svelte files", () => {
  const graph = call("get_dependency_graph", {
    module: "src/lib/server/index.js",
  });
  for (const target of [
    "accounts",
    "cart",
    "checkout",
    "db",
    "errors",
    "shipping",
  ])
    has(graph, `src/lib/server/${target}.js,1`);
  has(
    call("find_references", { symbol: "$state" }),
    "src/lib/feedback.svelte.js,3,25,javascript_typescript,feedback.svelte," +
      "calls,$state,1,unresolved,,0,",
  );
  // Known gap: .svelte components are listed as unregistered files, so their
  // imports and template links are not indexed.
  const other = call("find_files", { category: "other" });
  has(other, "src/lib/components/ProductCard.svelte,other,,");
  assert.match(other, /total: 25/);
  has(
    call("get_indexing_status", {}),
    "Dependencies: 1 manifests, 10 declared (10 unique external).",
  );
});

test("coupon and policy admin: in-file, cross-file and re-exported calls resolve", () => {
  const save = call("find_calls", { function: "saveCoupon" });
  has(
    save,
    "src/lib/server/coupons.js,158,18,javascript_typescript,saveCoupon," +
      "calls,parseCouponForm,1,resolved,declared,1,L101",
  );
  has(
    save,
    "src/lib/server/coupons.js,160,28,javascript_typescript,saveCoupon," +
      "calls,getCoupon,1,resolved,declared,1,L67",
  );
  has(
    save,
    "src/lib/server/coupons.js,181,14,javascript_typescript,saveCoupon," +
      "calls,insert,1,resolved,declared,1,src/lib/server/db.js:266",
  );
  has(
    call("find_symbol", { name: "publishPolicy" }),
    `src/lib/server/returns.js,200,8,javascript_typescript,function,` +
      `publishPolicy,,,"function publishPolicy( db, { windowDays = \\"\\",` +
      ` feePercent = \\"\\" }, actor, activate = true, )"`,
  );
  has(
    call("find_calls", { function: "publishPolicy" }),
    "src/lib/server/returns.js,242,19,javascript_typescript,publishPolicy," +
      "calls,activatePolicy,1,resolved,declared,1,L248",
  );
  // The route imports listCoupons from the index.js re-export module; the call
  // lands on the definition.
  const load = call("find_calls", {
    function: "load",
    path: "src/routes/admin/coupons/+page.server.js",
  });
  has(
    load,
    "src/routes/admin/coupons/+page.server.js,5,3,javascript_typescript," +
      "load,calls,requireStaff,1,resolved,declared,1,src/lib/server/web.js:28",
  );
  has(
    load,
    "src/routes/admin/coupons/+page.server.js,7,14,javascript_typescript," +
      "load,calls,listCoupons,1,resolved,declared,1," +
      "src/lib/server/coupons.js:57",
  );
});

test("GSAP calls are external, timeline-style member calls stay unresolved, and the .svelte caller is not indexed", () => {
  const refs = call("find_calls", { function: "popIn" });
  for (const row of [
    "src/lib/motion.js,10,19,javascript_typescript,popIn,calls,matchMedia,1,external,,0,",
    "src/lib/motion.js,11,6,javascript_typescript,popIn,calls,add,1,unresolved,,0,",
    "src/lib/motion.js,12,10,javascript_typescript,popIn,calls,from,1,external,,0,",
    "src/lib/motion.js,14,30,javascript_typescript,popIn,calls,revert,1,unresolved,,0,",
  ])
    has(refs, row);
  // `Buffer.from` elsewhere is not the library's call.
  has(
    call("find_references", { symbol: "from" }),
    "src/lib/server/accounts.js,19,12,javascript_typescript,verifyPassword,calls,from,1,unresolved,,0,",
  );
  has(
    call("find_references", { symbol: "gsap" }),
    "src/lib/motion.js,1,8,javascript_typescript,motion,imports,gsap,1,unresolved,,0,",
  );
  // `use:popIn` lives in a .svelte file, which is unregistered: only the unit tests call it.
  const callers = call("find_callers", { function: "popIn" });
  assert.ok(!callers.includes("+layout.svelte"), callers);
  has(callers, "tests/motion.test.mjs,22,18,");
});

// Keep this test last: it adds control files to the temporary copy only and reindexes it.
test("GSAP 2 alias member calls are external even beside project `to`/`exportRoot`; their constructors are unresolved", () => {
  writeFileSync(
    join(project, "src/lib/gsap-legacy-control.js"),
    `import { TweenMax, TweenLite, TimelineMax, TimelineLite } from "gsap";
export function tweenMax(node) { TweenMax.to(node, {}); }
export function tweenLite(node) { TweenLite.to(node, {}); }
export function timelineMax() { TimelineMax.exportRoot(); }
export function timelineLite() { TimelineLite.exportRoot(); }
export function newTimelineMax() { return new TimelineMax(); }
export function newTimelineLite() { return new TimelineLite(); }
`,
  );
  // Same names as the library methods, so a link to a project definition would be possible.
  writeFileSync(
    join(project, "src/lib/gsap-legacy-decoy.js"),
    "export function to() {}\nexport function exportRoot() {}\n",
  );
  run("init");
  const row = (line, column, from, to, resolution) =>
    `src/lib/gsap-legacy-control.js,${line},${column},javascript_typescript,` +
    `${from},calls,${to},1,${resolution},,0,`;
  for (const [from, line, column, to, resolution] of [
    ["tweenMax", 2, 43, "to", "external"],
    ["tweenLite", 3, 45, "to", "external"],
    ["timelineMax", 4, 45, "exportRoot", "external"],
    ["timelineLite", 5, 47, "exportRoot", "external"],
    ["newTimelineMax", 6, 47, "TimelineMax", "unresolved"],
    ["newTimelineLite", 7, 48, "TimelineLite", "unresolved"],
  ])
    has(
      call("find_calls", { function: from }),
      row(line, column, from, to, resolution),
    );
  // `find_callers` matches by name, so it lists the external rows too; the empty
  // `candidates,targets` columns (0 and nothing) show they link to no definition.
  for (const [name, rows] of [
    ["to", [row(2, 43, "tweenMax", "to", "external")]],
    ["exportRoot", [row(4, 45, "timelineMax", "exportRoot", "external")]],
  ]) {
    has(call("find_symbol", { name }), "src/lib/gsap-legacy-decoy.js,");
    const callers = call("find_callers", { function: name });
    rows.forEach((expected) => has(callers, expected));
    assert.ok(!callers.includes(",resolved,"), callers);
  }
  // No project symbol carries an alias name.
  for (const name of ["TweenMax", "TweenLite", "TimelineMax", "TimelineLite"])
    assert.match(call("find_symbol", { name }), /No symbol named/);
  for (const [symbol, line, column] of [
    ["matchMedia", 10, 19],
    ["from", 12, 10],
  ])
    has(
      call("find_references", { symbol }),
      `src/lib/motion.js,${line},${column},javascript_typescript,popIn,calls,${symbol},1,external,,0,`,
    );
});
