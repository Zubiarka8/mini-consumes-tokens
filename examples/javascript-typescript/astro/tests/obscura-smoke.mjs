// Responsive smoke over CDP against a per-run `obscura serve` (not part of `npm test`).
// Usage: STORE_DB_PATH=<tmp db> npm run seed -- --password <pw> && npm run build &&
//        STORE_DB_PATH=<tmp db> HOST=127.0.0.1 PORT=4321 npm start, then
//        node tests/obscura-smoke.mjs http://127.0.0.1:4321 <pw>
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [
  base = "http://127.0.0.1:4321",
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
  const productId = document.querySelector('input[name=product_id]').value;
  await fetch('/account/login', { method: 'POST',
    body: new URLSearchParams({ email: 'alice@example.test',
  password: ${JSON.stringify(password)} }) });
  await fetch('/cart', { method: 'POST', body: new URLSearchParams({ intent: 'add',
    product_id: productId, quantity: '1', next: '/cart' }) });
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
socket.close();
console.log(
  failures.length
    ? `${failures.length} failing checks`
    : "all responsive checks passed",
);
process.exit(failures.length ? 1 : 0);
