// Responsive smoke over CDP against a per-run `obscura serve` (not part of `npm test`).
// Also submits invalid values at 360 px and checks the visible error text.
// Usage: STORE_DB=<tmp db> npm run seed -- --password <digits> &&
//        STORE_DB=<tmp db> PORT=4331 npm start, then
//        node tests/obscura-smoke.mjs http://127.0.0.1:4331 <digits>
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [
  base = "http://127.0.0.1:4331",
  password = process.env.STORE_DEMO_PASSWORD,
] = process.argv.slice(2);
const WIDTHS = [360, 768, 1024, 1440, 1920];
const PAGES = [
  "/",
  "/products",
  "/products/enamel-mug",
  "/cart",
  "/checkout",
  "/account",
  "/orders",
  "/favorites",
  "/membership",
];
const port = 9300 + Math.floor(Math.random() * 500);

const browser = spawn(
  "obscura",
  ["--allow-private-network", "serve", "--port", String(port)],
  { stdio: "ignore" },
);
process.on("exit", () => browser.kill());

let version;
for (let i = 0; i < 40 && !version; i += 1) {
  version = await fetch(`http://127.0.0.1:${port}/json/version`)
    .then((r) => r.json())
    .catch(() => sleep(250));
}
const socket = new WebSocket(version.webSocketDebuggerUrl);
await new Promise((resolve) =>
  socket.addEventListener("open", resolve, { once: true }),
);
let nextId = 0;
const pending = new Map();
socket.addEventListener("message", ({ data }) => {
  const message = JSON.parse(data);
  pending.get(message.id)?.(message);
});
function send(method, params = {}, sessionId) {
  const id = ++nextId;
  socket.send(JSON.stringify({ id, method, params, sessionId }));
  return new Promise((resolve, reject) =>
    pending.set(id, (m) =>
      m.error
        ? reject(new Error(`${method}: ${m.error.message}`))
        : resolve(m.result),
    ),
  );
}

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
async function open(path) {
  await page("Page.navigate", { url: base + path });
  for (
    let i = 0;
    i < 40 && (await evaluate("document.readyState")) !== "complete";
    i += 1
  )
    await sleep(100);
  await sleep(300);
}

// Sign in as a seeded customer through the real form endpoint and add one product to the cart.
await open("/products/enamel-mug");
await evaluate(`(async () => {
  await fetch('/account/login', { method: 'POST',
    body: new URLSearchParams({ email: 'alice@storefront.example',
  password: ${JSON.stringify(password)} }) });
  await fetch('/cart/add', { method: 'POST', body: new URLSearchParams({
    slug: 'enamel-mug', quantity: '1', next: '/cart' }) });
})()`);

const PROBE = `(() => {
  const w = innerWidth, doc = document.documentElement;
  const visible = (el) => el && getComputedStyle(el).display !== 'none'
    && el.getBoundingClientRect().width > 0;
  const main = document.querySelector('main');
  const controls = [...main.querySelectorAll('button, a.btn, input:not([type=hidden]), ' +
    'select')].filter(visible);
  const button = main.querySelector('.btn') || document.querySelector('.btn, .navbar-toggler');
  let focusRing = 'n/a';
  if (button) { button.focus(); const s = getComputedStyle(button);
    focusRing = s.boxShadow !== 'none' || s.outlineStyle !== 'none'; button.blur(); }
  return {
    bootstrap: getComputedStyle(document.querySelector('.container')).maxWidth !== 'none'
      || w < 576,
    text: main.textContent, viewport: w, title: document.title, overflow: doc.scrollWidth > w,
    signedIn: /sign out|log out/i.test(document.querySelector('header').textContent),
    toggler: visible(document.querySelector('.navbar-toggler')),
      navVisible: visible(document.getElementById('main-nav')),
    mainWidth: Math.round(main.getBoundingClientRect().width),
    minFont: Math.min(...[...main.querySelectorAll('p, a, label, td, li')]
      .filter(visible)
      .map((el) => parseFloat(getComputedStyle(el).fontSize))),
    smallControls: controls.filter((el) => el.getBoundingClientRect().height < 32
      && !['checkbox', 'radio'].includes(el.type)).length,
    widestImage: Math.max(0, ...[...main.querySelectorAll('img')]
      .filter(visible)
      .map((img) => Math.round(img.getBoundingClientRect().right))),
    tablesScroll: [...main.querySelectorAll('table')].every((t) => ['auto',
      'scroll'].includes(getComputedStyle(t.parentElement).overflowX)
    || t.parentElement.scrollWidth <= t.parentElement.clientWidth),
    focusRing,
  };
})()`;

const failures = [];
for (const width of WIDTHS) {
  await page("Emulation.setDeviceMetricsOverride", {
    width,
    height: 900,
    deviceScaleFactor: 1,
    mobile: width < 768,
  });
  for (const path of PAGES) {
    await open(path);
    const r = await evaluate(PROBE);
    const problems = [];
    if (r.viewport !== width) problems.push(`viewport ${r.viewport}`);
    if (r.overflow) problems.push("horizontal overflow");
    // navbar-expand-md: collapsed menu behind the toggler below 768 px, inline nav from 768 px.
    if (width < 768 ? !r.toggler || r.navVisible : r.toggler || !r.navVisible)
      problems.push("nav state");
    if (r.mainWidth > 1320) problems.push(`main ${r.mainWidth}px wide`);
    if (r.minFont < 12) problems.push(`font ${r.minFont}px`);
    if (r.smallControls)
      problems.push(`${r.smallControls} controls under 32px`);
    if (r.widestImage > width) problems.push("image wider than viewport");
    if (!r.tablesScroll) problems.push("table overflows without a scroller");
    if (!r.bootstrap) problems.push("Bootstrap styles missing");
    if (path === "/cart" && !r.text.includes("Enamel Mug"))
      problems.push("cart line missing");
    if (!r.signedIn) problems.push("not signed in");
    console.log(
      `${width}px ${path.padEnd(22)} ${
        problems.length ? `FAIL ${problems.join("; ")}` : "ok"
      } (main ${r.mainWidth}px,
      min font ${r.minFont}px, focus ring ${r.focusRing}, "${r.title}")`,
    );
    if (problems.length) failures.push(`${width} ${path}`);
  }
}
// Forms at 360 px: invalid values show visible, accessible errors; fixing them succeeds.
await page("Emulation.setDeviceMetricsOverride", {
  width: 360,
  height: 900,
  deviceScaleFactor: 1,
  mobile: true,
});
const formProblems = [];
const expect = (ok, label) => {
  console.log(`360px forms ${ok ? "ok  " : "FAIL"} ${label}`);
  if (!ok) formProblems.push(label);
};
await page("Network.clearBrowserCookies").catch(() => {});
await evaluate("fetch('/account/logout', { method: 'POST' })");

await open("/account/login");
await evaluate("document.querySelector('main form button').click()");
await sleep(400);
const login = await evaluate(`(() => ({
  email: document.getElementById('f-email-error').textContent,
  password: document.getElementById('f-password-error').textContent,
  invalid: document.getElementById('f-email').getAttribute('aria-invalid'),
  describedBy: document.getElementById('f-email').getAttribute('aria-describedby'),
  alert: document.querySelector('[role=alert]:not([hidden])')?.textContent.trim(),
  focused: document.activeElement.id,
}))()`);
expect(login.email === "Enter your email address.", "login email message");
expect(login.password === "Enter your password.", "login password message");
expect(
  login.invalid === "true" && login.describedBy === "f-email-error",
  "login aria attributes",
);
expect(
  login.alert === "Please fix the highlighted fields.",
  "login alert summary",
);
expect(login.focused === "f-email", "focus on first invalid field");

await evaluate(`(() => { const f = document.getElementById('f-email');
  f.value = 'alice@storefront.example'; f.dispatchEvent(new Event('input', { bubbles: true })); })()`);
const cleared = await evaluate(`({
  hidden: document.getElementById('f-email-error').hidden,
  summary: !document.querySelector('[data-summary]').hidden })`);
expect(
  cleared.hidden && cleared.summary,
  "editing clears the field error, summary stays for the other",
);

await evaluate(`(() => { const f = document.getElementById('f-password');
  f.value = 'abc'; f.dispatchEvent(new Event('input', { bubbles: true }));
  document.querySelector('main form button').click(); })()`);
await sleep(400);
expect(
  (
    await evaluate("document.getElementById('f-password-error').textContent")
  ).startsWith("Use digits 0-9 only"),
  "letters rejected with the rule",
);

await evaluate(`(() => { document.getElementById('f-password').value = '99999999';
  document.querySelector('main form button').click(); })()`);
await sleep(1200);
const generic = await evaluate(`({
  text: document.querySelector('[role=alert]')?.textContent.trim(),
  email: document.getElementById('f-email')?.value,
  password: document.getElementById('f-password')?.value })`);
expect(
  generic.text === "Email or password is incorrect.",
  "wrong password gets the generic message",
);
expect(
  generic.email === "alice@storefront.example" && generic.password === "",
  "email kept, password cleared",
);

await evaluate(`(() => { document.getElementById('f-password').value = ${JSON.stringify(password)};
  document.querySelector('main form button').click(); })()`);
await sleep(1500);
expect(
  (await evaluate("location.pathname")) === "/" &&
    /Log out/.test(
      await evaluate("document.querySelector('header').textContent"),
    ),
  "valid credentials sign in",
);

await open("/account/register");
await evaluate(`(() => { document.getElementById('f-name').value = 'Zed';
  document.getElementById('f-email').value = 'zed@@x';
  document.getElementById('f-password').value = '1234';
  document.querySelector('main form button').click(); })()`);
await sleep(400);
const register = await evaluate(`({
  email: document.getElementById('f-email-error').textContent,
  password: document.getElementById('f-password-error').textContent,
  kept: document.getElementById('f-name').value })`);
expect(
  register.email.startsWith("Enter an email address like"),
  "register email message",
);
expect(
  register.password === "Use at least 8 digits.",
  "register password length message",
);
expect(register.kept === "Zed", "register keeps the name");

await open("/products/enamel-mug");
const stepper = await evaluate(`(() => {
  const input = document.getElementById('quantity');
  const [minus, plus] = [input.previousElementSibling, input.nextElementSibling];
  const max = Number(input.dataset.max);
  const out = { buttons: [minus.textContent, plus.textContent], start: input.value };
  minus.click(); out.belowOne = input.value;
  plus.click(); plus.click(); out.afterTwo = input.value;
  input.value = String(max); plus.click(); out.cap = input.value; out.max = max;
  return out; })()`);
expect(
  stepper.buttons.join() === "\u2212,+" &&
    stepper.belowOne === "1" &&
    stepper.afterTwo === "3" &&
    stepper.cap === String(stepper.max),
  "quantity-field plugin steps, floors at 1 and caps at stock",
);

// Same-origin stock check: the button reads /stock/<slug> with $.getJSON and, when the request
// fails, leaves the page's own stock count in place.
await open("/products/enamel-mug");
await evaluate(`(() => {
  const input = document.getElementById('quantity');
  input.dataset.max = '1'; $(input).removeData('max');
  document.querySelector('form[action="/cart/add"] + p button').click(); })()`);
await sleep(600);
const stock = await evaluate(`({
  status: document.querySelector('[role=status]').textContent,
  badge: document.querySelector('.badge.text-bg-success').textContent.trim(),
  cap: $('#quantity').data('max'),
  form: document.querySelector('form[action="/cart/add"]').method })`);
expect(
  stock.status === `${stock.cap} in stock right now` &&
    stock.badge === `${stock.cap} in stock` &&
    stock.form === "post",
  "stock check reads the live stock and the cart form stays native",
);
await evaluate(`(() => {
  $.ajaxPrefilter((options) => { options.url = '/stock/no-such-thing'; });
  document.querySelector('form[action="/cart/add"] + p button').click(); })()`);
await sleep(600);
const failed = await evaluate(
  `document.querySelector('[role=status]').textContent`,
);
expect(
  failed === "Could not check stock. The count above is the last one shown.",
  "failed stock check keeps the loaded count and says so",
);

// Each successful stock result must move the cap, the stepper, the Add button and the badge
// together: reduced cap, sold out, restocked, and a field with no cap at all.
const level = async (stock, value) => {
  await evaluate(`(() => {
    $.getJSON = () => $.Deferred().resolve({ slug: 'enamel-mug', stock: ${stock} }).promise();
    document.getElementById('quantity').value = '${value}';
    document.querySelector('form[action="/cart/add"] + p button').click(); })()`);
  await sleep(150);
  return evaluate(`(() => {
    const input = document.getElementById('quantity');
    const add = document.querySelector('form[action="/cart/add"] button:not([type=button])');
    const badge = document.querySelector('[data-stock-badge]');
    const plus = input.nextElementSibling;
    const results = {};
    for (let i = 0; i < 6; i += 1) plus.click();
    results.afterPlus = input.value;
    input.previousElementSibling.click(); results.afterMinus = input.value;
    return { value: results, add: add.disabled, badge: badge.textContent.trim(),
      danger: badge.classList.contains('text-bg-danger'),
      status: document.querySelector('[role=status]').textContent }; })()`);
};
const reduced = await level(3, 5);
expect(
  reduced.status === "Only 3 in stock right now. Quantity set to 3." &&
    !reduced.add &&
    reduced.badge === "3 in stock" &&
    reduced.value.afterPlus === "3" &&
    reduced.value.afterMinus === "2",
  "reduced stock lowers the quantity and the stepper cap",
);
const soldOut = await level(0, 2);
expect(
  soldOut.status === "Out of stock right now." &&
    soldOut.add &&
    soldOut.danger &&
    soldOut.badge === "Out of stock" &&
    soldOut.value.afterPlus === "1",
  "sold out disables Add to cart and keeps the stepper at 1",
);
const restocked = await level(4, 1);
expect(
  restocked.status === "4 in stock right now" &&
    !restocked.add &&
    !restocked.danger &&
    restocked.badge === "4 in stock" &&
    restocked.value.afterPlus === "4" &&
    restocked.value.afterMinus === "3",
  "restock re-enables Add to cart and the stepper caps at the new stock",
);
// A failed refresh after a changed successful one keeps that result and says the count is the
// last one shown, not the one from page load.
const click = `document.querySelector('form[action="/cart/add"] + p button').click()`;
const snapshot = `(() => {
  const input = document.getElementById('quantity');
  const check = document.querySelector('form[action="/cart/add"] + p button');
  return { status: document.querySelector('[role=status]').textContent,
    badge: document.querySelector('[data-stock-badge]').textContent.trim(),
    add: document.querySelector('form[action="/cart/add"] button:not([type=button])').disabled,
    cap: $(input).data('max'), value: input.value,
    busy: check.getAttribute('aria-disabled'), calls: window.__calls || 0 }; })()`;
await evaluate(`(() => {
  $.getJSON = () => $.Deferred().reject().promise();
  document.getElementById('quantity').value = '2'; ${click}; })()`);
await sleep(150);
const afterFailure = await evaluate(snapshot);
expect(
  afterFailure.status ===
    "Could not check stock. The count above is the last one shown." &&
    afterFailure.badge === "4 in stock" &&
    !afterFailure.add &&
    afterFailure.cap === 4 &&
    afterFailure.value === "2" &&
    afterFailure.busy === null,
  "a failed refresh keeps the last successful result and its controls",
);

// Repeated clicks while a request is pending send one request; its answer is the one shown.
await evaluate(`(() => {
  window.__calls = 0; window.__pending = [];
  $.getJSON = () => { window.__calls += 1; const d = $.Deferred(); window.__pending.push(d);
    return d.promise(); };
  ${click}; ${click}; ${click}; })()`);
const pendingState = await evaluate(snapshot);
await evaluate(`window.__pending[0].resolve({ slug: 'enamel-mug', stock: 2 })`);
await sleep(150);
const settled = await evaluate(snapshot);
await evaluate(`${click}`);
const second = await evaluate(snapshot);
await evaluate(`window.__pending[1].resolve({ slug: 'enamel-mug', stock: 6 })`);
await sleep(150);
const last = await evaluate(snapshot);
expect(
  pendingState.calls === 1 &&
    pendingState.busy === "true" &&
    pendingState.status === "Checking stock\u2026" &&
    settled.calls === 1 &&
    settled.badge === "2 in stock" &&
    settled.cap === 2 &&
    settled.busy === null &&
    second.calls === 2 &&
    last.badge === "6 in stock" &&
    last.cap === 6,
  "repeated clicks send one request at a time and keep the latest answer",
);

const uncapped = await evaluate(`(() => {
  const input = document.getElementById('quantity');
  $(input).removeData('max').removeAttr('data-max'); input.value = '7';
  input.nextElementSibling.click(); return input.value; })()`);
expect(uncapped === "8", "a field without a cap is not capped by the stepper");

// Cart stock check (Axios, read-only): the real /stock answer is used first; the shortage and the
// failure are simulated by replacing axios.get in the page, because the demo data cannot change
// during the run. The cart itself is never modified.
await open("/cart");
const cartCheck = (mock) =>
  evaluate(`(async () => {
    ${mock}
    document.querySelector('table').closest('.table-responsive').nextElementSibling
      .querySelector('button').click();
    await new Promise((r) => setTimeout(r, 300));
    const button = document.querySelector('p > button');
    return { status: document.querySelector('p > [role=status]').textContent,
      busy: button.getAttribute('aria-disabled'),
      qty: document.querySelector('input[name=quantity]').value,
      methods: [...document.forms].map((f) => f.method).join() }; })()`);
const cartReal = await cartCheck("");
expect(
  cartReal.status === "Everything in your cart is in stock." &&
    cartReal.busy === null &&
    cartReal.qty === "1",
  "cart stock check reads the real /stock answer and changes nothing",
);
const cartShort = await cartCheck(
  "axios.get = () => Promise.resolve({ data: { stock: 0 } });",
);
expect(
  cartShort.status ===
    "Not enough stock for: Enamel Mug (0 in stock, 1 in cart)." &&
    cartShort.qty === "1" &&
    cartShort.methods === cartReal.methods,
  "cart stock check names the short line and leaves the native forms alone",
);
const cartFailed = await cartCheck(
  "axios.get = () => Promise.reject(new Error('offline'));",
);
expect(
  cartFailed.status === "Could not check stock. Your cart is unchanged." &&
    cartFailed.busy === null &&
    cartFailed.qty === "1",
  "a failed cart stock check says so and re-enables the button",
);

// Stalled request (simulated): Obscura's XMLHttpRequest ignores `timeout`, so the real Axios timeout
// cannot fire here (it is proven against a stalled local server in `npm test`). This mock never
// answers and rejects only after the `timeout` the script passes, as Axios does. It checks that
// the script bounds the request, shows the fallback status, releases the button and can retry.
await open("/cart");
const stalledClick = `document.querySelector('p > button').click()`;
const stalledState = `(() => ({
  status: document.querySelector('p > [role=status]').textContent,
  busy: document.querySelector('p > button').getAttribute('aria-disabled'),
  qty: document.querySelector('input[name=quantity]').value }))()`;
await evaluate(`(() => {
  window.__timeouts = [];
  const real = axios.get;
  axios.get = (url, config) => { window.__timeouts.push(config && config.timeout);
    return new Promise((_, reject) => setTimeout(
      () => reject(Object.assign(new Error('timeout'), { code: 'ECONNABORTED' })),
      config && config.timeout)); };
  window.__restore = () => { axios.get = real; };
  ${stalledClick}; })()`);
await sleep(1000);
const waiting = await evaluate(stalledState);
await sleep(5000);
const timedOut = await evaluate(stalledState);
const bounds = await evaluate("window.__timeouts.join()");
expect(
  waiting.status === "Checking stock\u2026" &&
    waiting.busy === "true" &&
    bounds === "5000" &&
    timedOut.status === "Could not check stock. Your cart is unchanged." &&
    timedOut.busy === null &&
    timedOut.qty === "1",
  "a stalled cart stock check is bounded, says so and releases the button",
);
await evaluate(`window.__restore(); ${stalledClick}`);
await sleep(800);
const retried = await evaluate(stalledState);
expect(
  retried.status === "Everything in your cart is in stock." &&
    retried.busy === null,
  "the cart stock check works again after a timeout (real /stock)",
);

// Checkout connection check (XMLHttpRequest, read-only GET /health): the first click uses the real
// request. The failure and the stall are simulated by replacing XMLHttpRequest in the page, because
// the server cannot be stopped during the run and Obscura's XMLHttpRequest ignores `timeout`; the
// fake stalls until the `timeout` the script set, then fires `ontimeout` as a browser does.
await open("/checkout");
const connState = `(() => {
  const button = document.querySelector('form[action="/checkout"] + p > button');
  return { status: document.querySelector('form + p > [role=status]').textContent,
    busy: button.getAttribute('aria-disabled'),
    key: document.querySelector('[name=idempotency_key]').value,
    action: document.querySelector('form[action="/checkout"]').method }; })()`;
const connClick = `document.querySelector('form[action="/checkout"] + p > button').click()`;
const connBefore = await evaluate(connState);
await evaluate(connClick);
await sleep(800);
const connReal = await evaluate(connState);
expect(
  connBefore.status === "" &&
    connReal.status === "The store is reachable." &&
    connReal.busy === null &&
    connReal.key === connBefore.key &&
    connReal.action === "post",
  "checkout connection check reads the real /health and leaves the order form alone",
);
await evaluate(`(() => {
  window.__RealXhr = XMLHttpRequest;
  window.XMLHttpRequest = function () {
    const x = { open() {}, send() { window.__sent = (window.__sent || 0) + 1;
      if (window.__mode === 'error') setTimeout(() => x.onerror(), 10);
      else setTimeout(() => x.ontimeout(), x.timeout); } };
    window.__timeouts = (window.__timeouts || []); 
    Object.defineProperty(x, 'timeout', { set(v) { window.__timeouts.push(v); this._t = v; },
      get() { return this._t; } });
    return x; };
  window.__mode = 'error'; ${connClick}; })()`);
await sleep(300);
const connFailed = await evaluate(connState);
await evaluate(`window.__mode = 'stall'; ${connClick}`);
await sleep(1000);
const connWaiting = await evaluate(connState);
await sleep(4600);
const connTimedOut = await evaluate(connState);
const connBounds = await evaluate("window.__timeouts.join()");
expect(
  connFailed.status ===
    "Could not reach the store. Your order has not been placed." &&
    connFailed.busy === null &&
    connWaiting.status === "Checking\u2026" &&
    connWaiting.busy === "true" &&
    connBounds === "5000,5000" &&
    connTimedOut.status === connFailed.status &&
    connTimedOut.busy === null,
  "a failed or stalled checkout connection check is bounded, says so and releases the button",
);
await evaluate(`window.XMLHttpRequest = window.__RealXhr; ${connClick}`);
await sleep(800);
expect(
  (await evaluate(connState)).status === "The store is reachable.",
  "the checkout connection check works again after a timeout (real /health)",
);

socket.close();
const total = failures.length + formProblems.length;
console.log(
  total ? `${total} failing checks` : "all responsive and forms checks passed",
);
process.exit(total ? 1 : 0);
