// Runs the client rules of static/js/store.js on representative values, with no browser and no
// dependencies: `node tests/client-rules.mjs`. The coupon cases mirror internal/store/promotions.go.
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const source = readFileSync(`${root}static/js/store.js`, "utf8");
const RULES = new Function(`${source.slice(source.indexOf("const RULES"), source.indexOf("document.querySelector"))}; return RULES;`)();
const input = (kind) => ({ form: { elements: { kind: { value: kind } } } });
let failures = 0;
const check = (rule, value, ok, kind = "percent") => {
  const message = RULES[rule](value, input(kind));
  if ((message === "") !== ok) {
    failures += 1;
    console.log(`FAIL ${rule} ${JSON.stringify(value)} (${kind}): ${message || "accepted"}`);
  }
};

for (const [v, kind, ok] of [
  ["1", "percent", true], ["100", "percent", true], ["0", "percent", false], ["101", "percent", false],
  ["100000", "fixed", true], ["101", "fixed", true], ["100001", "fixed", false], ["", "fixed", false], ["1.5", "fixed", false],
]) check("coupon-value", v, ok, kind);
for (const [v, ok] of [["", true], ["1", true], ["999999", true], ["0", false], ["-1", false], ["1000000", false], ["x", false]])
  check("usage-limit", v, ok);
for (const [v, ok] of [
  ["2030-01-31", true], ["2028-02-29", true], ["2000-02-29", true], ["2030-13-01", false], ["2030-00-10", false],
  ["2030-02-31", false], ["2030-02-29", false], ["1900-02-29", false], ["2030-04-31", false], ["2030-1-1", false], ["", false],
]) check("date", v, ok);

// The server trims each field first (`get` in internal/store/promotions.go), so padding is accepted and
// whitespace alone is empty.
for (const [v, ok] of [
  ["SAVE10", true], [" SAVE10 ", true], ["\tSAVE10\n", true], ["AB", false], ["  AB  ", false], ["", false], ["   ", false],
  ["SAVE 10", false], ["A".repeat(20), true], [` ${"A".repeat(20)} `, true], ["A".repeat(21), false],
]) check("code", v, ok);
for (const [v, ok] of [
  [" 2030-01-31 ", true], ["\t2030-01-31\n", true], ["2030-01-31", true], [" 2030-02-31 ", false], [" 2030-13-01 ", false], ["   ", false], ["2030-01-3 1", false],
]) check("date", v, ok);
for (const [v, kind, ok] of [[" 100 ", "percent", true], [" 101 ", "percent", false], ["   ", "fixed", false]]) check("coupon-value", v, ok, kind);
for (const [v, ok] of [["   ", true], [" 5 ", true], [" 0 ", false]]) check("usage-limit", v, ok);

// Every rule named by a template must exist, so a typo cannot silently skip validation. The checkout
// coupon is `optional` on purpose: the server alone judges the code.
for (const file of readdirSync(`${root}internal/web/templates`)) {
  for (const [, rule] of readFileSync(`${root}internal/web/templates/${file}`, "utf8").matchAll(/rule="([\w-]+)"/g)) {
    if (!RULES[rule] && rule !== "optional") {
      failures += 1;
      console.log(`FAIL internal/web/templates/${file} uses the unknown rule ${rule}`);
    }
  }
}
console.log(failures ? `${failures} failure(s)` : "client rules ok");
process.exitCode = failures ? 1 : 0;
