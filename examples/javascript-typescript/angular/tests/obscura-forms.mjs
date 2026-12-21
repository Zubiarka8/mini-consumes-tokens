// Form error feedback at 360 CSS px over CDP against a per-run `obscura serve` (not part of
// `npm test`).
// Usage: same server as tests/obscura-smoke.mjs, then node tests/obscura-forms.mjs
// http://127.0.0.1:8791 <seeded digits password>
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [
  base = "http://127.0.0.1:8791",
  password = process.env.STORE_DEMO_PASSWORD,
] = process.argv.slice(2);
const WIDTHS = [360, 768, 1024, 1440, 1920];
const PAGES = [
  "/",
  "/products/enamel-mug",
  "/favorites",
  "/cart",
  "/checkout",
  "/account",
  "/orders",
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
async function until(expression, tries = 40) {
  for (let i = 0; i < tries; i += 1) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  return false;
}
// The Angular app renders after its API calls; wait for a page heading and no loading status.
async function open(path) {
  await page("Page.navigate", { url: base + path });
  await until(
    `document.readyState === "complete" && !!document.querySelector("main h1") && ` +
      `!/Loading/.test(document.querySelector("main").textContent)`,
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
// Angular renders after the event task, so give it a moment before the page is inspected.
const fill = async (selector, value) => {
  const done = await evaluate(
    `(() => { const el = document.querySelector(${JSON.stringify(selector)}); el.focus();
      el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event("input",
    { bubbles: true })); return true; })()`,
  );
  await sleep(100);
  return done;
};
const click = (expression) =>
  evaluate(
    `(() => { const el = ${expression}; el.focus(); el.click(); return true; })()`,
  );

// Makes matching API calls fail like a dropped connection until `restoreFetch` runs.
const failFetch = (condition) =>
  evaluate(
    `(() => { window.__fetch ??= window.fetch; window.fetch = (url, options = {}) =>
      (${condition})(String(url), options.method ?? "GET")
        ? Promise.reject(new TypeError("offline")) : window.__fetch(url, options); return true; })()`,
  );
const restoreFetch = () =>
  evaluate(`(() => { window.fetch = window.__fetch; return true; })()`);

const failures = [];
const step = (name, ok, detail = "") => {
  console.log(`${name.padEnd(48)} ${ok ? "ok" : "FAIL"} ${detail}`);
  if (!ok) failures.push(name);
};

// What a sighted user sees for one field: its visible error text, and how assistive tech is
// pointed at it.
const fieldState = (id) =>
  evaluate(`(() => {
    const input = document.getElementById(${JSON.stringify(id)});
    const error = document.getElementById(${JSON.stringify(id)} + "-error");
    const shown = error && error.getBoundingClientRect().height > 0
      && getComputedStyle(error).display !== "none";
    return { text: shown ? error.textContent.trim() : "",
      invalid: input.getAttribute("aria-invalid"),
      describedBy: (input.getAttribute("aria-describedby")
        || "").split(" ").includes(${JSON.stringify(id)} + "-error"),
      value: input.value, focused: document.activeElement === input };
  })()`);
const alertText = () =>
  evaluate(
    `(() => { const a = document.querySelector("main [role=alert]"); return a && ` +
      `a.getBoundingClientRect().height > 0 ? a.textContent.trim() : ""; })()`,
  );
const submit = () =>
  click(`document.querySelector("main form button[type=submit]")`);
const expect = (name, actual, expected) =>
  step(
    name,
    JSON.stringify(actual) === JSON.stringify(expected),
    JSON.stringify(actual),
  );

await viewport(360);
await open("/login");
await submit();
await sleep(300);
expect(
  "empty login: summary",
  await alertText(),
  "Please fix the highlighted fields.",
);
expect("empty login: email", await fieldState("login-email"), {
  text: "Enter your email address.",
  invalid: "true",
  describedBy: true,
  value: "",
  focused: true,
});
expect(
  "empty login: password",
  (await fieldState("login-password")).text,
  "Enter your password.",
);
await fill("#login-email", "randomuser");
expect(
  "editing clears the stale email error",
  (await fieldState("login-email")).text,
  "",
);
expect(
  "other field error stays",
  (await fieldState("login-password")).text,
  "Enter your password.",
);
await fill("#login-password", "abc 123!");
await submit();
await sleep(300);
expect(
  "malformed email",
  (await fieldState("login-email")).text,
  "Enter an email address like name@example.com.",
);
expect(
  "letters in password",
  (await fieldState("login-password")).text,
  "Use digits 0-9 only, with no letters, spaces or symbols.",
);
await fill("#login-email", "nobody@example.com");
await fill("#login-password", "12345678");
expect("summary clears once every field is corrected", await alertText(), "");
await submit();
await until(
  `/incorrect/.test(document.querySelector("main [role=alert]")?.textContent ?? "")`,
);
expect(
  "unknown account: generic alert",
  await alertText(),
  "Email or password is incorrect.",
);
const afterUnknown = await fieldState("login-email");
expect(
  "unknown account: no field blamed, email kept",
  [afterUnknown.text, afterUnknown.invalid, afterUnknown.value],
  ["", "false", "nobody@example.com"],
);
expect(
  "unknown account: password cleared, still on /login",
  [
    (await fieldState("login-password")).value,
    await evaluate("location.pathname"),
  ],
  ["", "/login"],
);
await fill("#login-email", "alice@storefront.example");
await fill("#login-password", "11111111");
await submit();
await until(
  `/incorrect/.test(document.querySelector("main [role=alert]")?.textContent ?? "")`,
);
expect(
  "wrong password: same generic alert",
  await alertText(),
  "Email or password is incorrect.",
);
await fill("#login-password", password);
await submit();
step(
  "corrected login succeeds",
  await until(
    `location.pathname !== "/login" && /Alice/.test(document.querySelector("header").textContent)`,
  ),
);

await open("/register");
await fill("#register-name", "Dee");
await fill("#register-email", "dee.digits@example.com");
await fill("#register-password", "abcd1234");
await submit();
await sleep(300);
expect("register: letters rejected", await fieldState("register-password"), {
  text: "Use digits 0-9 only, with no letters, spaces or symbols.",
  invalid: "true",
  describedBy: true,
  value: "abcd1234",
  focused: true,
});
expect(
  "register: hint stays visible",
  await evaluate(
    `document.getElementById("register-password-hint")?.textContent.trim()`,
  ),
  "8 to 64 digits (0-9). This local demo accepts digits only.",
);
expect(
  "register: masked numeric input",
  await evaluate(
    `[document.getElementById("register-password").type, ` +
      `document.getElementById("register-password").getAttribute("inputmode")]`,
  ),
  ["password", "numeric"],
);
await fill("#register-password", "0001234");
await submit();
await sleep(300);
expect(
  "register: 7 digits rejected",
  (await fieldState("register-password")).text,
  "Use at least 8 digits.",
);
await fill("#register-password", "00012345");
await submit();
step(
  "register: corrected digits succeed",
  await until(
    `location.pathname === "/account" && /Dee/.test(document.querySelector("header").textContent)`,
  ),
);
// Address form on /account (the registration above signed Dee in).
for (const [field, value] of [
  ["label", "Home"],
  ["full_name", "Dee Digits"],
  ["line1", "Calle Mayor 1"],
  ["city", "Bilbao"],
  ["postal_code", "!!"],
]) {
  await fill(`#address-${field}`, value);
}
const addAddress =
  `[...document.querySelectorAll("main form button[type=submit]")].find((b) => ` +
  `/Add address/.test(b.textContent))`;
await click(addAddress);
await sleep(300);
expect("address: bad postal code", await fieldState("address-postal_code"), {
  text: "Use 2 to 10 letters, digits, spaces or hyphens.",
  invalid: "true",
  describedBy: true,
  value: "!!",
  focused: true,
});
expect(
  "address: other input kept",
  (await fieldState("address-city")).value,
  "Bilbao",
);
await fill("#address-postal_code", "48001");
await click(addAddress);
step(
  "address: corrected form saves",
  await until(
    `/Calle Mayor 1/.test(document.querySelector("main").textContent)`,
  ),
);

// The remaining writable forms, each submitted invalid and then corrected at 360 px.
const button = (pattern) =>
  `[...document.querySelectorAll("main button")]
    .find((b) => ${pattern}.test(b.textContent.trim()))`;
const mainText = (pattern) =>
  until(`${pattern}.test(document.querySelector("main").textContent)`);
// Quantity inputs in the cart save on `change`, like a real blur after typing.
const change = (selector, value) =>
  evaluate(
    `(() => { const el = document.querySelector(${JSON.stringify(selector)}); el.focus();
      el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event("input",
    { bubbles: true })); el.dispatchEvent(new Event("change", { bubbles: true })); return true;
    })()`,
  );
const signInAs = (email) =>
  evaluate(
    `(async () => { const json = { "Content-Type": "application/json" };
      await fetch("/api/logout", { method: "POST", headers: json, body: "{}" });
      return (await fetch("/api/login", { method: "POST", headers: json,
        body: JSON.stringify({ email: ${JSON.stringify(email)},
      password: ${JSON.stringify(password)} }) })).status; })()`,
  );
const invalidField = async (name, id, text) => {
  await sleep(300);
  const state = await fieldState(id);
  expect(
    name,
    [state.text, state.invalid, state.describedBy, state.focused],
    [text, "true", true, true],
  );
};

await fill("#profile-name", "  ");
await click(button("/^Save$/"));
await invalidField("profile: blank name", "profile-name", "Enter your name.");
await fill("#profile-name", "Dee Digits");
await click(button("/^Save$/"));
step("profile: corrected name saves", await mainText("/Profile saved/"));

await open("/products/enamel-mug");
await fill("#product-quantity", "1.5");
await click(button("/Add to cart/"));
await invalidField(
  "product: fractional quantity",
  "product-quantity",
  "Enter a whole number, like 2.",
);
await fill("#product-quantity", "1");
await click(button("/Add to cart/"));
step("product: corrected quantity adds", await mainText("/Added 1/"));

await open("/cart");
await change("#qty-enamel-mug", "1.5");
await invalidField(
  "cart: fractional line quantity",
  "qty-enamel-mug",
  "Enter a whole number, like 2.",
);
await change("#qty-enamel-mug", "2");
await sleep(400);
expect(
  "cart: corrected quantity saves",
  [
    (await fieldState("qty-enamel-mug")).text,
    (await fieldState("qty-enamel-mug")).value,
  ],
  ["", "2"],
);
await failFetch(`(url, method) => method === "DELETE"`);
await click(button("/^Remove$/"));
await sleep(300);
expect(
  "cart: failed remove is announced",
  await alertText(),
  "Cannot reach the store. Check your connection and try again.",
);
await restoreFetch();
await fill("#coupon", "bad code!");
await click(button("/^Apply$/"));
await invalidField(
  "coupon: malformed code",
  "coupon",
  "Coupon codes are up to 32 letters, digits or hyphens.",
);
await fill("#coupon", "NOPE");
await click(button("/^Apply$/"));
await until(
  `/does not exist/.test(document.getElementById("coupon-error")?.textContent ?? "")`,
);
expect(
  "coupon: unknown code is a field error",
  [(await fieldState("coupon")).text, await alertText()],
  ["This coupon code does not exist.", "The coupon was not applied."],
);
await fill("#coupon", "WELCOME10");
step(
  "coupon: editing clears the stale coupon error",
  (await fieldState("coupon")).text === "",
);
await click(button("/^Apply$/"));
step(
  "coupon: corrected code applies",
  await mainText("/Coupon WELCOME10 applied/"),
);

await open("/checkout");
await fill("#checkout-card", "4242");
await click(button("/Place order/"));
await invalidField(
  "checkout: short card",
  "checkout-card",
  "Enter the 16 digits of the card; spaces are allowed.",
);
await fill("#checkout-card", "4000 0000 0000 0002");
await click(button("/Place order/"));
await until(
  `/declined/.test(document.getElementById("checkout-card-error")?.textContent ?? "")`,
);
expect(
  "checkout: decline shown on the card and in the alert",
  [(await fieldState("checkout-card")).text, await alertText()],
  ["This card was declined. Use a different card.", "The card was declined."],
);
await fill("#checkout-card", "4242 4242 4242 4242");
// The order is created even when the cart refresh afterwards fails.
await failFetch(
  `(url, method) => method === "GET" && url.endsWith("/api/cart")`,
);
await click(button("/Place order/"));
step(
  "checkout: corrected card places the order",
  await until(`/^\\/orders\\/\\d+$/.test(location.pathname)`),
);
await restoreFetch();

await open("/membership");
await fill("#membership-card", "12");
await click(button("/Join/"));
await invalidField(
  "membership: short card",
  "membership-card",
  "Enter the 16 digits of the card; spaces are allowed.",
);
await fill("#membership-card", "4242 4242 4242 4242");
await click(button("/Join/"));
step("membership: corrected card joins", await mainText("/Welcome to/"));

expect("sign in as alice", await signInAs("alice@storefront.example"), 200);
const delivered = await evaluate(
  `fetch("/api/orders").then((r) => r.json()).then((list) => list.find((o) => o.shipment_status ` +
    `=== "delivered").id)`,
);
await open(`/orders/${delivered}`);
const firstItem = await evaluate(
  `document.querySelector("input[id^=return-item-]").id`,
);
await click(button("/Request return/"));
await invalidField(
  "return: nothing chosen",
  firstItem,
  "Choose at least one item to return.",
);
expect(
  "return: reason required",
  (await fieldState("return-reason")).text,
  "Tell us why you are returning these items.",
);
await fill(`#${firstItem}`, "1");
await fill("#return-reason", "Chipped on arrival");
expect("return: summary clears once corrected", await alertText(), "");
await click(button("/Request return/"));
step(
  "return: corrected request is filed",
  await mainText("/Return requested/"),
);

expect(
  "sign in as maria",
  await signInAs("maria.manager@storefront.example"),
  200,
);
await open("/admin");
await fill("#admin-q", "x".repeat(101));
await click(button("/^Filter$/"));
await invalidField(
  "admin filter: over-long search",
  "admin-q",
  "Use at most 100 characters.",
);
await fill("#admin-q", "alice");
await click(button("/^Filter$/"));
step(
  "admin filter: corrected search lists orders",
  await mainText("/alice@storefront.example/"),
);
await fill("#restock-slug", "Bad Slug");
await fill("#restock-quantity", "0");
await click(button("/^Restock$/"));
await invalidField(
  "restock: malformed slug",
  "restock-slug",
  "Use the product slug: lowercase letters, digits and single hyphens, like enamel-mug.",
);
expect(
  "restock: zero quantity",
  (await fieldState("restock-quantity")).text,
  "Enter at least 1.",
);
await fill("#restock-slug", "no-such-thing");
await fill("#restock-quantity", "5");
await click(button("/^Restock$/"));
await until(`!!document.getElementById("restock-slug-error")`);
expect(
  "restock: unknown slug on the field",
  (await fieldState("restock-slug")).text,
  "No product has this slug.",
);
await fill("#restock-slug", "enamel-mug");
await click(button("/^Restock$/"));
step(
  "restock: corrected form restocks",
  await mainText("/enamel-mug now has/"),
);

await page("Emulation.setDeviceMetricsOverride", {
  width: 360,
  height: 900,
  deviceScaleFactor: 1,
  mobile: true,
});
step(
  "no page-wide overflow at 360 px",
  !(await evaluate("document.documentElement.scrollWidth > innerWidth")),
);

socket.close();
console.log(
  failures.length
    ? `${failures.length} failing checks`
    : "all form feedback checks passed",
);
process.exit(failures.length ? 1 : 0);
