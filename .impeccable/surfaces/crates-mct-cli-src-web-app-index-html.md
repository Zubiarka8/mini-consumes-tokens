---
version: 1
slug: "crates-mct-cli-src-web-app-index-html"
primary_target: "crates/mct-cli/src/web/app/index.html"
related_targets: ["crates/mct-cli/src/web/app/app.css"]
---

# Surface brief: local dashboard (`mct-cli web`)

Scope: every page of the dashboard (`crates/mct-cli/src/web/app/`). Mode: Operate.
Audience and job: developers reviewing duplicate and unused code one by one, and checking project status, often for long sessions (PRODUCT.md).
Constraints: dark and light themes, system fonts only, no external requests, same routes and controls, EN/ES.

## Direction contract

THESIS: The codebase is a drawing set; each page is a sheet and each decision a revision. It refuses the category's card-grid analytics panel (KPI tiles, rounded cards, one blue accent on grey).

OWN-WORLD: Dark is cyanotype: Prussian-blue ground, white linework, code on a deeper plate. Light is whiteprint: white paper, blue-violet line ink. Hairline rules, 2px corners, measuring grid on the page ground, tracked uppercase sheet labels, tabular numerals. Amber marks duplicates and red marks unused code on every page.

STORY: The user sees what is pending, opens the next finding, decides, and watches the count fall.

FIRST VIEWPORT: Standard top bar and left rail. Page title, then the title-block strip (sheet n/11, project, index state, indexed at) ruled under it. On Overview the pending count is the largest figure on the sheet, with the two review actions beside it; status and details sit in hairline-ruled cells, not cards.

FORM: Drawing Set, candidate 4 of 7 (assigned). seed:bbed47f354fc172e

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
