// 01 · Resumen del proyecto
import { h, fmt, ago, shortDate, hrefTo, store } from "./core.js";
import {
  icon,
  pageHead,
  selectBox,
  stateBadge,
  STATES,
  STATE_ORDER,
  stateLabel,
  emptyState,
  kindGroup,
} from "./components.js";
import { lineChart, donut, hbars } from "./charts.js";
import { openIssues } from "./issues.js";
import { t } from "./i18n.js";

const DAY = 86400;
const LINE_SERIES = [
  ["confirmed", "state.confirmed", "var(--danger)"],
  ["false-positive", "state.falsePositive", "var(--primary)"],
  ["resolved", "state.resolved", "var(--success)"],
  ["in-review", "state.inReview", "var(--info)"],
  ["dismissed", "state.dismissed", "var(--text-3)"],
];

/** A first visit has nothing to chart yet: point at the findings waiting for a first decision. */
function firstReviewActions(summary) {
  const actions = [];
  if (summary.duplicates.groups > 0)
    actions.push(h("a", { class: "btn primary", href: hrefTo("duplicados", "") }, t("dash.startDuplicates")));
  if (summary.deadCode.candidates > 0)
    actions.push(
      h(
        "a",
        { class: actions.length ? "btn" : "btn primary", href: hrefTo("codigo-muerto", "") },
        t("dash.startDead"),
      ),
    );
  return actions;
}

function activityChart(summary, range) {
  const events = summary.reviewActivity;
  if (!events.length)
    return emptyState({
      iconName: "chart",
      title: t("dash.noHistoryTitle"),
      text: t("dash.noHistory"),
    });
  const end = Math.floor(Date.now() / 1000 / DAY) * DAY;
  const days = Array.from({ length: range }, (_, i) => end - (range - 1 - i) * DAY);
  const byDay = new Map(events.map((e) => [e.day, e.counts]));
  const series = LINE_SERIES.map(([key, label, color]) => ({
    name: t(label),
    color,
    values: days.map((day) => byDay.get(day)?.[key] || 0),
  }));
  if (series.every((s) => s.values.every((v) => v === 0)))
    return emptyState({
      iconName: "chart",
      title: t("dash.noRecentTitle"),
      text: t("dash.noRecent", { n: range }),
    });
  return lineChart({ series, labels: days.map(shortDate), label: t("dash.activityTitle") });
}

function eventText(event) {
  const target = event.finding;
  const kind = target
    ? t(target.type === "duplicate" ? "common.duplicate" : "common.deadCode")
    : t("common.finding");
  return `${kind} · ${t(`dash.event.${event.to}`)}`;
}

const CHECK_ICON = { ok: "check", info: "info" };

// Findings that still need a decision: counted once by the server (`findings.pending`), only shown here.
const pendingOf = (summary, type) => summary.findings.pending?.[type] || 0;

/** Each analysis with its real outcome: the index, the two detectors, the import graph and the vault. */
function analysisState(summary, meta) {
  const index = {
    ready: ["ok", "dash.done"],
    stale: ["warn", "status.stale"],
    failed: ["bad", "status.failed"],
  }[meta.indexing.state] || ["info", "status.unknown"];
  const rows = [
    [t("dash.step.index"), ...index],
    [
      t("dash.step.duplicates"),
      ...(summary.duplicates.complete ? ["ok", "dash.done"] : ["warn", "dash.partial"]),
    ],
    [t("dash.step.dead"), "ok", "dash.done"],
    [t("dash.step.deps"), "ok", "dash.available"],
    [t("dash.step.notes"), ...(summary.notes > 0 ? ["ok", "dash.done"] : ["info", "dash.noNotes"])],
  ];
  // Files the index could not read or parse: listed here, opened in a dialog.
  const issue = (n, tone, label, kind, list) =>
    n > 0 &&
    h(
      "li",
      {},
      h("span", { class: `check-ico ${tone}`, "aria-hidden": "true" }, icon("alert", 12)),
      h("span", { class: "ellipsis" }, label),
      h("button", { class: "btn sm", onclick: () => openIssues(kind, list) }, fmt(n)),
    );
  return h(
    "ul",
    { class: "check-list" },
    rows.map(([label, tone, state]) =>
      h(
        "li",
        {},
        h(
          "span",
          { class: `check-ico ${tone}`, "aria-hidden": "true" },
          icon(CHECK_ICON[tone] || "alert", 12),
        ),
        h("span", { class: "ellipsis" }, label),
        h("span", { class: "state" }, t(state, { n: summary.duplicates.skipped })),
      ),
    ),
    issue(
      summary.health?.readFailures || 0,
      "bad",
      t("dash.healthFailed"),
      "read",
      meta.indexing.readIssues || [],
    ),
    issue(
      summary.health?.syntaxErrors || 0,
      "info",
      t("dash.healthSyntax"),
      "syntax",
      meta.indexing.syntaxIssues || [],
    ),
  );
}

/** The sheet's dominant figure: how many findings still wait for a decision, and where to start. */
function pendingLead(summary) {
  const total = pendingOf(summary, "duplicate") + pendingOf(summary, "dead-code");
  return h(
    "section",
    { class: "sheet-lead", "aria-labelledby": "lead-count" },
    h(
      "div",
      { class: "lead-main" },
      h(
        "p",
        { class: "lead-figure", id: "lead-count" },
        h("span", { class: "lead-n" }, fmt(total)),
        h(
          "span",
          { class: "lead-l" },
          total === 0 ? t("dash.leadClear") : total === 1 ? t("dash.leadPendingOne") : t("dash.leadPending"),
        ),
      ),
      total > 0 &&
        h(
          "p",
          { class: "lead-split" },
          h(
            "a",
            { class: "ink-warning", href: hrefTo("duplicados", "") },
            t("dash.leadDup", { n: fmt(pendingOf(summary, "duplicate")) }),
          ),
          h(
            "a",
            { class: "ink-danger", href: hrefTo("codigo-muerto", "") },
            t("dash.leadDead", { n: fmt(pendingOf(summary, "dead-code")) }),
          ),
        ),
    ),
    total > 0 && h("div", { class: "lead-actions" }, firstReviewActions(summary)),
  );
}

export function render({ root, summary, meta }) {
  let range = store.get("dash-range", 30);
  const body = h("div", { class: "stack" });
  const draw = () => {
    const states = summary.findings.states;
    const functions = (summary.kinds || [])
      .filter((k) => kindGroup(k.kind) === "function")
      .reduce((n, k) => n + k.count, 0);
    const segments = STATE_ORDER.map((state) => ({
      name: stateLabel(state),
      value: states[state] || 0,
      color: STATES[state].color,
    }));
    const lastIndexed = meta.indexing.lastIndexedAt;
    const recent = summary.recent;
    const decided = summary.findings.total - (states.unreviewed || 0);
    // Each figure appears once: what waits for a decision leads, then how the analysis went and what
    // was measured, then the decisions themselves.
    body.replaceChildren(
      pendingLead(summary),
      h(
        "div",
        { class: "grid two" },
        h("section", { class: "card" }, h("h2", {}, t("dash.analysisState")), analysisState(summary, meta)),
        h(
          "section",
          { class: "card" },
          h("h2", {}, t("dash.measured")),
          h(
            "dl",
            { class: "kv" },
            h("dt", {}, t("dash.files")),
            h("dd", {}, h("a", { href: hrefTo("espacio", "") }, fmt(summary.files))),
            h("dt", {}, t("dash.functions")),
            h("dd", {}, h("a", { href: hrefTo("codigo", { tab: "function" }) }, fmt(functions))),
            h("dt", {}, t("dash.notes")),
            h("dd", {}, h("a", { href: hrefTo("obsidian", "") }, fmt(summary.notes))),
          ),
          summary.languages.length > 0 &&
            h(
              "div",
              { class: "mt-3" },
              hbars({
                rows: summary.languages.slice(0, 6).map((l) => ({ name: l.language, value: l.symbols })),
                label: t("dash.languages"),
              }),
            ),
        ),
      ),
      h(
        "div",
        { class: "grid two" },
        h(
          "section",
          { class: "card" },
          h("h2", {}, t("dash.activityTitle")),
          h("p", { class: "muted small mb-2" }, t("dash.activityNote")),
          activityChart(summary, range),
        ),
        h(
          "section",
          { class: "card" },
          h("h2", {}, t("dash.recent")),
          decided > 0 && donut({ segments, centerLabel: t("dash.findings"), label: t("dash.reviewState") }),
          h(
            "ul",
            { class: "timeline" },
            lastIndexed &&
              h(
                "li",
                {},
                h("strong", {}, t("dash.scanDone")),
                h("div", { class: "muted small" }, ago(lastIndexed)),
              ),
            recent.map((event) =>
              h(
                "li",
                {},
                h(
                  "div",
                  {},
                  stateBadge(event.to, event.finding?.type),
                  " ",
                  event.finding
                    ? h(
                        "a",
                        {
                          href: hrefTo(event.finding.type === "duplicate" ? "duplicados" : "codigo-muerto", {
                            key: event.finding.key,
                            state: "all",
                          }),
                        },
                        event.finding.title,
                      )
                    : t("common.finding"),
                ),
                h(
                  "div",
                  { class: "muted small" },
                  `${eventText(event)} · ${event.at ? ago(event.at) : t("review.unknownTime")}`,
                ),
              ),
            ),
            !lastIndexed && !recent.length && h("li", { class: "muted" }, t("dash.noActivity")),
          ),
          recent.length > 0 &&
            h("p", { class: "mt-3" }, h("a", { href: hrefTo("revisiones", "") }, t("dash.allReviews"))),
        ),
      ),
    );
  };
  root.append(
    pageHead(t("dash.title"), t("dash.subtitle"), [
      selectBox({
        label: t("dash.range"),
        value: String(range),
        options: [
          ["7", t("dash.last7")],
          ["30", t("dash.last30")],
          ["90", t("dash.last90")],
        ],
        onChange: (v) => {
          range = Number(v);
          store.set("dash-range", range);
          draw();
        },
      }),
    ]),
    body,
  );
  draw();
}
