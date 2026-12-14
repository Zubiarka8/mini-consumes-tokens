// Application shell: sidebar, header, global search, theme, notifications and page routing.
import {
  h,
  clear,
  api,
  setCsrf,
  store,
  parseHash,
  hrefTo,
  PAGES,
  NAV_GROUPS,
  applyTheme,
  ago,
  dateTime,
  toast,
  fmt,
} from "./core.js";
import { icon, loading, errorBox, vaultSkippedText, setSheetBlock } from "./components.js";
import { createGlobalSearch, pageCommands } from "./palette.js";
import { openIssues } from "./issues.js";
import { t, getLang, setLang, LANGUAGES } from "./i18n.js";
import { livePaused, trackUse } from "./power.js";
import { syncSettings } from "./server-settings.js";

const PAGE_MODULES = {
  panel: () => import("./page-dashboard.js"),
  codigo: () => import("./page-symbols.js"),
  duplicados: () => import("./page-findings.js"),
  "codigo-muerto": () => import("./page-findings.js"),
  revisiones: () => import("./page-findings.js"),
  busqueda: () => import("./page-search.js"),
  estadisticas: () => import("./page-stats.js"),
  obsidian: () => import("./page-notes.js"),
  grafo: () => import("./page-notes.js"),
  configuracion: () => import("./page-settings.js"),
  espacio: () => import("./page-workspace.js"),
};
const THEMES = [
  ["dark", "theme.dark", "moon"],
  ["light", "theme.light", "sun"],
  ["system", "theme.system", "gear"],
];
const DEFAULT_THEME = "system";

const app = document.getElementById("app");
const ctx = { meta: null, summary: null, refresh: () => boot(true) };
let cleanup = null;
let shell;
let main;
let content;
let nav;
let status;
let bell;
let notices = [];

function indexingState(meta) {
  const map = {
    ready: ["ok", "status.ready"],
    stale: ["warn", "status.stale"],
    failed: ["bad", "status.failed"],
    unknown: ["info", "status.unknown"],
  };
  return map[meta.indexing.state] || map.unknown;
}

const bootLabel = document.querySelector("#app .loading span");
if (bootLabel) bootLabel.textContent = t("common.loading");

function computeNotices(meta, summary) {
  const list = [];
  if (meta.warning) list.push({ tone: "warn", text: meta.warning });
  if (meta.reviewsReadOnly)
    list.push({ tone: "bad", text: t("notice.reviewsReadOnly", { reason: meta.reviewsReadOnly }) });
  if (meta.indexing.staleFiles > 0)
    list.push({ tone: "warn", text: t("notice.stale", { n: meta.indexing.staleFiles }) });
  if (meta.indexing.readFailures > 0)
    list.push({
      tone: "bad",
      text: t("notice.readFailures", { n: meta.indexing.readFailures }),
      action: () => openIssues("read", meta.indexing.readIssues || []),
    });
  if (meta.indexing.syntaxErrors > 0)
    list.push({
      tone: "info",
      text: t("notice.syntaxErrors", { n: meta.indexing.syntaxErrors }),
      action: () => openIssues("syntax", meta.indexing.syntaxIssues || []),
    });
  if (summary && !summary.duplicates.complete)
    list.push({ tone: "warn", text: t("notice.incomplete", { n: summary.duplicates.skipped }) });
  if (meta.vault.truncated) list.push({ tone: "info", text: t("notice.vaultTruncated") });
  const skipped = vaultSkippedText(meta.vault.skipped);
  if (skipped) list.push({ tone: "info", text: skipped });
  return list;
}

function applyStatus() {
  const [tone, label] = indexingState(ctx.meta);
  clear(status).append(
    h("span", { class: `dot ${tone}` }),
    h("span", {}, t(label)),
    ctx.meta.indexing.lastIndexedAt &&
      h(
        "span",
        { class: "muted hide-sm", title: dateTime(ctx.meta.indexing.lastIndexedAt) },
        `· ${ago(ctx.meta.indexing.lastIndexedAt)}`,
      ),
  );
  status.title = t("status.tooltip");
  bell.querySelector(".count")?.remove();
  if (notices.length)
    bell.append(
      h(
        "span",
        {
          class: "count notice-count",
        },
        notices.length,
      ),
    );
}

/** The drawing-set title block under each page title: sheet number, project, index state and time. */
function sheetBlock() {
  const { page } = parseHash();
  // Sheets are numbered in menu order; a page outside the menu has no sheet number.
  const sheets = PAGES.filter((entry) => entry.nav !== false);
  const sheet = sheets.findIndex((entry) => entry.id === page) + 1;
  const [tone, label] = indexingState(ctx.meta);
  const at = ctx.meta.indexing.lastIndexedAt;
  const cell = (key, value, cls = "") =>
    h("div", { class: `sheet-cell ${cls}` }, h("dt", {}, t(key)), h("dd", {}, value));
  return h(
    "dl",
    { class: "sheet-block", "aria-label": t("sheet.label") },
    sheet > 0 &&
      cell("sheet.sheet", `${String(sheet).padStart(2, "0")} / ${String(sheets.length).padStart(2, "0")}`),
    cell("sheet.project", ctx.meta.project, "grow"),
    cell("sheet.index", [h("span", { class: `dot ${tone}` }), t(label)]),
    cell("sheet.indexed", at ? dateTime(at) : t("sheet.never")),
  );
}
setSheetBlock(sheetBlock);

/** The project logo, from index.html's favicon so the image is embedded once; the old bolt mark when absent. */
function brandLogo() {
  const src = document.querySelector("link[rel='icon']")?.getAttribute("href");
  return src
    ? h("img", { class: "logo logo-image", src, alt: "", width: 24, height: 24 })
    : h("span", { class: "logo" }, icon("bolt", 15));
}

function setTheme(choice) {
  store.set("theme", choice);
  applyTheme(choice);
}
const cycleTheme = () => {
  const order = ["dark", "light", "system"];
  const next = order[(order.indexOf(store.get("theme", DEFAULT_THEME)) + 1) % order.length];
  setTheme(next);
  toast(t("theme.changed", { name: t(`theme.${next}`) }));
};

function renderNav() {
  const { page } = parseHash();
  const counts = ctx.summary
    ? {
        duplicados: ctx.summary.duplicates.groups,
        "codigo-muerto": ctx.summary.deadCode.candidates,
        obsidian: ctx.summary.notes,
      }
    : {};
  const link = (entry) =>
    h(
      "a",
      { href: hrefTo(entry.id), "aria-current": entry.id === page ? "page" : null, title: t(entry.label) },
      icon(entry.icon, 17),
      h("span", {}, t(entry.label)),
      counts[entry.id] !== undefined && h("span", { class: "count" }, fmt(counts[entry.id])),
    );
  const shown = PAGES.filter((entry) => entry.nav !== false);
  clear(nav).append(
    shown.filter((entry) => !entry.group).map(link),
    NAV_GROUPS.map((group) => [
      h(
        "div",
        { class: "nav-group", role: "presentation" },
        group !== "more" && h("span", {}, t(`nav.group.${group}`)),
      ),
      shown.filter((entry) => entry.group === group).map(link),
    ]),
  );
}

function notificationsMenu() {
  const existing = document.querySelector(".menu.notices");
  if (existing) {
    existing.remove();
    return;
  }
  const menu = h(
    "div",
    {
      class: "menu notices",
      role: "menu",
    },
    h("strong", {}, t("notice.title")),
    notices.length
      ? notices.map((n) =>
          h(
            "p",
            {
              class: `banner ${["bad", "warn"].includes(n.tone) ? n.tone : ""} mt-2`,
            },
            n.text,
            n.action && [
              " ",
              h(
                "button",
                {
                  class: "btn sm",
                  onclick: () => {
                    menu.remove();
                    n.action();
                  },
                },
                t("issues.view"),
              ),
            ],
          ),
        )
      : h("p", { class: "muted mt-2" }, t("notice.none")),
  );
  document.querySelector(".header").append(menu);
  const listener = new AbortController();
  const away = (event) => {
    if (!menu.contains(event.target) && !bell.contains(event.target)) {
      menu.remove();
    }
    if (!menu.isConnected) listener.abort();
  };
  // Deferred so the click that opened the menu does not close it; skipped when
  // the menu is already gone, so no listener is left behind.
  setTimeout(() => {
    if (menu.isConnected) document.addEventListener("click", away, { signal: listener.signal });
  }, 0);
}

const closeOnOutside = (menu, opener) => {
  const listener = new AbortController();
  const away = (event) => {
    if (
      event.type === "keydown"
        ? event.key === "Escape"
        : !menu.contains(event.target) && !opener.contains(event.target)
    ) {
      menu.remove();
    }
    if (!menu.isConnected) listener.abort();
  };
  setTimeout(() => {
    if (!menu.isConnected) return;
    const options = { signal: listener.signal };
    document.addEventListener("click", away, options);
    document.addEventListener("keydown", away, options);
  }, 0);
};

/** A header button that opens a short list to pick one option; picking closes it. */
function choiceMenu(button, label, options, current, onSelect) {
  const existing = document.querySelector(".pop.choice");
  existing?.remove();
  if (existing?.dataset.for === label) return;
  const header = document.querySelector(".header");
  const right = header.getBoundingClientRect().right - button.getBoundingClientRect().right;
  const menu = h(
    "div",
    {
      class: "pop choice",
      role: "listbox",
      "aria-label": label,
      "data-for": label,
      style: { top: "calc(var(--header-h) - 4px)", right: `${Math.max(8, right)}px` },
    },
    options.map(([id, text, iconName]) =>
      h(
        "button",
        {
          class: "choice-item",
          role: "option",
          "aria-selected": String(id === current),
          onclick: () => {
            menu.remove();
            onSelect(id);
          },
        },
        iconName && icon(iconName, 16),
        h("span", {}, text),
        id === current && icon("check", 14),
      ),
    ),
  );
  header.append(menu);
  menu.querySelector("[aria-selected=true]")?.focus();
  closeOnOutside(menu, button);
}

function languageButton() {
  const button = h(
    "button",
    {
      class: "btn sm choice-btn",
      "aria-haspopup": "listbox",
      "aria-label": t("header.language"),
      title: t("header.language"),
      onclick: () => choiceMenu(button, t("header.language"), LANGUAGES, getLang(), setLang),
    },
    getLang().toUpperCase(),
    icon("down", 12),
  );
  return button;
}

function themeButton() {
  const current = () => store.get("theme", DEFAULT_THEME);
  const button = h(
    "button",
    {
      class: "icon-btn",
      "aria-haspopup": "listbox",
      "aria-label": t("theme.label"),
      title: t("theme.label"),
      onclick: () =>
        choiceMenu(
          button,
          t("theme.label"),
          THEMES.map(([id, key, iconName]) => [id, t(key), iconName]),
          current(),
          (id) => {
            setTheme(id);
            button.replaceChildren(icon(THEMES.find(([theme]) => theme === id)[2]));
          },
        ),
    },
    icon(THEMES.find(([theme]) => theme === current())[2]),
  );
  return button;
}

function buildShell() {
  document.querySelector(".skip").textContent = t("common.skip");
  const collapsed = store.get("sidebar-collapsed", false);
  nav = h("nav", { class: "nav", "aria-label": t("nav.label") });
  status = h("span", { class: "status-pill", role: "status" });
  bell = h(
    "button",
    {
      class: "icon-btn relative",

      "aria-label": t("notice.title"),
      onclick: notificationsMenu,
    },
    icon("bell"),
  );
  const search = createGlobalSearch({
    commands: () => [
      ...pageCommands(),
      { title: t("palette.toggleTheme"), icon: "sun", run: cycleTheme },
      { title: t("palette.toggleSidebar"), icon: "panel", run: toggleSidebar },
      {
        title: t("header.refresh"),
        icon: "refresh",
        run: async () => {
          await boot(true);
          toast(t("header.refreshed"), "ok", 7000);
        },
      },
    ],
  });
  ctx.search = search;
  const toggleSidebar = () => {
    shell.classList.toggle("collapsed");
    store.set("sidebar-collapsed", shell.classList.contains("collapsed"));
  };
  shell = h(
    "div",
    { class: `shell ${collapsed ? "collapsed" : ""}` },
    h(
      "header",
      { class: "header" },
      h(
        "div",
        { class: "header-left" },
        h(
          "button",
          {
            class: "icon-btn menu-btn",
            "aria-label": t("nav.open"),
            onclick: () => shell.classList.add("open"),
          },
          icon("menu"),
        ),
        h(
          "a",
          { class: "brand", href: hrefTo("panel"), "aria-label": t("app.name"), title: t("app.name") },
          brandLogo(),
          h("span", { class: "brand-name" }, t("app.name")),
        ),
      ),
      h("div", { class: "header-center" }, search.el),
      h("div", { class: "header-right" }, status, bell, languageButton(), themeButton()),
    ),
    h(
      "aside",
      { class: "sidebar" },
      nav,
      h(
        "div",
        { class: "nav-foot" },
        h(
          "button",
          {
            class: "btn ghost hide-md justify-start",

            onclick: toggleSidebar,
            "aria-label": t("palette.toggleSidebar"),
          },
          icon("panel", 17),
          h("span", { class: "label" }, t("sidebar.collapse")),
        ),
      ),
    ),
    h("div", { class: "scrim", onclick: () => shell.classList.remove("open") }),
    (main = h("main", { class: "main", id: "contenido" }, (content = h("div", { class: "main-body" })))),
  );
  clear(app).append(shell, h("div", { class: "toasts", "aria-live": "polite" }));
}

async function route() {
  // The Dependencies page became each file's References tab on Files.
  if (/^#\/dependencias\b/.test(location.hash)) {
    const focus = new URLSearchParams(location.hash.split("?")[1] || "").get("focus");
    location.replace(hrefTo("espacio", focus ? { file: focus, tab: "refs" } : {}));
    return;
  }
  const { page } = parseHash();
  cleanup?.();
  cleanup = null;
  shell.classList.remove("open");
  renderNav();
  document.title = `${t(PAGES.find((p) => p.id === page)?.label)} · ${ctx.meta.project} · ${t("app.name")}`;
  clear(content).append(loading());
  try {
    const module = await PAGE_MODULES[page]();
    const root = h("div", { class: `page page-${page}` });
    clear(content).append(root);
    cleanup = (await module.render({ ...ctx, root, page, params: parseHash().params })) || null;
    main.scrollTop = 0;
    root.querySelector("#page-title")?.focus({ preventScroll: true });
  } catch (error) {
    clear(content).append(h("div", { class: "page" }, errorBox(error, route)));
  }
}

let booted = false;
async function boot(refresh = false) {
  try {
    const [meta, summary] = await Promise.all([api("meta"), api("summary")]);
    ctx.meta = meta;
    ctx.summary = summary;
    setCsrf(meta.csrf);
    notices = computeNotices(meta, summary);
    if (!booted) {
      buildShell();
      booted = true;
      // The browser's choices and the project's settings file agree from here on.
      syncSettings();
    }
    applyStatus();
    renderNav();
    if (refresh) await route();
  } catch (error) {
    clear(app).append(
      h(
        "div",
        { class: "page" },
        errorBox(error, () => boot()),
      ),
    );
    throw error;
  }
}

applyTheme(store.get("theme", DEFAULT_THEME));
matchMedia("(prefers-color-scheme: dark)").addEventListener(
  "change",
  () => store.get("theme", DEFAULT_THEME) === "system" && applyTheme("system"),
);
await boot()
  .then(route)
  .catch(() => {});
addEventListener("hashchange", () => {
  if (booted) route();
});

// A reindex (the dashboard's own watcher, the MCP server or the CLI) lands while the page is open:
// the status follows it every few seconds and whenever the tab comes back into view, and the page
// is drawn again with the new index, so nothing has to be reloaded by hand.
const STATUS_EVERY_MS = 15_000;
let reloadPending = false;
// Drawing the page again would discard text being typed (.mctignore, a review note, a search).
const typing = () => document.activeElement?.matches?.("textarea, input:not([type=radio], [type=checkbox])");
// Live updates stop while the tab is hidden or nobody has touched the page for the `pause` time
// (Settings), and the check itself is passive: it never keeps the server alive. Only a person's
// input, at most once a minute, counts as use (see `idle.rs`).
let checking = null;
// Consecutive failed checks: the server stops after its idle limit, and passive checks never count as use.
let failedChecks = 0;
async function followStatus(use = false) {
  if (!booted || document.hidden || (!use && livePaused())) return;
  // Activity supersedes a pending passive fetch so it can reach the server before the idle deadline.
  if (checking && (!use || !checking.passive)) return;
  const check = { passive: !use };
  checking = check;
  try {
    const before = ctx.meta?.generated;
    const meta = await api("meta", use ? {} : { passive: 1 }, "live-status");
    if (checking !== check) return;
    check.passive = false; // Keep subsequent checks out while a reindex redraws the page.
    ctx.meta = meta;
    failedChecks = 0;
    setCsrf(ctx.meta.csrf);
    notices = computeNotices(ctx.meta, ctx.summary);
    applyStatus();
    if (ctx.meta.generated !== before) reloadPending = true;
    if (reloadPending && !typing()) {
      reloadPending = false;
      await boot(true);
    }
  } catch {
    if (checking !== check) return;
    // The header keeps what it showed and the next check tries again. Two failures in a row
    // most likely mean the server has stopped: say so instead of showing an index that looks live.
    if (++failedChecks === 2) {
      notices = [{ tone: "bad", text: t("notice.serverStopped") }, ...notices];
      applyStatus();
    }
  } finally {
    if (checking === check) checking = null;
  }
}
setInterval(() => followStatus(), STATUS_EVERY_MS);
document.addEventListener("visibilitychange", () => followStatus(true));
trackUse(() => followStatus(true));
