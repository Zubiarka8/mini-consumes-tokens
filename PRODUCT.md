# Product

<!-- impeccable:product-schema 1 -->

Scope: the local dashboard served by `mct-cli web` (sources in `crates/mct-cli/src/web/app/`). The public website has its own record.

## Platform

web

## Users

Developers who work on a real codebase, usually alongside an AI coding agent (Claude Code, Codex, Cursor, Copilot or another MCP client). The dashboard serves two jobs equally:

- **Review:** go through duplicate code and unused code candidates one by one, compare fragments, and record a decision (confirm, not a duplicate, dismiss with a reason, resolved, it is used).
- **Status:** see the state of the project at a glance: how much is left to review, index and analysis health, syntax errors, import cycles, and recent activity.

Sessions can be long: people read code in the dashboard for extended periods.

## Product Purpose

mini-consumes-tokens indexes a repository with tree-sitter into a symbol graph in one SQLite file. The dashboard puts that index on `localhost`: duplicate code, unused code, files, indexed code, search, dependencies, Obsidian notes, statistics and settings, with review decisions that the CLI also reads (`--reviewed hide`). Success means the user knows what to review next, can decide with confidence, and sees the pending count go down.

## Positioning

The dashboard reads the same local index the agent queries, so every number and finding is something the user can act on in their editor or hand to their agent ("Copy for AI"). It runs on the user's machine, binds 127.0.0.1 only, and sends nothing anywhere.

## Operating Context

- Started with `mct-cli --root . web`; it prints a stable `http://localhost:<port>/` URL and stops after an idle timeout.
- Hash routes: `panel`, `espacio`, `duplicados`, `codigo-muerto`, `busqueda`, `dependencias`, `obsidian`, `codigo`, `revisiones`, `estadisticas`, `configuracion`.
- Filters live in the URL, so a view can be shared by link.
- Keyboard: Ctrl/Cmd K global search, page shortcuts listed in Settings.
- User guide: `docs/content/` (branch `docs/dashboard-guide`).

## Capabilities and Constraints

- Plain ES modules and one stylesheet (`app.css`), embedded in the `mct-cli` binary; no build step and no framework.
- **Dark and light themes are both required**, plus a "system" option.
- **System fonts only.** No hosted fonts and no font files embedded in the binary.
- No external requests of any kind: no CDN, analytics or remote assets.
- UI in English and Spanish (`i18n-en.js`, `i18n.js`).
- Dashboard JS tests and Prettier run in CI (`crates/mct-cli/tests/dashboard`).

## Brand Commitments

- Name: mini-consumes-tokens (MCT). Logo: the existing brand mark used in the top bar.
- Voice: plain, technical, honest about limits ("Limits of the analysis", "Partial (8 skipped)").
- Free and open source; the UI never implies paid tiers.

## Evidence on Hand

- Real data from any indexed repository; this repository itself indexes to about 1,865 files, 15,966 functions, 248 duplicate groups and 121 unused candidates.
- No customers, testimonials or usage metrics exist; none may be invented.

## Product Principles

1. **The next decision first.** The screen always makes clear what is pending and how to act on it.
2. **Code is the content.** Fragments, paths and symbols are read for long stretches; chrome stays out of their way.
3. **One meaning per colour.** A state or finding kind keeps the same colour on every page.
4. **Local and honest.** Show real measurements, label partial results, never decorate with fake data.
5. **Calm, not generic.** Distinct enough not to look like another SaaS template, quiet enough to work in for hours.

## Accessibility & Inclusion

- WCAG 2.2 AA contrast in both themes; visible keyboard focus; full keyboard operation.
- Touch targets of 44px on coarse pointers.
- `prefers-reduced-motion` keeps state changes visible without movement.
