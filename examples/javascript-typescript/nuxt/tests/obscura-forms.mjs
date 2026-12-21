// Form error feedback at 360 CSS px: drives the production build through a
// per-run `obscura serve` over CDP.
// Not part of `npm test`. Usage: npm run build && node tests/obscura-forms.mjs
// (needs `obscura` on PATH)
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { openDatabase } from "../server/lib/db.ts";
import { seedStore } from "../server/lib/seed.ts";
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const PASSWORD = "00123456";
const dir = mkdtempSync(join(tmpdir(), "nuxt-store-forms-"));
const db = openDatabase(join(dir, "store.sqlite"));
seedStore(db, PASSWORD);
db.close();
const appPort = 4870 + Math.floor(Math.random() * 100);
const base = `http://127.0.0.1:${appPort}`;
const app = spawn(
  process.execPath,
  [fileURLToPath(new URL("../.output/server/index.mjs", import.meta.url))],
  {
    env: {
      ...process.env,
      PORT: String(appPort),
      HOST: "127.0.0.1",
      STORE_DB_PATH: join(dir, "store.sqlite"),
    },
    stdio: "ignore",
  },
);
process.on("exit", () => {
  app.kill();
  rmSync(dir, { recursive: true, force: true });
});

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
  if (
    process.env.DEBUG_CDP &&
    /exceptionThrown|consoleAPICalled/.test(message.method ?? "")
  )
    console.log(JSON.stringify(message.params).slice(0, 1500));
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
// Obscura 0.2.9 has no HTMLInputElement.defaultValue, which Vue's v-model reads
// on type=text inputs on creation
// (`el.defaultValue.replace(...)`), so /register and /account rendered a client
// 500. Test-only polyfill per the HTML
// spec (reflects the `value` attribute), installed only where the property is
// missing; real browsers keep their own.
await page("Page.addScriptToEvaluateOnNewDocument", {
  source: `if (!("defaultValue" in HTMLInputElement.prototype))
    Object.defineProperty(HTMLInputElement.prototype, "defaultValue", {
      configurable: true,
      get() { return this.getAttribute("value") ?? ""; },
      set(v) { this.setAttribute("value", v); },
    });`,
});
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
// The Vue app renders after its API calls; wait for a page heading and no loading status.
for (let i = 0; i < 50; i += 1) {
  if (
    await fetch(`${base}/api/auth/me`).then(
      () => true,
      () => false,
    )
  )
    break;
  await sleep(100);
}
// Wait for SSR HTML plus hydration, so clicks reach Vue handlers.
// Through about:blank first so every page starts from a fresh document.
async function open(path) {
  await page("Page.navigate", { url: "about:blank" });
  await page("Page.navigate", { url: base + path });
  await until(
    `document.readyState === "complete"
      && !!document.querySelector("#__nuxt")?.__vue_app__ && !!document.querySelector("main h1")`,
  );
  await sleep(300);
}
// Set the value and fire `input` (v-model) and optionally `change` (cart quantities).
const fill = (selector, value, change = false) =>
  evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)});
    el.focus();
    el.value = ${JSON.stringify(value)};
    el.dispatchEvent(new Event("input", { bubbles: true }));
    ${change ? 'el.dispatchEvent(new Event("change", { bubbles: true }));' : ""}
    return true; })()`);
const click = (expression) =>
  evaluate(
    `(() => { const el = ${expression}; el.focus(); el.click(); return true; })()`,
  );
const submitIn = (formSelector = "main form") =>
  click(
    `document.querySelector(${JSON.stringify(formSelector)}).querySelector("button[type=submit]")`,
  );

const failures = [];
const step = (name, ok, detail = "") => {
  console.log(`${name.padEnd(52)} ${ok ? "ok" : "FAIL"} ${detail}`);
  if (!ok) failures.push(name);
};
const expect = (name, actual, expected) =>
  step(
    name,
    JSON.stringify(actual) === JSON.stringify(expected),
    JSON.stringify(actual),
  );
// What a user sees for one field, and how assistive tech is pointed at it.
const fieldState = (id) =>
  evaluate(`(() => {
    const input = document.getElementById(${JSON.stringify(id)});
    const error = document.getElementById(${JSON.stringify(id)} + "-error");
    const shown = error && error.getBoundingClientRect().height > 0;
    return { text: shown ? error.textContent.trim() : "",
      invalid: input.getAttribute("aria-invalid"),
      describedBy: (input.getAttribute("aria-describedby")
        || "").split(" ").includes(${JSON.stringify(id)} + "-error"),
      focused: document.activeElement === input };
  })()`);
const errorText = async (id) => (await fieldState(id)).text;
const alertText = () =>
  evaluate(
    `[...document.querySelectorAll("main [role=alert]")].filter((a) =>
      a.getBoundingClientRect().height > 0).map((a) => a.textContent.trim()).join(" | ")`,
  );
const noOverflow = () =>
  evaluate(`document.documentElement.scrollWidth <= window.innerWidth`);
const settle = () => sleep(400);
const login = (email) =>
  evaluate(
    `fetch("/api/auth/login", { method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ email: ${JSON.stringify(email)},
      password: "${PASSWORD}" }) }).then((r) => r.status)`,
  );
const logout = () =>
  evaluate(
    `fetch("/api/auth/logout", { method: "POST" }).then((r) => r.status)`,
  );

await page("Emulation.setDeviceMetricsOverride", {
  width: 360,
  height: 900,
  deviceScaleFactor: 1,
  mobile: true,
});

// Login: field errors for format, one generic message for credentials, password cleared.
await open("/login");
await submitIn();
await settle();
expect(
  "login empty: summary",
  await alertText(),
  "Fix the 2 highlighted fields.",
);
expect("login empty: email field", await fieldState("email"), {
  text: "Enter your email address.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
expect(
  "login empty: password field",
  await errorText("password"),
  "Enter a password.",
);
await fill("#email", "nobody");
expect(
  "editing clears the email error only",
  [await errorText("email"), await errorText("password")],
  ["", "Enter a password."],
);
await fill("#password", "12ab");
await submitIn();
await settle();
expect(
  "login malformed email",
  await errorText("email"),
  "Enter a valid email address, like name@example.test.",
);
expect(
  "login letters in password",
  await errorText("password"),
  "Use digits 0-9 only (8 to 64); letters, spaces and symbols are not allowed.",
);
await fill("#email", "nobody@example.test");
await fill("#password", "12345678");
expect("summary clears once every field is corrected", await alertText(), "");
await submitIn();
await settle();
expect(
  "unknown account: generic alert",
  await alertText(),
  "Email or password is incorrect.",
);
const wrongPassword = await evaluate(
  `document.getElementById("password").value`,
);
await fill("#email", "customer@example.test");
await fill("#password", "99999999");
await submitIn();
await settle();
expect(
  "wrong password: same generic alert, password cleared",
  [
    await alertText(),
    await evaluate(`document.getElementById("password").value`),
    wrongPassword,
  ],
  ["Email or password is incorrect.", "", ""],
);
expect(
  "no field marked for a credentials failure",
  await evaluate(`document.querySelectorAll("[aria-invalid=true]").length`),
  0,
);
await fill("#password", PASSWORD);
await submitIn();
step("corrected login succeeds", await until(`location.pathname === "/"`));
await logout();

// Register: the demo password policy and the confirmation, then success with leading zeros.
await open("/register");
{
  await fill("#name", "Forms Check");
  await fill("#email", "forms@example.test");
  await fill("#password", "1234567");
  await fill("#password_confirm", "7654321");
  await submitIn();
  await settle();
  expect("register short password", await fieldState("password"), {
    text: "Use at least 8 digits (0-9).",
    invalid: "true",
    describedBy: true,
    focused: true,
  });
  expect(
    "register confirmation mismatch",
    await errorText("password_confirm"),
    "The password confirmation does not match.",
  );
  expect(
    "register keeps name and email",
    await evaluate(
      `[document.getElementById("name").value, document.getElementById("email").value]`,
    ),
    ["Forms Check", "forms@example.test"],
  );
  await fill("#password", "1".repeat(65));
  await fill("#password_confirm", "1".repeat(65));
  await submitIn();
  await settle();
  expect(
    "register 65 digits",
    await errorText("password"),
    "Use at most 64 digits (0-9).",
  );
  await fill("#password", "00012345");
  await fill("#password_confirm", "00012345");
  await submitIn();
  step(
    "register with leading zeros succeeds",
    await until(`location.pathname === "/account"`),
  );
  await settle();
}

// Account: address form invalid, then corrected.
await open("/account");
await fill("#line1", "");
await submitIn("form:has(#line1)");
await settle();
expect("address empty: first field focused", await fieldState("line1"), {
  text: "Fill in the street.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
await fill("#line1", "Kale Nagusia 3");
await fill("#city", "Bilbao");
await fill("#postal_code", "!");
await fill("#country", "es");
await submitIn("form:has(#line1)");
await settle();
expect(
  "address postal code and country",
  [await errorText("postal_code"), await errorText("country")],
  [
    "Use 2 to 10 letters, digits, spaces or hyphens.",
    "Use the two-letter country code in capitals, like ES.",
  ],
);
await fill("#postal_code", "48005");
await fill("#country", "ES");
await submitIn("form:has(#line1)");
await settle();
step(
  "corrected address is added",
  await until(
    `/Kale Nagusia 3/.test(document.querySelector("main").textContent)`,
  ),
  await alertText(),
);
await fill("#name", " ");
await submitIn("form:has(#name)");
await settle();
expect("profile blank name", await errorText("name"), "Enter your name.");
await fill("#card", "42");
await click(
  `[...document.querySelectorAll("main button")].find((b) => /^Join/.test(b.textContent.trim()))`,
);
await settle();
expect("membership short card", await fieldState("card"), {
  text: "Enter a card number of 12 to 19 digits.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
step("account page fits 360 px", await noOverflow());

// Product quantity, then cart line quantity.
await open("/products/enamel-mug");
await fill("#quantity", "0");
await submitIn();
await settle();
expect("product quantity 0", await fieldState("quantity"), {
  text: "Quantity must be a whole number of at least 1.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
await fill("#quantity", "2");
await submitIn();
await settle();
expect(
  "corrected quantity adds to the cart",
  [
    await errorText("quantity"),
    await evaluate(
      `document.querySelector("[role=status]")?.textContent.trim() ?? ""`,
    ),
  ],
  ["", "Enamel Mug added to your cart"],
);
await open("/cart");
const lineId = await evaluate(`document.querySelector("input[id^=line-]").id`);
await fill(`#${lineId}`, "", true);
await settle();
expect("cart empty quantity", await fieldState(lineId), {
  text: "Enter a quantity.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
await fill(`#${lineId}`, "999", true);
await settle();
step(
  "cart over stock",
  /^Quantity must be at most \d+\.$/.test(await errorText(lineId)),
  await errorText(lineId),
);
await fill(`#${lineId}`, "1", true);
await settle();
expect(
  "corrected cart quantity",
  [await errorText(lineId), await alertText()],
  ["", ""],
);
step("cart page fits 360 px", await noOverflow());

// Checkout: coupon and card errors on their fields, then a corrected order.
await open("/checkout");
await fill("#coupon", "NOPE!");
await submitIn("form:has(#coupon)");
await settle();
expect(
  "malformed coupon code",
  await errorText("coupon"),
  "Coupon codes are up to 32 letters, digits or hyphens.",
);
await fill("#coupon", "NOSUCHCODE");
await submitIn("form:has(#coupon)");
await settle();
expect(
  "unknown coupon on its field",
  await errorText("coupon"),
  "Coupon code not found",
);
await fill("#coupon", "");
expect("editing the coupon clears its error", await errorText("coupon"), "");
await fill("#coupon", "WELCOME10");
await submitIn("form:has(#coupon)");
step(
  "corrected coupon applies and keeps the form",
  await until(
    `/Coupon WELCOME10 applied/.test(document.querySelector("main").textContent)
      && !!document.getElementById("card")`,
  ),
);
await fill("#card", "4242");
await submitIn("form:has(#card)");
await settle();
expect("checkout short card", await fieldState("card"), {
  text: "Enter a card number of 12 to 19 digits.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
await fill("#card", "4242 4242 4242 0002");
await submitIn("form:has(#card)");
await settle();
expect(
  "declined card on its field",
  await errorText("card"),
  "The card was declined; nothing was charged",
);
await fill("#card", "4242 4242 4242 4242");
await submitIn("form:has(#card)");
step(
  "corrected checkout places the order",
  await until(`/^\\/orders\\/\\d+$/.test(location.pathname)`),
);
step("checkout result fits 360 px", await noOverflow());
await logout();

// Admin restock as manager.
await login("manager@example.test");
await open("/admin");
await fill("#quantity", "0");
await submitIn("form:has(#productId)");
await settle();
expect(
  "restock: product and quantity",
  [
    await errorText("productId"),
    await errorText("quantity"),
    (await fieldState("productId")).focused,
  ],
  [
    "Choose a product.",
    "Restock quantity must be a whole number from 1 to 1000.",
    true,
  ],
);
await evaluate(
  `(() => { const s = document.getElementById("productId");
    s.value = s.options[1].value; s.dispatchEvent(new Event("change",
    { bubbles: true })); return true; })()`,
);
await fill("#quantity", "3");
await submitIn("form:has(#productId)");
await settle();
expect(
  "corrected restock",
  [
    await alertText(),
    await evaluate(
      `document.querySelector("main [role=status]")?.textContent.trim()`,
    ),
  ],
  ["", "Stock updated"],
);
await open("/admin/policies");
await fill("#window_days", "400");
await fill("#summary", "");
await submitIn();
await settle();
expect(
  "policy window and summary",
  [await errorText("window_days"), await errorText("summary")],
  ["Window must be 0 to 365 days.", "Describe the policy for customers."],
);
await open("/admin/coupons");
await fill("#code", "x");
await submitIn();
await settle();
expect("coupon code shape", await fieldState("code"), {
  text: "Use 3 to 20 letters or digits for the code.",
  invalid: "true",
  describedBy: true,
  focused: true,
});
step("admin coupons fits 360 px", await noOverflow());

console.log(
  failures.length
    ? `${failures.length} FAILED: ${failures.join(", ")}`
    : "all form checks passed",
);
process.exit(failures.length ? 1 : 0);
