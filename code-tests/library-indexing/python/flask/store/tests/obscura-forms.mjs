// Invalid-then-valid form submissions at 360 CSS px over CDP against a per-run `obscura serve`.
// Usage: node tests/obscura-forms.mjs http://127.0.0.1:8793 <seeded password>
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [base = "http://127.0.0.1:8793", password = process.env.STORE_DEMO_PASSWORD] =
  process.argv.slice(2);
const port = 9300 + Math.floor(Math.random() * 500);
const browser = spawn("obscura", ["--allow-private-network", "serve", "--port", String(port)], {
  stdio: "ignore",
});
process.on("exit", () => browser.kill());
let version;
for (let i = 0; i < 40 && !version; i += 1) {
  version = await fetch(`http://127.0.0.1:${port}/json/version`)
    .then((r) => r.json())
    .catch(() => sleep(250));
}
const socket = new WebSocket(version.webSocketDebuggerUrl);
await new Promise((resolve) => socket.addEventListener("open", resolve, { once: true }));
let nextId = 0;
const pending = new Map();
socket.addEventListener("message", ({ data }) => {
  const message = JSON.parse(data);
  pending.get(message.id)?.(message);
});
const send = (method, params = {}, sessionId) => {
  const id = ++nextId;
  socket.send(JSON.stringify({ id, method, params, sessionId }));
  return new Promise((resolve, reject) =>
    pending.set(id, (m) =>
      m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result),
    ),
  );
};
const { targetId } = await send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
const evaluate = async (expression) =>
  (
    await send(
      "Runtime.evaluate",
      { expression, returnByValue: true, awaitPromise: true },
      sessionId,
    )
  ).result.value;
async function until(expression, tries = 40) {
  for (let i = 0; i < tries; i += 1) {
    if (await evaluate(expression).catch(() => false)) return true;
    await sleep(150);
  }
  return false;
}
async function open(path) {
  await send("Page.navigate", { url: base + path }, sessionId);
  await until(`document.readyState === "complete" && !!document.querySelector("main h1")`);
  await sleep(200);
}
await send(
  "Emulation.setDeviceMetricsOverride",
  { width: 360, height: 800, deviceScaleFactor: 1, mobile: true },
  sessionId,
);
const fill = (selector, value) =>
  evaluate(
    `(() => { const el = document.querySelector(${JSON.stringify(selector)}); el.focus(); el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`,
  );
const submit = (selector) =>
  evaluate(`document.querySelector(${JSON.stringify(selector)}).requestSubmit()`);
const text = (selector) =>
  evaluate(`document.querySelector(${JSON.stringify(selector)})?.textContent.trim() ?? ""`);
const visible = (selector) =>
  evaluate(
    `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return !!el && !el.hidden && el.getBoundingClientRect().height > 0; })()`,
  );
const fits = () => evaluate(`document.documentElement.scrollWidth <= innerWidth`);

const failures = [];
const step = (name, ok, detail = "") => {
  console.log(`forms ${name.padEnd(46)} ${ok ? "ok" : "FAIL"} ${detail}`);
  if (!ok) failures.push(name);
};

// Register: empty submit, then a bad email and a letter password, then valid values.
await open("/register");
await submit("main form[data-validate]");
step(
  "register: empty submit shows name error",
  (await text("#name-error")) === "Enter your name." && (await visible("#name-error")),
);
step("register: summary announces failure", await visible("#form-summary[role=alert]"));
step(
  "register: focus on first invalid field",
  await evaluate(`document.activeElement.id === "name"`),
);
await fill("#name", "Zoe");
step("register: editing clears that field's error", !(await visible("#name-error")));
await fill("#email", "bad");
await fill("#password", "abc12345");
await fill("#password2", "abc12345");
await submit("main form[data-validate]");
step("register: email message visible", /valid email/.test(await text("#email-error")));
step("register: password rule named", /digits/.test(await text("#password-error")));
step(
  "register: typed name is kept",
  (await evaluate(`document.querySelector("#name").value`)) === "Zoe",
);
await fill("#email", `zoe${Date.now()}@example.org`);
await fill("#password", "00001234");
await fill("#password2", "00009999");
await submit("main form[data-validate]");
step("register: mismatch message", /do not match/.test(await text("#password2-error")));
await fill("#password2", "00001234");
step("register: summary gone when no error is left", !(await visible("#form-summary")));
await submit("main form[data-validate]");
step(
  "register: valid submit signs in",
  await until(`/Log out/.test(document.querySelector("header").textContent)`),
);
await evaluate(`document.querySelector("header form button").click()`);
await until(`/Log in/.test(document.querySelector("header").textContent)`);

// Login: generic server message, password cleared, then success.
await open("/login");
await fill("#email", "alice@storefront.example");
await fill("#password", "00000000");
await submit("main form[data-validate]");
step(
  "login: wrong password gets the generic message",
  await until(
    `/Email or password is incorrect\\./.test(document.querySelector("#form-summary")?.textContent ?? "")`,
  ),
);
step(
  "login: password field cleared",
  (await evaluate(`document.querySelector("#password").value`)) === "",
);
step(
  "login: email kept",
  (await evaluate(`document.querySelector("#email").value`)) === "alice@storefront.example",
);
await fill("#password", password);
await submit("main form[data-validate]");
step(
  "login: correct password signs in",
  await until(`/Alice/.test(document.querySelector("header").textContent)`),
);

// Product quantity, then checkout card.
await open("/products/5");
await fill("#quantity", "abc");
await submit("main form[data-validate]");
step("product: quantity message", /whole number|1 to 99/.test(await text("#quantity-error")));
await fill("#quantity", "1");
await submit("main form[data-validate]");
step(
  "product: valid quantity adds to cart",
  await until(`/Cart \\(1\\)/.test(document.querySelector("header").textContent)`),
);
await open("/checkout");
await fill("#card_number", "12");
await submit("main form[data-validate]");
step("checkout: card message", /16-digit/.test(await text("#card_number-error")));
await fill("#card_number", "4000 0000 0000 0002");
await submit("main form[data-validate]");
step(
  "checkout: declined card message from the server",
  await until(`/declined/.test(document.querySelector("#form-summary")?.textContent ?? "")`),
);
await fill("#card_number", "4242 4242 4242 4242");
await submit("main form[data-validate]");
step(
  "checkout: test card places the order",
  await until(`/^\\/orders\\/./.test(location.pathname)`),
);
step("order page fits 360 px", await fits());
socket.close();
console.log(failures.length ? `${failures.length} failing checks` : "all form checks passed");
process.exit(failures.length ? 1 : 0);
