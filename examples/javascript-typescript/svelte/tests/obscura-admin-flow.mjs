// 360 px admin + customer flow over CDP against a per-run `obscura serve` (not part of `npm test`).
// Usage: STORE_DB=<file> npm run seed -- <password> && npm run build &&
// STORE_DB=<file> npm run preview -- --port 5188, then
//        node tests/obscura-admin-flow.mjs http://localhost:5188 <password> <file>
// Use the production build: in dev, `use:enhance` checks `form.method`, which
// Obscura does not reflect.
import { spawn } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";

const [base, password, dbFile] = process.argv.slice(2);
const port = 9300 + Math.floor(Math.random() * 500);
const browser = spawn(
  "obscura",
  ["--allow-private-network", "serve", "--port", String(port)],
  { stdio: "ignore" },
);
process.on("exit", () => browser.kill());

let version;
for (let i = 0; i < 40 && !version; i += 1)
  version = await fetch(`http://127.0.0.1:${port}/json/version`)
    .then((r) => r.json())
    .catch(() => sleep(250));
const socket = new WebSocket(version.webSocketDebuggerUrl);
await new Promise((resolve) =>
  socket.addEventListener("open", resolve, { once: true }),
);
let nextId = 0;
const pending = new Map();
socket.addEventListener("message", ({ data }) => {
  const m = JSON.parse(data);
  pending.get(m.id)?.(m);
});
const send = (method, params = {}, sessionId) =>
  new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, (m) =>
      m.error
        ? reject(new Error(`${method}: ${m.error.message}`))
        : resolve(m.result),
    );
    socket.send(JSON.stringify({ id, method, params, sessionId }));
  });
const { targetId } = await send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await send("Target.attachToTarget", {
  targetId,
  flatten: true,
});
const page = (method, params) => send(method, params, sessionId);
const evaluate = async (expression) =>
  (
    await page("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    })
  ).result.value;
await page("Emulation.setDeviceMetricsOverride", {
  width: 360,
  height: 800,
  deviceScaleFactor: 2,
  mobile: true,
});

const results = [];
function record(step, ok, detail = "") {
  results.push(ok);
  console.log(`${ok ? "ok  " : "FAIL"} ${step}${detail ? ` (${detail})` : ""}`);
}
async function waitFor(expression, tries = 40) {
  for (let i = 0; i < tries; i += 1) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  return false;
}
async function open(path) {
  await page("Page.navigate", { url: base + path });
  await waitFor(
    `document.readyState === 'complete' && Boolean(document.querySelector('main'))`,
  );
  await sleep(300);
}
const text = () =>
  evaluate(`document.querySelector('main').textContent.replace(/\\s+/g, ' ')`);
// Fill named fields of the n-th form matching `selector`, then press its submit button like a user.
const submit = (selector, values, button = "button:not([type=button])") =>
  evaluate(`(() => {
  const form = document.querySelector(${JSON.stringify(selector)});
  for (const [name, value] of Object.entries(${JSON.stringify(values)})) {
    const field = form.querySelector('[name="' + name + '"]');
    if (field.type === 'checkbox') field.checked = Boolean(value); else field.value = value;
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  form.querySelector(${JSON.stringify(button)}).click();
})()`);
async function layout(step) {
  const r = await evaluate(`(() => {
    const visible = (el) => getComputedStyle(el).display !== 'none'
      && el.getBoundingClientRect().width > 0;
    const small = [...document.querySelectorAll(
      'main button, main a.btn, main a.btn-ghost, ' +
      'main input:not([type=hidden]):not([type=checkbox]), main select',
    )]
      .filter(visible).filter((el) =>
        el.getBoundingClientRect().height < 32).map((el) => el.name || el.textContent.trim());
    return { width: innerWidth,
      overflow: document.documentElement.scrollWidth > innerWidth, small };
  })()`);
  record(
    `${step}: 360 px layout`,
    r.width === 360 && !r.overflow && !r.small.length,
    `overflow ${r.overflow}, small controls [${r.small.join(", ")}]`,
  );
}
async function login(email) {
  await open("/login");
  await evaluate(`(async () => {
    await fetch('/logout', { method: 'POST', redirect: 'manual' });
    await fetch('/login', { method: 'POST',
      body: new URLSearchParams({ email: ${JSON.stringify(email)},
      password: ${JSON.stringify(password)} }), redirect: 'manual' });
  })()`);
}
const status = (path) =>
  evaluate(
    `fetch(${JSON.stringify(path)}, { redirect: 'manual' }).then((r) => r.status)`,
  );

// Permissions: customers and support cannot reach coupon or policy admin.
await login("customer@example.test");
record(
  "customer GET /admin/coupons is 403",
  (await status("/admin/coupons")) === 403,
);
await login("support@example.test");
record(
  "support GET /admin/policies is 403",
  (await status("/admin/policies")) === 403,
);
record("support GET /admin is 200", (await status("/admin")) === 200);

// Manager: coupon create with rejections, then edit.
await login("manager@example.test");
await open("/admin/coupons");
await layout("coupon list");
const coupon = {
  code: "mobile15",
  kind: "percent",
  amount: "15",
  startsAt: "2026-12-01",
  endsAt: "2026-11-30",
  minSubtotal: "0",
  usageLimit: "",
};
await submit('form[action="?/create"]', coupon);
record(
  "coupon end before start rejected",
  await waitFor(
    `document.body.textContent.includes('The end date must be on or after the start date.')`,
  ),
);
await layout("coupon form with errors");
await submit('form[action="?/create"]', {
  ...coupon,
  code: "welcome10",
  endsAt: "2027-01-31",
});
record(
  "duplicate coupon code rejected",
  await waitFor(
    `document.body.textContent.includes('Another coupon already uses this code.')`,
  ),
);
await submit('form[action="?/create"]', { ...coupon, endsAt: "2027-01-31" });
record(
  "coupon MOBILE15 created",
  await waitFor(
    `document.body.textContent.includes('Coupon MOBILE15 created.')
      && document.querySelector('table').textContent.includes('MOBILE15')`,
  ),
);
const editHref = await evaluate(
  `[...document.querySelectorAll('tr')].find((row) =>
    row.textContent.includes('SAVE5')).querySelector('a').getAttribute('href')`,
);
await open(editHref);
await layout("coupon edit");
await submit("main form", { kind: "fixed", amount: "8", minSubtotal: "20" });
record(
  "SAVE5 edited to €8 off from €20",
  await waitFor(
    `location.search.includes('saved=SAVE5')
      && document.querySelector('table').textContent.includes('€8.00')`,
  ),
);

// Manager: versioned return policy.
await open("/admin/policies");
await layout("policies");
await submit('form[action="?/publish"]', { windowDays: "0", feePercent: "60" });
record(
  "invalid policy rejected",
  await waitFor(
    `document.body.textContent.includes('Use a whole number of days from 1 to 365.')`,
  ),
);
await submit('form[action="?/publish"]', {
  windowDays: "30",
  feePercent: "10",
});
record(
  "duplicate of active policy rejected",
  await waitFor(
    `document.body.textContent.includes('The active policy already has these terms.')`,
  ),
);
await submit('form[action="?/publish"]', { windowDays: "21", feePercent: "5" });
record(
  "policy v3 published",
  await waitFor(`document.body.textContent.includes('Policy v3 published')`),
);

// Customer: apply the edited coupon, check out, request a partial return on the v2 order.
await login("customer@example.test");
await evaluate(
  `fetch('/products/enamel-mug?/addToCart', { method: 'POST',
    body: new URLSearchParams({ productId: '5', quantity: '2' }),
    headers: { 'x-sveltekit-action': 'true' } })`,
);
await open("/cart");
await submit('main form[method="GET"]', { coupon: "nope" });
record(
  "unknown coupon rejected",
  await waitFor(
    `document.body.textContent.includes('This coupon code does not exist.')`,
  ),
);
await submit('main form[method="GET"]', { coupon: "save5" });
record(
  "edited SAVE5 applied in cart",
  await waitFor(
    `document.body.textContent.includes('SAVE5 applied.')
      && document.body.textContent.includes('−€8.00')`,
  ),
  await evaluate(
    `location.search + ' | '
      + document.getElementById('coupon-status')?.textContent + ' | '
      + document.querySelector('aside dl')?.textContent.replace(/\\s+/g, ' ')`,
  ),
);
await layout("cart with coupon");
await submit('form[action="?/checkout"]', { card: "4242424242424242" });
record(
  "checkout with SAVE5 placed",
  await waitFor(
    `location.search.includes('placed=1') && document.body.textContent.includes('Discount −€8.00')`,
  ),
);
const newOrder = Number(await evaluate('location.pathname.split("/").pop()'));

await open("/orders/1");
await layout("delivered order");
await submit('form[action="?/requestReturn"]', {});
record(
  "empty return rejected",
  await waitFor(
    `document.body.textContent.includes('Choose at least one item to return.')`,
  ),
);
const firstLine = await evaluate(
  `document.querySelector('input[name^="line-"]').name`,
);
await submit('form[action="?/requestReturn"]', {
  [firstLine]: "1",
  reason: "Too many",
});
record(
  "partial return under v2 terms (10% fee)",
  await waitFor(
    `document.body.textContent.includes('Expected refund: 11.61 EUR')`,
  ),
);
await layout("order with return");

// Manager approves; the customer sees the refund.
await login("manager@example.test");
await open("/admin");
await submit('form[action="?/decide"]', {}, "button[value=approve]");
record(
  "return approved",
  await waitFor(`document.body.textContent.includes('approved.')`),
);
await login("customer@example.test");
await open("/orders/1");
record("refund shown on order", (await text()).includes("Refunded €11.61"));
socket.close();

// Persistence: read the database file directly.
const db = new DatabaseSync(dbFile, { readOnly: true });
const row = (sql, ...params) => ({ ...db.prepare(sql).get(...params) });
record(
  "coupons persisted",
  row("SELECT amount, min_subtotal_cents FROM coupons WHERE code = 'SAVE5'")
    .amount === 800 &&
    Boolean(row("SELECT 1 AS x FROM coupons WHERE code = 'MOBILE15'").x),
);
record(
  "policy snapshot kept",
  row("SELECT policy_id FROM orders WHERE id = 1").policy_id === 2 &&
    row("SELECT policy_id FROM orders WHERE id = ?", newOrder).policy_id === 3,
);
record(
  "refund persisted",
  row("SELECT refunded_cents FROM orders WHERE id = 1").refunded_cents ===
    1161 &&
    row("SELECT stock FROM products WHERE slug = 'dot-grid-notebook'").stock ===
      39,
);
const failed = results.filter((ok) => !ok).length;
console.log(
  failed ? `${failed} failing steps` : `all ${results.length} steps passed`,
);
process.exit(failed ? 1 : 0);
