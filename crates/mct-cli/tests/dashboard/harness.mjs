import { parseHTML } from "linkedom";
import { SourceTextModule, createContext } from "node:vm";
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

export const appPath = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../../src/web/app",
);
// review.js is the built React workspace (web-ui); the page's contract with it runs against a stub.
const reviewStub = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "review-stub.mjs",
);
// notes.js is the committed notes renderer bundle (web-ui/src/notes). Unlike review.js it runs for real
// here, so the page is tested against the exact file the binary serves.
const notesBundle = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../../src/web/notes-dist/notes.js",
);
export const settle = () => new Promise((resolve) => setTimeout(resolve, 10));

/** DOM contract tests, not a layout engine or native accessibility implementation. */
export function harness({
  hash = "#/duplicados",
  compact = false,
  reduced = false,
  lang = "en",
  fetch: handler,
} = {}) {
  const { window } = parseHTML(
    '<!doctype html><html><body><main id="root"></main></body></html>',
  );
  const { document } = window;
  const selectValue = Object.getOwnPropertyDescriptor(
    window.HTMLSelectElement.prototype,
    "value",
  );
  Object.defineProperty(window.HTMLSelectElement.prototype, "value", {
    configurable: true,
    get() {
      return selectValue.get.call(this);
    },
    // Select only the match: linkedom's `selected = false` on any option also clears the selected one,
    // so deselecting the options after the match would undo it.
    set(value) {
      const match = [...this.options].find(
        (option) => option.value === String(value),
      );
      if (match) match.selected = true;
      else
        for (const option of this.options) option.removeAttribute("selected");
    },
  });
  let active = document.body;
  Object.defineProperty(document, "activeElement", { get: () => active });
  window.HTMLElement.prototype.focus = function () {
    active = this;
  };
  window.HTMLElement.prototype.showModal = function () {
    this.open = true;
    this.focus();
  };
  window.HTMLElement.prototype.close = function () {
    this.open = false;
  };
  const location = {
      hash,
      reload() {},
      replace(value) {
        this.hash = value;
      },
    },
    storage = new Map([["mct-lang", lang]]),
    frames = new Map();
  let frameId = 0;
  const media = new Map();
  const matchMedia = (query) => {
    if (!media.has(query)) {
      const listeners = new Set();
      media.set(query, {
        matches: query.includes("reduced-motion") ? reduced : compact,
        addEventListener: (_, fn) => listeners.add(fn),
        removeEventListener: (_, fn) => listeners.delete(fn),
        change(value) {
          this.matches = value;
          listeners.forEach((fn) => fn());
        },
      });
    }
    return media.get(query);
  };
  // Popups position themselves from their opener's box; there is no layout here, so every box is the same.
  window.HTMLElement.prototype.getBoundingClientRect = () => ({
    top: 100,
    bottom: 120,
    left: 100,
    right: 200,
    width: 100,
    height: 20,
  });
  const context = createContext({
    document,
    window: {
      innerWidth: compact ? 375 : 1440,
      innerHeight: 900,
      addEventListener() {},
      removeEventListener() {},
    },
    Element: window.Element,
    Node: window.Node,
    Event: window.Event,
    console,
    URL,
    URLSearchParams,
    TextEncoder,
    Response,
    AbortController,
    DOMException,
    Intl,
    Date,
    Math,
    performance,
    location,
    history: {
      replaceState: (_, __, value) => {
        location.hash = value;
      },
    },
    localStorage: {
      getItem: (key) => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, value),
    },
    navigator: { clipboard: { writeText: async () => {} } },
    matchMedia,
    setTimeout,
    clearTimeout,
    requestAnimationFrame: (fn) => {
      frames.set(++frameId, fn);
      return frameId;
    },
    cancelAnimationFrame: (id) => frames.delete(id),
    fetch: async (path, options = {}) => {
      const url = new URL(path, "http://mct.test/");
      const body = await handler?.(url, options);
      if (options.signal?.aborted)
        throw new DOMException("Aborted", "AbortError");
      return body instanceof Response
        ? body
        : new Response(JSON.stringify(body ?? {}));
    },
  });
  const modules = new Map();
  function moduleAt(path) {
    const sourcePath =
      path.endsWith("/graph.js") && process.env.MCT_GRAPH_SOURCE
        ? process.env.MCT_GRAPH_SOURCE
        : path === resolve(appPath, "review.js")
          ? reviewStub
          : path === resolve(appPath, "notes.js")
            ? notesBundle
            : path;
    if (!modules.has(path))
      modules.set(
        path,
        new SourceTextModule(readFileSync(sourcePath, "utf8"), {
          context,
          identifier: path,
          importModuleDynamically: (specifier, importer) =>
            ready(resolve(dirname(importer.identifier), specifier)),
        }),
      );
    return modules.get(path);
  }
  async function ready(path) {
    const module = moduleAt(path);
    if (module.status === "unlinked")
      await module.link((specifier, importer) =>
        moduleAt(resolve(dirname(importer.identifier), specifier)),
      );
    if (module.status === "linked") await module.evaluate();
    return module;
  }
  return {
    document,
    window,
    location,
    frames,
    media,
    context,
    async load(name) {
      return (await ready(resolve(appPath, name))).namespace;
    },
    root: document.getElementById("root"),
    event: (type, fields = {}) =>
      Object.assign(
        new window.Event(type, { bubbles: true, cancelable: true }),
        fields,
      ),
  };
}

export const finding = {
  key: "duplicate-test",
  type: "duplicate",
  title: "alpha ≈ beta",
  state: "unreviewed",
  revision: "none",
  language: "cpp",
  verdict: "real",
  priority: "normal",
  scope: "cross-file",
  lines: 3,
  tokens: 8,
  reasons: [],
  history: [],
  method: {},
  members: [
    {
      name: "alpha",
      path: "src/same.cpp",
      start: 1,
      end: 3,
      excerpt: ["int alpha() {", " return 1;", "}"],
    },
    {
      name: "beta",
      path: "src/same.cpp",
      start: 5,
      end: 7,
      excerpt: ["int beta() {", " return 1;", "}"],
    },
    {
      name: "gamma",
      path: "other.cpp",
      start: 9,
      end: 11,
      excerpt: ["int gamma() {", " return 1;", "}"],
    },
  ],
  memberCount: 3,
  fileCount: 2,
};
export const symbol = {
  id: 1,
  name: "alpha",
  path: "same.cpp",
  line: 1,
  endLine: 3,
  kind: "function",
  language: "cpp",
  refs: 0,
  duplicateGroups: 0,
};
export const symbolDetail = {
  symbol,
  references: [],
  related: [],
  duplicates: [],
  dead: null,
  notes: [],
};
export const list = (items, facets = {}) => ({
  items,
  total: items.length,
  all: items.length,
  size: 25,
  page: 0,
  facets,
});
export function defaultApi(url) {
  const route = url.pathname.split("/").at(-1);
  if (route === "findings") return list([finding]);
  if (route === "finding") return finding;
  if (route === "source")
    return { lines: [`line ${url.searchParams.get("start")}`] };
  if (route === "files") return { files: [["same.cpp", "cpp", 1]] };
  if (route === "symbols")
    return list([symbol], {
      kind: [["function", 1]],
      language: [["cpp", 1]],
      ext: [["cpp", 1]],
    });
  if (route === "symbol") return symbolDetail;
  if (route === "notes") return list([], { folder: [["notes", 1]], tag: [] });
  if (route === "notes-graph") return { nodes: [], edges: [], total: 0 };
  return {};
}
