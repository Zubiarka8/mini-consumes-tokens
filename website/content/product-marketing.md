# Product Marketing Context

**Document version:** v1
**Last updated:** 2026-12-03

## Product Overview

**One-liner:** A local MCP server that indexes your code into a symbol graph, so your AI coding agent looks things up instead of reading whole files.
**What it does:** It parses a repository with tree-sitter into symbols (functions, classes, types) and their relations (calls, imports, references), stored in one SQLite file. AI agents query it through MCP tools; people use the same index from `mct-cli` and a local dashboard.
**Product category:** Code intelligence / code search MCP server for AI coding agents.
**Product type:** Open-source developer tool (Rust CLI + MCP server), runs on the user's machine.
**Business model:** 100% free. Apache-2.0. No paid plan, no paid add-on, no account, no usage limit, no telemetry.

## Target Audience

**Target companies:** Any team or solo developer that uses an AI coding agent (Claude Code, Codex, Cursor, Copilot, Gemini CLI, OpenCode, others) on a real codebase.
**Decision-makers:** The developer who installs it; a tech lead or platform engineer who rolls it out; a security reviewer who approves local tools.
**Primary use case:** Answer "where is this defined?", "what calls it?" and "what breaks if I change it?" without the agent reading whole files.
**Jobs to be done:**

- Give my agent the right context for a change, quickly and cheaply.
- Know the blast radius of a change before I make it.
- Find my way around a codebase I don't know yet.
  **Use cases:**
- Context for edits (`build_context_pack`)
- Change impact and PR review (`impact_analysis`, `diff_impact`)
- Onboarding (`get_project_overview`, dashboard atlas)
- Cleanup (`find_dead_code`, `find_duplicate_code`)
- Finding non-code files (`find_files`)

## Personas

| Persona                  | Cares about                                       | Challenge                                            | Value we promise                                            |
| ------------------------ | ------------------------------------------------- | ---------------------------------------------------- | ----------------------------------------------------------- |
| Developer using an agent | Fast, correct answers; context limits; token bill | Agent greps and reads whole files, fills its context | Short answers: a symbol, its callers, a context pack        |
| Tech lead                | Safe changes, review speed, team adoption         | Changes break callers nobody saw                     | Impact analysis and diff impact before merge                |
| Security reviewer        | Where code goes, what runs                        | Cloud tools send source off the machine              | Local only, no telemetry, static parsing, Apache-2.0 source |
| Budget owner             | Cost                                              | Agent token spend grows with repo size               | Free tool; fewer tokens per lookup on measured cases        |

## Problems & Pain Points

**Core problem:** To answer a structural question, an agent greps and reads whole files. Token cost grows with file size and false matches.
**Why alternatives fall short:**

- grep + read: finds text, not definitions; returns false positives; reads full files.
- Language servers: one language at a time, built for editors, not for agent tool calls.
- Cloud code search / embedding services: code leaves the machine; often paid; needs an account.
  **What it costs them:** Tokens, context window space, slower answers, missed callers.
  **Emotional tension:** "Did the agent see every caller?" "Is my code being uploaded somewhere?"

## Competitive Landscape

**Direct:** Other code-index MCP servers — compare on local-only, languages covered, license, cost. Do not name or make claims about specific products without dated sources.
**Secondary:** Language servers / IDE "find references" — accurate for one language, not exposed as agent tools across a polyglot repo.
**Indirect:** Letting the agent grep and read files (the default).

## Differentiation

**Key differentiators:**

- Runs locally; one SQLite file; no cloud, no telemetry.
- One index across 21 language parsers, including mixed-language repos.
- Works with any MCP client, plus a standalone CLI and a local dashboard.
- Free and Apache-2.0.
- Honest, reproducible benchmarks, including cases where it costs more.
  **How we do it differently:** Static tree-sitter parsing into a symbol graph, queried by small purpose-built tools.
  **Why that's better:** Short, structured answers instead of whole files.
  **Why customers choose us:** Hypothesis, not yet backed by interviews: privacy + zero cost + multi-language.

## Objections

| Objection                                 | Response                                                                                                      |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| "Is my code uploaded?"                    | No. Index built and read locally. Optional semantic build downloads a model once, then runs locally.          |
| "What's the catch / will it become paid?" | No paid plan exists. Apache-2.0 means every released version stays usable and modifiable under that license.  |
| "It's not type-aware."                    | True. Relations use names and parser evidence, not full type inference. Ambiguous results are marked as such. |
| "Another tool to maintain."               | Two binaries, one `init`, background reindex while the server runs; delete `.mct-index/` any time.            |

**Anti-persona:** Teams that need full type-resolved, compiler-accurate cross-references for one language (use that language's server); agents without MCP support; high-concurrency multi-client server deployments.

## Switching Dynamics

**Push:** Agent context fills with whole files; token bills; missed callers.
**Pull:** Short answers, free, local, many languages.
**Habit:** Agents grep by default; nothing to configure.
**Anxiety:** Setup time, trust in a new tool's results, security review.

## Customer Language

**Words to use:** index, symbol, caller, context pack, blast radius, local, free, open source.
**Words to avoid:** "AI-powered", "revolutionary", "zero tokens", unsupported percentage claims, "platform".
**Glossary:**

| Term         | Meaning                                                                      |
| ------------ | ---------------------------------------------------------------------------- |
| Symbol graph | Symbols plus their relations, from static parsing                            |
| Context pack | One tool result with a symbol's definition, callers, callees, deps and tests |
| MCP          | Model Context Protocol, how agents call tools                                |

## Brand Voice

| Attribute | Means                                 | Doesn't mean            | Example line                                                                      |
| --------- | ------------------------------------- | ----------------------- | --------------------------------------------------------------------------------- |
| Plain     | Short sentences, concrete nouns       | Dumbed down             | "Your code stays on your machine."                                                |
| Honest    | States limits and losing cases        | Self-deprecating        | "The measured cases, including the ones where it costs more, are in benchmarks/." |
| Technical | Names the tool, the file, the command | Jargon for its own sake | "`mct-cli --root . init` builds `.mct-index/`."                                   |

**Never use (and why):** Fake metrics or testimonials (none exist); "free trial" (there is nothing to upgrade to).

## Proof Points

**Metrics:** Public benchmark (BENCHMARKS.md, 2026-11-20, cl100k_base): context pack 355–1,683 tokens vs grep + read matched files 74,831–611,038 tokens on ripgrep, Requests and Preact. Outputs are not equivalent. Fixture benchmarks: context pack ~85% fewer tokens than chained lookups; `batch` 37–42% fewer than separate calls.
**Customers:** None to cite.
**Testimonials:** None. Do not invent any.

## Goals

**Business goal:** Adoption (installs, GitHub stars, active users).
**Conversion action:** Install and run `mct-cli --root . init`.

## Learnings

| Date       | Learning                                                                         | Evidence       | Applies to | Status |
| ---------- | -------------------------------------------------------------------------------- | -------------- | ---------- | ------ |
| 2026-12-03 | Product is 100% free with no paid options; never imply tiers, trials or upgrades | Owner decision | All copy   | active |

## Changelog

- v1 (2026-12-03) — Initial context, drafted from README, BENCHMARKS.md, docs/INSTALL.md and website docs.
