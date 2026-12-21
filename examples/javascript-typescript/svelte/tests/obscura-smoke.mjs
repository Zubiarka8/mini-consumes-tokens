// Responsive smoke over CDP against a per-run `obscura serve` (not part of `npm test`).
// Usage: npm run seed -- <password> && npm run build && npm run preview -- --port 5188, then
//        node tests/obscura-smoke.mjs http://localhost:5188 <password>
// Use the production build: in dev, `use:enhance` checks `form.method`, which
// Obscura does not reflect.
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [
  base = "http://localhost:5188",
  password = process.env.STORE_SEED_PASSWORD,
] = process.argv.slice(2);
const WIDTHS = [360, 768, 1024, 1440, 1920];
const PAGES = [
  "/",
  "/products/compact-tent",
  "/cart",
  "/account",
  "/orders",
  "/orders/1",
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

// Sign in once as the seeded customer and put something in the cart.
await open("/login");
await evaluate(`(async () => {
  const body = new URLSearchParams({ email: 'customer@example.test',
    password: ${JSON.stringify(password)} });
  await fetch('/login', { method: 'POST', body, redirect: 'manual' });
  await fetch('/products/compact-tent?/addToCart', { method: 'POST',
    body: new URLSearchParams({ productId: '9' }), headers: { 'x-sveltekit-action': 'true' } });
})()`);

const PROBE = `(() => {
  const w = innerWidth, doc = document.documentElement;
  const visible = (el) => el && getComputedStyle(el).display !== 'none'
    && el.getBoundingClientRect().width > 0;
  const controls = [...document.querySelectorAll(
    'main button, main a.btn, main a.btn-ghost, ' +
    'main input:not([type=hidden]), main select',
  )].filter(visible);
  const main = document.querySelector('main');
  return {
    styled:
      getComputedStyle(document.querySelector('.btn, .btn-ghost'))
        .backgroundColor !== 'rgba(0, 0, 0, 0)'
      || getComputedStyle(document.querySelector('.btn-ghost'))
        .borderTopWidth !== '0px',
    text: main.textContent, cards: main.querySelectorAll('article').length,
    viewport: w,
      signedIn: Boolean(document.querySelector('form[action="/logout"]')), title: document.title,
    overflow: doc.scrollWidth > w,
    menuButton: visible(
      [...document.querySelectorAll('header button')]
        .find((b) => b.textContent.trim() === 'Menu'),
    ),
    navVisible: visible(document.getElementById('site-nav')),
    mainWidth: Math.round(main.getBoundingClientRect().width),
    minFont: Math.min(
      ...[...main.querySelectorAll('p, a, label, td, li')]
        .filter(visible)
        .map((el) => parseFloat(getComputedStyle(el).fontSize)),
    ),
    smallControls: controls.filter((el) =>
      el.getBoundingClientRect().height < 32 && el.type !== 'checkbox').length,
    widestImage: Math.max(0,
      ...[...main.querySelectorAll('img')].filter(visible).map((img) =>
        Math.round(img.getBoundingClientRect().right))),
    tablesScroll: [...main.querySelectorAll('table')].every((t) => ['auto',
      'scroll'].includes(getComputedStyle(t.parentElement).overflowX)
      || t.parentElement.scrollWidth <= t.parentElement.clientWidth),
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
    if (
      width < 768
        ? !r.menuButton || r.navVisible
        : r.menuButton || !r.navVisible
    )
      problems.push("nav state");
    if (r.mainWidth > 1152) problems.push(`main ${r.mainWidth}px wide`);
    if (r.minFont < 12) problems.push(`font ${r.minFont}px`);
    if (r.smallControls)
      problems.push(`${r.smallControls} controls under 32px`);
    if (r.widestImage > width) problems.push("image wider than viewport");
    if (!r.tablesScroll) problems.push("table overflows without a scroller");
    if (!r.styled) problems.push("Tailwind styles missing");
    if (path === "/" && r.cards !== 6)
      problems.push(`${r.cards} product cards`);
    if (path === "/cart" && !r.text.includes("Compact Tent"))
      problems.push("cart line missing");
    if (path === "/orders/1" && !r.text.includes("Delivered"))
      problems.push("order status missing");
    if (
      path !== "/" &&
      path !== "/products/compact-tent" &&
      path !== "/membership" &&
      !r.signedIn
    )
      problems.push("not signed in");
    console.log(
      `${width}px ${path.padEnd(24)} ` +
        `${problems.length ? `FAIL ${problems.join("; ")}` : "ok"} ` +
        `(main ${r.mainWidth}px, min font ${r.minFont}px, ` +
        `cards ${r.cards}, "${r.title}")`,
    );
    if (problems.length) failures.push(`${width} ${path}`);
  }
}
// Real checkout through the cart form: the browser submits, SvelteKit redirects to the new order.
await page("Emulation.setDeviceMetricsOverride", {
  width: 360,
  height: 900,
  deviceScaleFactor: 1,
  mobile: true,
});
await open("/cart");
await evaluate(
  `(() => { const form = document.querySelector('form[action="?/checkout"]');
    form.querySelector('[name=card]').value = '4242424242424242';
    form.querySelector('button').click(); })()`,
);
for (
  let i = 0;
  i < 40 && !(await evaluate("location.search")).includes("placed");
  i += 1
)
  await sleep(150);
const placed = await evaluate(
  'location.pathname + location.search + " " + ' +
    'document.querySelector("[role=status]")?.textContent.trim()',
);
console.log(`checkout: ${placed}`);
if (!placed.includes("?placed=1")) failures.push("checkout");
socket.close();
console.log(
  failures.length
    ? `${failures.length} failing checks`
    : "all responsive checks passed",
);
process.exit(failures.length ? 1 : 0);
