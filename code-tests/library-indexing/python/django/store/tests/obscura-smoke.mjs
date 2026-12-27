// Responsive smoke and 360 px purchase flow over CDP against a per-run `obscura serve` (not part of the Django tests).
// Usage: export STORE_DB_PATH=/tmp/django-smoke.sqlite3
//        python manage.py migrate
//        python manage.py seed_store --password <pw>
//        DJANGO_DEBUG=1 python manage.py runserver 127.0.0.1:8792 --noreload
//        node tests/obscura-smoke.mjs http://127.0.0.1:8792 <pw>
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [
  base = "http://127.0.0.1:8792",
  password = process.env.STORE_DEMO_PASSWORD,
] = process.argv.slice(2);
const WIDTHS = [360, 768, 1024, 1440, 1920];
const PAGES = [
  "/products/",
  "/products/enamel-mug/",
  "/products/favorites/",
  "/cart/",
  "/checkout/",
  "/account/",
  "/orders/",
  "/memberships/",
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
async function until(expression, tries = 40) {
  for (let i = 0; i < tries; i += 1) {
    // A form submission replaces the page; an evaluate during that swap counts as "not yet".
    if (await evaluate(expression).catch(() => false)) return true;
    await sleep(150);
  }
  return false;
}
// Server-rendered pages: wait for the document and its heading.
async function open(path) {
  await page("Page.navigate", { url: base + path });
  await until(
    `document.readyState === "complete" && !!document.querySelector("main h1")`,
  );
  await sleep(200);
}
const viewport = (width) =>
  page("Emulation.setDeviceMetricsOverride", {
    width,
    height: 900,
    deviceScaleFactor: 1,
    mobile: width < 992,
  });
// Set the value and fire `input`, which is the event v-model listens to.
const fill = (selector, value) =>
  evaluate(
    `(() => {
      const el = document.querySelector(${JSON.stringify(selector)});
      el.focus();
      el.value = ${JSON.stringify(value)};
      el.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    })()`,
  );
const click = (expression) =>
  evaluate(
    `(() => { const el = ${expression}; el.focus(); el.click(); return true; })()`,
  );

const failures = [];
const step = (name, ok, detail = "") => {
  console.log(`flow ${name.padEnd(34)} ${ok ? "ok" : "FAIL"} ${detail}`);
  if (!ok) failures.push(`flow ${name}`);
};

// Key flow at 360 px through the real UI: menu, log in, add to cart.
await viewport(360);
await open("/products/");
const toggler = 'document.querySelector(".navbar-toggler")';
step(
  "menu collapsed behind toggler",
  await evaluate(
    `getComputedStyle(document.getElementById("main-nav")).display === "none"`,
  ),
);
await click(toggler);
step(
  "toggler opens menu",
  await until(
    `getComputedStyle(document.getElementById("main-nav")).display !== "none"
      && ${toggler}.getAttribute("aria-expanded") === "true"`,
  ),
);
await click(
  `[...document.querySelectorAll("#main-nav a")].find((a) => a.textContent.trim() === "Log in")`,
);
step(
  "menu link routes to login",
  await until(
    `location.pathname === "/login/" && !!document.querySelector("main input[name=username]")`,
  ),
);
step(
  "menu closes after navigation",
  await evaluate(
    `getComputedStyle(document.getElementById("main-nav")).display === "none"`,
  ),
);
await fill("main input[name=username]", "alice");
await fill("main input[name=password]", password);
await click(`document.querySelector("main form button[type=submit]")`);
step(
  "log in through the form",
  await until(
    `location.pathname !== "/login/" && /alice/.test(document.querySelector("header").textContent)`,
  ),
);
await open("/products/enamel-mug/");
await click(
  `[...document.querySelectorAll("main button")].find((b) => /add to cart/i.test(b.textContent))`,
);
step(
  "add to cart",
  await until(
    `/Cart \\(1\\)/.test(document.querySelector("header").textContent)`,
  ),
  await evaluate(
    `document.querySelector("main [role=status]")?.textContent ?? ""`,
  ),
);

const PROBE = `(() => {
  const w = innerWidth, doc = document.documentElement;
  const visible = (el) =>
    el
    && getComputedStyle(el).display !== "none"
    && el.getBoundingClientRect().width > 0;
  const main = document.querySelector("main");
  const controls = [
    ...document.querySelectorAll(
      "main button, main a.btn, main input:not([type=hidden]), main select, header button",
    ),
  ].filter(visible);
  const button = main.querySelector(".btn") || document.querySelector(".navbar-toggler");
  button.focus();
  const style = getComputedStyle(button);
  const focusRing = style.boxShadow !== "none" || style.outlineStyle !== "none";
  button.blur();
  return {
    bootstrap:
      getComputedStyle(document.querySelector("header")).display === "flex"
      && getComputedStyle(document.querySelector(".navbar-toggler")).borderTopStyle === "solid",
    text: main.textContent,
    viewport: w,
    overflow: doc.scrollWidth > w,
    heading: main.querySelector("h1")?.textContent,
    signedIn: /Log out/.test(document.querySelector("header").textContent),
    toggler: visible(document.querySelector(".navbar-toggler")),
    navVisible: visible(document.getElementById("main-nav")),
    mainWidth: Math.round(main.getBoundingClientRect().width),
    minFont: Math.min(
      ...[...main.querySelectorAll("p, a, label, td, li")]
        .filter(visible)
        .map((el) => parseFloat(getComputedStyle(el).fontSize)),
    ),
    smallControls: controls
      .filter((el) => el.getBoundingClientRect().height < 32 && !["checkbox", "radio"].includes(el.type))
      .map((el) => el.textContent.trim() || el.name),
    widestImage: Math.max(
      0,
      ...[...main.querySelectorAll("img")]
        .filter(visible)
        .map((img) => Math.round(img.getBoundingClientRect().right)),
    ),
    tablesScroll: [...main.querySelectorAll("table")].every((t) =>
      ["auto", "scroll"].includes(getComputedStyle(t.parentElement).overflowX),
    ),
    cards: main.querySelectorAll(".grid > .card").length,
    focusRing,
  };
})()`;

for (const width of WIDTHS) {
  await viewport(width);
  for (const path of PAGES) {
    await open(path);
    const r = await evaluate(PROBE);
    const problems = [];
    if (r.viewport !== width) problems.push(`viewport ${r.viewport}`);
    if (r.overflow) problems.push("horizontal overflow");
    // navbar-expand-lg: collapsed menu behind the toggler below 992 px, inline nav from 992 px.
    if (width < 992 ? !r.toggler || r.navVisible : r.toggler || !r.navVisible)
      problems.push("nav state");
    if (r.mainWidth > 1152) problems.push(`main ${r.mainWidth}px wide`);
    if (r.minFont < 12) problems.push(`font ${r.minFont}px`);
    if (r.smallControls.length)
      problems.push(`controls under 32px: ${r.smallControls.join(", ")}`);
    if (r.widestImage > width) problems.push("image wider than viewport");
    if (!r.tablesScroll) problems.push("table without a scroller");
    if (!r.bootstrap) problems.push("Bootstrap styles missing");
    if (!r.focusRing) problems.push("no focus style");
    if (!r.signedIn) problems.push("not signed in");
    if (path === "/products/" && r.cards < 6)
      problems.push(`${r.cards} product cards`);
    if (path === "/cart/" && !r.text.includes("Enamel Mug"))
      problems.push("cart line missing");
    const verdict = problems.length ? `FAIL ${problems.join("; ")}` : "ok";
    const details = `main ${r.mainWidth}px, min font ${r.minFont}px, h1 "${r.heading}"`;
    console.log(`${width}px ${path.padEnd(22)} ${verdict} (${details})`);
    if (problems.length) failures.push(`${width} ${path}`);
  }
}

// Checkout at 360 px through the real form with the simulated test card.
await viewport(360);
await open("/checkout/");
step(
  "default address preselected",
  await until(
    `!!document.querySelector("main select[name=address] option:checked")`,
  ),
);
await fill("main input[name=card_number]", "4242 4242 4242 4242");
await click(
  `[...document.querySelectorAll("main form button[type=submit]")].at(-1)`,
);
const placed = await until(`/^\\/orders\\/./.test(location.pathname)`);
step(
  "checkout with the test card",
  placed,
  await evaluate(
    `location.pathname + " " + (document.querySelector("main [role=status], main [role=alert]")?.textContent ?? "")`,
  ),
);
if (placed) {
  const r = await evaluate(PROBE);
  step(
    "order page fits 360 px",
    !r.overflow && r.widestImage <= 360,
    `h1 "${r.heading}"`,
  );
}
socket.close();
console.log(
  failures.length
    ? `${failures.length} failing checks`
    : "all responsive and flow checks passed",
);
process.exit(failures.length ? 1 : 0);
