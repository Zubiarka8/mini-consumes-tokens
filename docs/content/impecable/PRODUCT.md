# Product

<!-- impeccable:product-schema 1 -->

Scope: the public website in `website/` (landing page and Fumadocs reference manual), published at https://zubiarka8.github.io/mini-consumes-tokens/.

## Platform

web

## Users

A developer who already works with an AI coding agent (Claude Code, Codex, Cursor, GitHub Copilot, Gemini CLI, OpenCode or another MCP client) on a real codebase. They come to the website to understand what mini-consumes-tokens does, install it, index a project and connect their agent within minutes. The documentation then serves them as a reference while they use it.

## Product Purpose

mini-consumes-tokens is a local MCP server and CLI that indexes a repository with tree-sitter into a symbol graph stored in one SQLite file. The agent asks the index where something is defined, what calls it and what a change would affect, and gets a short answer instead of reading whole files. The same index feeds a local dashboard (`mct-cli web`) and an Obsidian vault.

For the website, success means a visitor understands that value and runs `mct-cli --root . init` and `mcp-register` on their own project.

## Positioning

The website defends four claims together:

1. **Local and private.** Indexing and queries run on the user's machine. The index is one SQLite file in `.mct-index/`, with no cloud service and no telemetry.
2. **Fewer tokens.** The agent queries an index instead of reading whole files. The evidence is the public, reproducible benchmark in `BENCHMARKS.md`, with its caveats.
3. **Free and open.** 100% free, with no paid plan, trial or account. Apache License 2.0.
4. **A local dashboard.** Duplicate code, unused code, dependencies and Obsidian notes on `localhost`, with review decisions the CLI also reads.

## Operating Context

- Install with a one-line script (macOS, Linux, Windows) or from source with `cargo install`. Linux packages exist.
- Typical first session: `mct-cli --root . init`, `mct-cli --root . mcp-register`, restart the agent, ask where a function is defined.
- Works with any MCP client. `mct-cli` also runs without an agent, in scripts and CI.
- Documentation is the Fumadocs manual under `/docs/`, plus repository Markdown (`README.md`, `COMMANDS.md`, `docs/INSTALL.md`, `docs/USAGE.md`, `docs/content/` for the dashboard guide).

## Capabilities and Constraints

- 21 language parsers in one index, including mixed-language repositories.
- MCP tools include symbol search, callers, references, impact analysis, `diff_impact`, context packs, dead code, duplicate code, file search and `batch`.
- Relations resolve by name and parser evidence, not full type inference. Ambiguous results are labelled. Known limits are published in the docs (`/docs/limitations`).
- The website is a static Next.js export on GitHub Pages: no backend, analytics, sign-in, deployment service or other external service.
- The landing page is in English and Spanish. The documentation is English only.

## Brand Commitments

- Name: mini-consumes-tokens. Binaries: `mct-cli` and `mct-mcp-server`. Logo: `website/public/img/logo.png`.
- Voice: plain, technical and honest about limits. It states the cases where the product costs more, and names commands and files exactly.
- The product is free. Copy never implies paid tiers, trials or upgrades.

## Evidence on Hand

- `BENCHMARKS.md`, measured on 2026-11-20 with `cl100k_base`: on ripgrep, Requests and Preact, a context pack took 355–1,683 tokens, against 74,831–611,038 tokens to search and read the matched files. The outputs are not equivalent.
- `benchmarks/`: fixture measurements. A context pack used about 85% fewer tokens than chained lookups, and `batch` used 37–42% fewer than separate calls. The cases where it costs more are included.
- Checklists of language and library support under `docs/02-crates/parsers/checklists/`.
- **Absent:** customers, logos, testimonials, user counts and press. Future work must not invent any of them, nor any metric beyond the published benchmarks.

## Product Principles

1. **Show, don't claim.** Every number traces to a reproducible benchmark, and every limit is stated next to the claim it limits.
2. **Install first.** The shortest path is install, index, connect. Everything else supports that path.
3. **Local by default.** Nothing the website asks for or loads may send the visitor's code or data anywhere.
4. **Free means free.** No pricing tiers, gates or upsell patterns.
5. **The reference is the product.** Documentation accuracy outranks marketing polish.

## Accessibility & Inclusion

- Keyboard access for every control. Minimum touch targets of 44px, and 48px on mobile.
- `prefers-reduced-motion` honoured. A readable fallback for the WebGL atlas, which no essential action depends on.
