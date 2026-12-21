import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

const project = fileURLToPath(new URL(".", import.meta.url));
const cli =
  process.env.MCT_CLI ||
  fileURLToPath(new URL("../../../target/debug/mct-cli", import.meta.url));
const SKIP = new Set(["node_modules", "dist", "data", ".mct-index"]);

// Index a throwaway copy so the test never writes an index into the checkout.
const root = mkdtempSync(join(tmpdir(), "mct-react-store-"));
cpSync(project, root, {
  recursive: true,
  filter: (source) => !SKIP.has(basename(source)),
});
const mct = (...args) =>
  execFileSync(cli, ["--root", root, ...args], { encoding: "utf8" });
mct("init");
const call = (tool, args) =>
  mct("call", "--tool", tool, "--args", JSON.stringify(args));
const rows = (output) => output.split("\n").map((line) => line.trim());
const has = (output, ...expected) =>
  expected.forEach((row) =>
    assert.ok(rows(output).includes(row), `missing row: ${row}\n${output}`),
  );

test.after(() => rmSync(root, { recursive: true, force: true }));

test("definitions keep location, signature and return annotation", () => {
  has(
    call("find_symbol", { name: "useApi" }),
    "src/hooks/useApi.ts,16,8,javascript_typescript,function,useApi,,,function useApi<T>(path: string | null): Resource<T>",
  );
  has(
    call("find_symbol", { name: "charge" }),
    'server/payments.ts,11,3,javascript_typescript,method,charge,SimulatedGateway,,"charge(cardNumber: string, amountCents: number, description: string): string"',
  );
  // Gap: long signatures are cut at a fixed width, so placeOrder's return annotation is not in the row.
  has(
    call("find_symbol", { name: "placeOrder" }),
    'server/orders.ts,48,8,javascript_typescript,function,placeOrder,,,"function placeOrder( db: Database, user: User, input: CheckoutInput, gateway: SimulatedGateway = defaultGateway, at = ne…"',
  );
});

test("a module global and the parameter that shadows it are separate symbols", () => {
  has(
    call("find_symbol", { name: "path" }),
    "server/seed.ts,19,7,javascript_typescript,constant,path,,,const path",
    "server/seed.ts,89,3,javascript_typescript,variable,path,photoCredits,,",
  );
});

test("calls resolve within a file and across files", () => {
  has(
    call("find_callers", { function: "moveStock" }),
    "server/catalog.ts,199,10,javascript_typescript,restock,calls,moveStock,1,resolved,declared,1,L151",
    "server/orders.ts,117,7,javascript_typescript,placeOrder,calls,moveStock,1,resolved,declared,1,server/catalog.ts:151",
  );
  has(
    call("find_calls", { function: "placeOrder" }),
    "server/orders.ts,65,21,javascript_typescript,placeOrder,calls,getOrder,1,resolved,declared,1,L170",
    "server/orders.ts,67,19,javascript_typescript,placeOrder,calls,cartLines,1,resolved,declared,1,server/cart.ts:38",
  );
});

test("class hierarchy records the built-in base as unresolved", () => {
  has(
    call("type_hierarchy", { symbol: "HttpError" }),
    "1,server/db.ts,7,javascript_typescript,HttpError,extends,Error,unresolved,",
  );
  has(
    call("type_hierarchy", { symbol: "ApiError" }),
    "1,src/api/client.ts,1,javascript_typescript,ApiError,extends,Error,unresolved,",
  );
});

test("imports, the re-export module and JSX rendering", () => {
  has(
    call("get_dependency_graph", { module: "server/services.ts" }),
    "server/services.ts,server/orders.ts,1",
    "server/services.ts,server/payments.ts,1",
  );
  has(
    call("get_dependency_graph", { module: "src/main.jsx" }),
    "src/main.jsx,src/App.jsx,1",
  );
  has(
    call("find_references", { symbol: "Layout" }),
    "src/App.jsx,24,28,javascript_typescript,App,renders,Layout,1,resolved,name,1,src/components/Layout.tsx:5",
    // Gap: the named import specifier is also reported as ambiguous between the module and the component.
    'src/App.jsx,2,10,javascript_typescript,App,imports,Layout,1,ambiguous,candidates,2,"src/components/Layout.tsx:1, src/components/Layout.tsx:5"',
  );
  has(
    call("find_references", { symbol: "CounterLabel" }),
    "src/Counter.tsx,24,8,javascript_typescript,Counter,renders,CounterLabel,1,resolved,name,1,src/CounterLabel.tsx:1",
  );
});
