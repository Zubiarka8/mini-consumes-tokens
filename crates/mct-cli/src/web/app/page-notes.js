// 09 · Obsidian: independent knowledge workspace (notes | list | viewer), read-only
import {
  h,
  clear,
  api,
  cancelApi,
  isAbort,
  patchQuery,
  onQuery,
  parseHash,
  listParam,
  fmt,
  copy,
  hrefTo,
  forget,
  toast,
  debounce,
} from "./core.js";
import {
  icon,
  pageHead,
  pagedLinks,
  pager,
  searchBox,
  filterGroup,
  activeChips,
  noResults,
  loading,
  errorBox,
  note,
  vaultSkippedText,
  emptyState,
  drawerButton,
  selectBox,
} from "./components.js";
import { markdownRenderer } from "./markdown.js";
import { graphView } from "./graph.js";
import { glGraph } from "./graph-loader.js";
import { t } from "./i18n.js";

// Older versions had views on this page; each became a filter or sort of the one list, and the
// graph its own page (`#/grafo`). Their links still land on the same notes.
const OLD_VIEWS = {
  backlinks: { rel: "with-backlinks", sort: "backlinks", order: "desc" },
  codigo: { rel: "with-code" },
  etiquetas: {},
};
// The list's orders: [sort, order, label key]. Most linked and most code come first.
const SORTS = [
  ["title", "asc", "obs.sort.title"],
  ["backlinks", "desc", "obs.sort.backlinks"],
  ["symbols", "desc", "obs.sort.symbols"],
];
// Each relation group holds options that exclude each other, so it is a single choice.
const REL_GROUPS = {
  code: ["with-code", "no-code", "duplicates", "dead-code"],
  backlinks: ["with-backlinks", "no-backlinks"],
};
// Facets an older or partial response may leave out.
const NO_FACETS = { folder: [], kind: [], tag: [] };
const CHIP_LABEL = {
  kind: (kind) => t(`obs.kind.${kind}`),
  tag: (tag) => `#${tag}`,
  rel: (rel) => t(`obs.rel.${rel}`),
};

function noteColor(note, selected) {
  if (note.id === selected) return "var(--primary)";
  if (note.orphan) return "var(--text-3)";
  if (note.hasCode) return "var(--accent)";
  return "var(--primary)";
}

function resolveRelative(from, target) {
  const parts = from.split("/");
  parts.pop();
  for (const piece of decodeURIComponent(target.split("#")[0]).split("/")) {
    if (piece === "..") parts.pop();
    else if (piece && piece !== ".") parts.push(piece);
  }
  return parts.join("/");
}

const SYMBOL_CHIPS = 8;
// Above this many notes the graph is drawn with WebGL: an SVG of that size is unreadable and slow.
const GL_MIN_NODES = 250;

// First readable paragraph of a note body as plain text, for the wikilink hover preview.
function excerptOf(body) {
  const paragraph = body
    .replace(/%%[\s\S]*?%%/g, "")
    .split(/\n{2,}/)
    .map((block) => block.trim())
    .find((block) => block && !/^(#{1,6}\s|```|~~~|\||>|-{3,}$)/.test(block));
  const plain = (paragraph ?? "")
    .replace(/!?\[\[([^\]|]*\|)?([^\]]*)\]\]/g, "$2")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[*_`~=]/g, "")
    .replace(/\s+/g, " ")
    .trim();
  return plain.length > 220 ? `${plain.slice(0, 217)}…` : plain;
}

// Obsidian resolves `[[Name]]` and `[[folder/Name]]` against note paths without
// regard to case or the .md suffix.
function wikiMatches(path, target) {
  const note = path.replace(/\.md$/i, "").toLowerCase();
  const wanted = target.replace(/\.md$/i, "").toLowerCase();
  return note === wanted || note.endsWith(`/${wanted}`);
}

export async function render({ root, page, params: initial }) {
  const graphPage = page === "grafo";
  // Older links opened the graph as a view of the notes: move them to the graph's own page.
  if (!graphPage && initial.get("view") === "grafo") {
    const moved = new URLSearchParams(initial);
    moved.delete("view");
    location.replace(hrefTo("grafo", moved));
    return null;
  }
  if (!graphPage && Object.hasOwn(OLD_VIEWS, initial.get("view"))) {
    const moved = new URLSearchParams(initial);
    for (const [key, value] of Object.entries(OLD_VIEWS[initial.get("view")])) moved.set(key, value);
    moved.delete("view");
    location.replace(hrefTo("obsidian", moved));
    return null;
  }
  const listHost = h("div", {});
  const viewer = h("div", { class: "inspector-col sticky" });
  const filtersHost = h("div", {});
  const chipsHost = h("div", { class: "notes-only" });
  const center = h("div", {});
  const drawer = { current: null };
  let facets = NO_FACETS;
  let selected = initial.get("note") || null;
  const previews = new Map();
  let lastQuery = "";
  let listGeneration = 0;
  let graphGeneration = 0;
  let graph = null;
  const q = () => parseHash().params;
  const listQuery = (params) => {
    return {
      q: params.get("q") || "",
      folder: listParam(params, "folder"),
      kind: listParam(params, "kind"),
      tag: listParam(params, "tag"),
      rel: listParam(params, "rel"),
      sort: params.get("sort") || "title",
      order: params.get("order") || "asc",
      page: Number(params.get("page") || 0),
      size: 40,
    };
  };
  const clearAll = () => {
    forget("obsidian");
    patchQuery({
      q: null,
      folder: null,
      kind: null,
      tag: null,
      rel: null,
      sort: null,
      order: null,
    });
  };

  // "Show in graph": the graph page with the same filters, centred on the note.
  const graphHref = (path) => {
    const params = new URLSearchParams(q());
    ["view", "page", "sort", "order"].forEach((key) => params.delete(key));
    params.set("note", path);
    params.set("focus", path);
    return hrefTo("grafo", params);
  };

  function drawFilters(params) {
    clear(filtersHost).append(
      h(
        "div",
        { class: "card filters" },
        h(
          "div",
          { class: "head" },
          h("h2", {}, t("filters.title")),
          h("button", { class: "btn ghost sm", onclick: clearAll }, t("filters.clear")),
          h(
            "button",
            {
              class: "icon-btn only-mobile",
              "aria-label": t("common.close"),
              onclick: () => drawer.current?.classList.remove("open"),
            },
            icon("x"),
          ),
        ),
        filterGroup({
          id: "kind",
          label: t("obs.kind"),
          options: facets.kind.map(([value, count]) => ({ value, label: t(`obs.kind.${value}`), count })),
          selected: listParam(params, "kind"),
          onChange: (x) => patchQuery({ kind: x }),
        }),
        Object.entries(REL_GROUPS).map(([group, options]) => relationSelect(params, group, options)),
        filterGroup({
          id: "folder",
          label: t("obs.folder"),
          options: facets.folder.map(([value, count]) => ({ value, label: value, count })),
          selected: listParam(params, "folder"),
          onChange: (x) => patchQuery({ folder: x }),
          search: true,
        }),
        // Generated notes carry no tags; the group only shows when some note has one.
        (facets.tag.length > 0 || listParam(params, "tag").length > 0) &&
          filterGroup({
            id: "tag",
            label: t("obs.tags"),
            options: facets.tag.map(([value, count]) => ({ value, label: `#${value}`, count })),
            selected: listParam(params, "tag"),
            onChange: (x) => patchQuery({ tag: x }),
            search: true,
          }),
      ),
    );
  }

  function relationSelect(params, group, options) {
    const chosen = listParam(params, "rel");
    const others = chosen.filter((rel) => !options.includes(rel));
    return h(
      "div",
      { class: "fgroup", "data-group": `rel-${group}` },
      h("span", { class: "fgroup-label" }, t(`obs.relGroup.${group}`)),
      selectBox({
        label: t(`obs.relGroup.${group}`),
        value: chosen.find((rel) => options.includes(rel)) || "",
        options: [["", t("obs.any")], ...options.map((rel) => [rel, t(`obs.rel.${rel}`)])],
        onChange: (x) => patchQuery({ rel: x ? [...others, x] : others }),
        cls: "wide",
      }),
    );
  }

  function drawChips(params) {
    const chips = [];
    for (const key of ["kind", "folder", "tag", "rel"])
      for (const v of listParam(params, key))
        chips.push({
          label: (CHIP_LABEL[key] || String)(v),
          remove: () => patchQuery({ [key]: listParam(params, key).filter((x) => x !== v) }),
        });
    if (params.get("q")) chips.push({ label: `“${params.get("q")}”`, remove: () => patchQuery({ q: null }) });
    clear(chipsHost).append(activeChips(chips, clearAll) || "");
  }

  // One line per note: what it describes (file, folder, other), its name, and how connected it is.
  // The note's own path is in the viewer and on hover; it only repeats the name with a prefix.
  const KIND_ICON = { file: "file", folder: "folder" };
  const noteCard = (n) => {
    const meta = [
      n.symbolCount > 0 && t(n.symbolCount === 1 ? "obs.symbol" : "obs.symbols", { n: fmt(n.symbolCount) }),
      n.backlinks > 0 && t(n.backlinks === 1 ? "obs.backlink" : "obs.backlinksN", { n: fmt(n.backlinks) }),
    ].filter(Boolean);
    return h(
      "button",
      {
        class: "note-card",
        "data-path": n.path,
        title: n.path,
        "aria-selected": String(n.path === selected),
        onclick: () => patchQuery({ note: n.path }),
      },
      h(
        "span",
        { class: "note-kind", "aria-label": t(`obs.kind.${n.kind}`) },
        icon(KIND_ICON[n.kind] || "note", 15),
      ),
      h(
        "span",
        { class: "note-name" },
        n.title,
        n.tags.slice(0, 3).map((tag) => h("span", { class: "note-tag" }, ` #${tag}`)),
      ),
      h("span", { class: "note-meta" }, meta.join(" · ")),
    );
  };

  async function ensureFacets(params) {
    if (facets.folder.length || facets.tag.length) return;
    try {
      facets = { ...NO_FACETS, ...(await api("notes", { size: 1 }, "facets")).facets };
      drawFilters(q());
    } catch {
      /* filters stay empty */
    }
  }

  async function drawList(params) {
    const generation = ++listGeneration;
    graphGeneration += 1;
    graph?.destroy();
    graph = null;
    cancelApi("notes");
    cancelApi("ngraph");
    drawFilters(params);
    clear(listHost);
    clear(center);
    if (graphPage) {
      await ensureFacets(params);
      if (generation !== listGeneration) return;
      return drawGraph(params);
    }
    clear(listHost).append(loading());
    try {
      const data = await api("notes", listQuery(params), "notes");
      if (generation !== listGeneration) return;
      facets = { ...NO_FACETS, ...data.facets };
      drawFilters(q());
      clear(listHost);
      if (!data.all) {
        listHost.append(
          emptyState({ iconName: "note", title: t("obs.emptyTitle"), text: t("obs.emptyText") }),
        );
        return;
      }
      if (data.truncated) listHost.append(note(t("obs.truncated"), "warn", "alert"));
      const skipped = vaultSkippedText(data.skipped);
      if (skipped) listHost.append(note(skipped, "warn", "alert"));
      if (!data.total) {
        listHost.append(noResults({ onClear: clearAll }));
        return;
      }
      const sorted = `${params.get("sort") || "title"}:${params.get("order") || "asc"}`;
      const sortSelect = h(
        "select",
        {
          onchange: (event) => {
            const [sort, order] = event.target.value.split(":");
            patchQuery({ sort: sort === "title" ? null : sort, order: sort === "title" ? null : order });
          },
        },
        SORTS.map(([sort, order, key]) =>
          h("option", { value: `${sort}:${order}`, selected: `${sort}:${order}` === sorted }, t(key)),
        ),
      );
      listHost.append(
        h(
          "div",
          { class: "row spread list-head" },
          h("p", { class: "list-count m-0" }, t("obs.found", { n: fmt(data.total) })),
          h("label", { class: "pick" }, h("span", {}, t("obs.sortBy")), sortSelect, icon("down", 14)),
        ),
        h("div", { class: "note-list" }, data.items.map(noteCard)),
        pager({
          page: data.page,
          size: data.size,
          total: data.total,
          onPage: (page) => patchQuery({ page }),
        }),
      );
    } catch (error) {
      if (!isAbort(error) && generation === listGeneration)
        clear(listHost).append(errorBox(error, () => drawList(q())));
    }
  }

  async function drawGraph(params) {
    const generation = ++graphGeneration;
    clear(listHost).append(loading());
    graph?.destroy();
    try {
      const data = await api(
        "notes-graph",
        {
          folder: listParam(params, "folder"),
          kind: listParam(params, "kind"),
          tag: listParam(params, "tag"),
          focus: params.get("focus") || "",
          depth: params.get("depth") || 2,
          orphans: params.get("orphans") || "",
          all: params.get("all") || "",
        },
        "ngraph",
      );
      if (generation !== graphGeneration) return;
      clear(listHost);
      const search = h("input", {
        class: "input",
        type: "search",
        placeholder: t("obs.graphSearch"),
        "aria-label": t("obs.graphSearch"),
        list: "ngraph-nodes",
      });
      const dl = h(
        "datalist",
        { id: "ngraph-nodes" },
        data.nodes.map((n) => h("option", { value: n.label })),
      );
      // Typing finds the best match without Enter: an exact name first, then the first name that
      // starts with, then contains, the text. Enter or picking from the list also opens the note.
      const findNode = (text) => {
        const needle = text.trim().toLowerCase();
        if (!needle) return null;
        const label = (n) => String(n.label).toLowerCase();
        return (
          data.nodes.find((n) => label(n) === needle) ||
          data.nodes.find((n) => label(n).startsWith(needle)) ||
          data.nodes.find((n) => label(n).includes(needle)) ||
          null
        );
      };
      const typed = debounce(() => {
        const hit = findNode(search.value);
        if (hit) graph.select(hit.id);
        else graph.clearSelection?.();
      }, 150);
      search.addEventListener("input", typed);
      search.addEventListener("change", () => {
        const hit = findNode(search.value);
        if (hit) {
          graph.select(hit.id);
          patchQuery({ note: hit.id });
        }
      });
      listHost.append(
        h(
          "div",
          { class: "toolbar" },
          search,
          dl,
          h(
            "label",
            { class: "field inline" },
            t("obs.orphans"),
            selectBox({
              label: t("obs.orphans"),
              value: params.get("orphans") || "",
              options: [
                ["", t("obs.orphans.all")],
                ["hide", t("obs.orphans.hide")],
                ["only", t("obs.orphans.only")],
              ],
              onChange: (x) => patchQuery({ orphans: x }),
            }),
          ),
          params.get("focus") &&
            h("button", { class: "btn sm", onclick: () => patchQuery({ focus: null }) }, t("obs.clearFocus")),
          params.get("focus") &&
            h(
              "label",
              { class: "field inline" },
              t("deps.depth"),
              h("input", {
                type: "range",
                min: 1,
                max: 6,
                value: params.get("depth") || 2,
                onchange: (e) => patchQuery({ depth: e.target.value }),
              }),
            ),
        ),
      );
      if (data.truncated)
        listHost.append(
          note(t("obs.graphTruncated", { n: data.nodes.length, total: data.total }), "warn", "alert"),
          h(
            "button",
            { class: "btn sm my-2", onclick: () => patchQuery({ all: 1 }) },
            t("graph.showAll", { n: fmt(data.total) }),
          ),
        );
      if (!data.nodes.length) {
        listHost.append(
          emptyState({ iconName: "graph", title: t("obs.noGraph"), text: t("obs.noGraphText") }),
        );
        return;
      }
      const nodes = data.nodes.map((n) => ({
        ...n,
        color: noteColor(n, selected),
        // Dots shrink as the graph grows so a large SVG graph stays a map, not a solid blob.
        radius: data.nodes.length > 400 ? 3 + Math.min(3, n.degree / 20) : 6 + Math.min(10, n.degree),
        title: `${n.label} · ${n.folder}`,
      }));
      // The API sends each edge as [from, to] positions in `nodes`.
      const edges = data.edges.map(([from, to]) => ({ from: data.nodes[from].id, to: data.nodes[to].id }));
      const onSelect = (node) => patchQuery({ note: node.id });
      // Large vaults are drawn by WebGL; the SVG graph stays for small ones and as the fallback.
      const createGl = nodes.length > GL_MIN_NODES ? await glGraph() : null;
      if (generation !== graphGeneration) return;
      graph = createGl
        ? createGl({
            nodes,
            edges,
            onSelect,
            labels: {
              aria: t("obs.graphLabel"),
              zoomIn: t("graph.zoomIn"),
              zoomOut: t("graph.zoomOut"),
              fit: t("graph.fit"),
              display: t("graph.display"),
              forces: t("graph.forces"),
              nodeSize: t("graph.nodeSize"),
              linkThickness: t("graph.linkThickness"),
              textThreshold: t("graph.textThreshold"),
              center: t("graph.center"),
              repel: t("graph.repel"),
            },
          })
        : graphView({ label: t("obs.graphLabel"), nodes, edges, onSelect });
      listHost.append(
        graph.el,
        h("p", { class: "muted small mt-2" }, t("obs.graphNote")),
        // The WebGL graph colours notes by community, so the SVG legend would be wrong there.
        !createGl &&
          h(
            "div",
            { class: "legend mt-2" },
            [
              ["var(--primary)", t("obs.legend.note")],
              ["var(--accent)", t("obs.legend.code")],
              ["var(--text-3)", t("obs.legend.orphan")],
            ].map(([c, l]) => h("span", {}, h("i", { style: { background: c } }), l)),
          ),
      );
    } catch (error) {
      if (!isAbort(error) && generation === graphGeneration)
        clear(listHost).append(errorBox(error, () => drawGraph(q())));
    }
  }

  async function showNote(path) {
    selected = path;
    cancelApi("note");
    root
      .querySelectorAll(".note-card")
      .forEach((el) => el.setAttribute("aria-selected", String(el.dataset.path === path)));
    if (!path) {
      clear(viewer);
      return;
    }
    clear(viewer).append(h("div", { class: "card inspector" }, loading()));
    try {
      const [n, render] = await Promise.all([api("note", { path }, "note"), markdownRenderer()]);
      if (selected !== path) return;
      const open = (target, wiki) => {
        const hit = wiki
          ? n.linksTo.find((l) => wikiMatches(l.path, target))
          : n.linksTo.find((l) => l.path === resolveRelative(n.path, target));
        if (hit) patchQuery({ note: hit.path });
        else toast(t("obs.unresolved", { name: target }), "info");
      };
      // Hover preview of a wikilink: the linked note's title and first paragraph. Only notes this
      // note links to are known, so anything else gets no preview. A failed or aborted request is
      // not cached, so hovering again retries it.
      const preview = async (name) => {
        const hit = n.linksTo.find((l) => wikiMatches(l.path, name));
        if (!hit) return null;
        if (!previews.has(hit.path)) {
          const request = api("note", { path: hit.path }, "preview").then((other) => ({
            title: other.title || hit.title || hit.path,
            excerpt: excerptOf(other.body) || hit.path,
          }));
          previews.set(hit.path, request);
          request.catch(() => previews.delete(hit.path));
        }
        return previews.get(hit.path);
      };
      const mdLink = `[${n.title}](${n.path.split("/").map(encodeURIComponent).join("/")})`;
      clear(viewer).append(
        h(
          "div",
          { class: "card inspector" },
          h(
            "header",
            {},
            h("div", {}, h("h3", {}, n.title), h("div", { class: "mono muted small" }, n.path)),
            h(
              "button",
              {
                class: "icon-btn",
                "aria-label": t("common.close"),
                onclick: () => patchQuery({ note: null }),
              },
              icon("x"),
            ),
          ),
          h(
            "div",
            { class: "row mb-3" },
            h(
              "button",
              { class: "btn sm", onclick: () => copy(n.path, t("common.pathCopied")) },
              icon("copy", 14),
              t("common.copyPath"),
            ),
            h(
              "button",
              { class: "btn sm", onclick: () => copy(mdLink, t("obs.linkCopied")) },
              icon("link", 14),
              t("obs.copyLink"),
            ),
            !graphPage &&
              h("a", { class: "btn sm", href: graphHref(n.path) }, icon("graph", 14), t("obs.showInGraph")),
          ),
          // The code the note describes comes first: jumping to it is why most notes are opened.
          n.codePath &&
            h("div", { class: "section" }, h("h4", {}, t("obs.code")), [
              h(
                "p",
                {},
                h("a", { href: hrefTo("espacio", { file: n.codePath }), class: "mono" }, n.codePath),
              ),
              n.symbols.length > 0 &&
                h(
                  "div",
                  { class: "chips" },
                  // The first few; the rest are one link away on Indexed code, filtered to this file.
                  n.symbols
                    .slice(0, SYMBOL_CHIPS)
                    .map((s) =>
                      h(
                        "a",
                        { class: "chip", href: hrefTo("codigo", { sel: s.id, dir: n.codePath }) },
                        s.name,
                      ),
                    ),
                  n.symbols.length > SYMBOL_CHIPS &&
                    h(
                      "a",
                      { class: "chip", href: hrefTo("codigo", { dir: n.codePath }) },
                      t("obs.moreSymbols", { n: n.symbols.length - SYMBOL_CHIPS }),
                    ),
                ),
              (n.duplicateKeys.length > 0 || n.deadCodeKeys.length > 0) &&
                h(
                  "p",
                  { class: "muted" },
                  t("obs.findings", { d: n.duplicateKeys.length, m: n.deadCodeKeys.length }),
                  " ",
                  n.duplicateKeys.length > 0 &&
                    h(
                      "a",
                      { href: hrefTo("duplicados", { dir: n.codePath, state: "all" }) },
                      t("nav.duplicados"),
                    ),
                  " ",
                  n.deadCodeKeys.length > 0 &&
                    h(
                      "a",
                      { href: hrefTo("codigo-muerto", { dir: n.codePath, state: "all" }) },
                      t("nav.muerto"),
                    ),
                ),
            ]),
          n.tags.length > 0 &&
            h(
              "div",
              { class: "chips mb-3" },
              n.tags.map((tag) =>
                h("button", { class: "tag", onclick: () => patchQuery({ tag }) }, `#${tag}`),
              ),
            ),
          n.frontmatter.length > 0 &&
            h(
              "details",
              { class: "section" },
              h("summary", {}, t("obs.frontmatter")),
              h(
                "dl",
                { class: "kv mt-2" },
                n.frontmatter.map(([k, v]) => [h("dt", {}, k), h("dd", { class: "mono small" }, v)]),
              ),
            ),
          h(
            "div",
            { class: "section" },
            render(n.body, { onNote: open, onTag: (tag) => patchQuery({ tag }), preview }),
          ),
          n.linksTo.length > 0 &&
            h(
              "div",
              { class: "section" },
              h("h4", {}, t("obs.links", { n: n.linksTo.length })),
              pagedLinks(n.linksTo, (l) =>
                h(
                  "div",
                  {},
                  h(
                    "button",
                    { class: "btn ghost sm", onclick: () => patchQuery({ note: l.path }) },
                    l.title || l.path,
                  ),
                ),
              ),
            ),
          n.backlinkList.length > 0 &&
            h(
              "div",
              { class: "section" },
              h("h4", {}, t("obs.backlinks", { n: n.backlinkList.length })),
              pagedLinks(n.backlinkList, (l) =>
                h(
                  "div",
                  {},
                  h(
                    "button",
                    { class: "btn ghost sm", onclick: () => patchQuery({ note: l.path }) },
                    l.title || l.path,
                  ),
                ),
              ),
            ),
        ),
      );
    } catch (error) {
      if (!isAbort(error) && selected === path)
        clear(viewer).append(
          h(
            "div",
            { class: "card inspector" },
            errorBox(error, () => showNote(path)),
          ),
        );
    }
  }

  const stable = (params) => [...params].filter(([k]) => k !== "note").join("&");
  const search = searchBox({
    value: initial.get("q") || "",
    placeholder: t("obs.searchPlaceholder"),
    label: t("obs.searchPlaceholder"),
    onInput: (v) => patchQuery({ q: v }),
  });
  const layout = h(
    "div",
    { class: "workbench notes-layout" },
    h("aside", { class: "filters-col" }, filtersHost),
    h(
      "div",
      {},
      h(
        "div",
        { class: "toolbar notes-only" },
        search,
        drawerButton(() => drawer.current),
      ),
      chipsHost,
      listHost,
    ),
    viewer,
  );
  drawer.current = layout.querySelector("aside");
  // The graph gets the whole width; the note a node opens floats over its right side.
  const syncLayout = () => {
    root.classList.toggle("graph-only", graphPage);
    layout.classList.toggle("graph-wide", graphPage);
    layout.classList.toggle("note-open", Boolean(selected));
    // The reader column only takes room once a note is open.
    layout.classList.toggle("inspect", graphPage || Boolean(selected));
  };
  root.append(
    graphPage ? pageHead(t("graph.title"), t("graph.subtitle")) : pageHead(t("obs.title"), t("obs.subtitle")),
    layout,
  );
  lastQuery = stable(initial);
  drawFilters(initial);
  drawChips(initial);
  await drawList(initial);
  await showNote(selected);
  syncLayout();
  const off = onQuery((params) => {
    search.sync(params.get("q") || "");
    const sel = params.get("note");
    if (sel !== selected) {
      showNote(sel);
      if (graph && sel) graph.select(sel);
    }
    syncLayout();
    root
      .querySelectorAll(".note-card")
      .forEach((el) => el.setAttribute("aria-selected", String(el.dataset.path === sel)));
    if (stable(params) !== lastQuery) {
      lastQuery = stable(params);
      drawChips(params);
      drawList(params);
    }
  });
  return () => {
    listGeneration += 1;
    graphGeneration += 1;
    off();
    root.classList.remove("graph-only");
    graph?.destroy();
    cancelApi("notes");
    cancelApi("ngraph");
    cancelApi("facets");
    cancelApi("note");
    search.destroy();
  };
}
