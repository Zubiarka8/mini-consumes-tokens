# MCP tools reference

Full reference for exploring this repository with its own MCP tools. The short version is in the Dogfooding section of [AGENTS.md](../../AGENTS.md#dogfooding-exploring-this-repositorys-source).

## Skills and prompts

`mct-cli skills-register` installs the bundled `mct-*` workflows. Use
`--dry-run` to preview, `--agent claude,codex,cursor,copilot,opencode` to
choose clients explicitly, and `--global` for user-level skill directories.
Edited templates are preserved unless `--force` is supplied. A small manifest
in each skills directory identifies unmodified templates for upgrades and
retirement. Project registration also maintains a marked block in `AGENTS.md`
or `CLAUDE.md`; surrounding content is preserved.

Codex, Cursor and OpenCode share `.agents/skills`; Claude Code uses
`.claude/skills`; Copilot also gets `.github/skills`. The global Copilot
location is `.copilot/skills`. Copilot's project directory follows the
[VS Code skills documentation](https://code.visualstudio.com/docs/agent-customization/agent-skills),
while OpenCode documents `.agents/skills` as a
[compatibility location](https://opencode.ai/docs/skills).

`mct-cli mcp-register` detects clients and merges their MCP configuration.
`--agent` selects clients, `--dry-run` previews changes, and Codex registration
requires `--global` because its configuration is user-level. OpenCode gets
`mcp.<name>` with `type: local` and the command as one array.
The MCP server also advertises named prompts for clients without skills. These
describe workflows and do not run queries; the tools remain callable under
Tool Attention even when hidden from `tools/list`.

How clients show them: Claude Code loads a skill when its description
matches the task, also offers it as `/mct-find`, and lists MCP prompts as
`/mcp__<server>__<prompt>`. VS Code Copilot loads skills from
`.github/skills` on demand and lists MCP prompts as `/mcp.<server>.<prompt>`.
Verified on 2026-11-21 with codex-cli 0.170.0 and opencode v2.0.26, each run with
an isolated home directory:
- **Codex:** `codex mcp list` shows the registered server as `enabled`.
- **OpenCode:** `opencode mcp list` shows `✓ mct connected`.
- **OpenCode's on-disk format:** `opencode mcp list` shows nothing for a
  server written under `mcp.servers.<name>`. `opencode debug config` prints
  `mcp.servers`, but that is its own parsed form, not the file format.
- **Codex skills:** the Codex binary names `.agents/skills`.
- **Not verified:** how Codex and OpenCode show skills and prompts in their
  menus, and anything about Cursor, which has no CLI here.

| Question | Tool and parameters |
|---|---|
| What symbols does a file or crate have, name unknown? | `list_symbols`. A file path matches exactly. A directory or crate path (no extension) matches as a prefix. `kind` and `language` narrow it. Use it first. |
| What is one file's shape (top-level declarations, bodies collapsed)? | `get_file_skeleton`, one file at a time. Use `list_symbols` first if you do not know which file. |
| What does an unfamiliar file, directory, crate or project look like? | `get_project_overview`: a capped, hierarchical digest (modules, key symbols, top callers) in one call. It is coarse, so switch to the two tools above once you know the file. |
| What is the directory and file layout? | `get_file_tree`: a plain, depth-limited tree with no symbol data, pruned of the noise directories reindexing skips (`target`, `node_modules`, `.git`). |
| Where is a PDF, image, audio clip, font, spreadsheet or any other file? | `find_files`: catalogued paths filtered by `query` words, `path`, `category` and `format` (aliases such as `jpg`, `tgz` normalize), with size, in path order and paged by `limit`/`offset`. It returns metadata only, never contents, and replaces walking the tree with `get_file_tree` or Glob. |
| Where is X defined? | `find_symbol` |
| Exact name unknown (`parse request`, `parseReq`, `http server`)? | `search_symbols_like`: BM25-ranked FTS5 match over each name split at camelCase, snake_case, kebab-case and acronym boundaries. An exact name always comes first. `limit` defaults to 10 (max 100). Also `offset`, `snippet_lines`, and optional `detail` (`overview`, `summary`, `detailed`) with `max_tokens`. `max_tokens` is an estimated budget for the whole response, not a model limit. A cut page says `next: offset=N`, and budgeted calls skip the cache. It is not exhaustive, so graph tools stay the source of truth for relations. |
| Only know what the code does (`load settings from disk`)? | `hybrid_search_like`: `search_symbols_like` fused with local-embedding similarity by weighted Reciprocal Rank Fusion. `alpha` runs from 0 (lexical only) to 1 (semantic only). If omitted, the query shape picks it: 0.1 for an identifier, 0.75 for prose, 0.5 otherwise. Also `top_k` (10, max 100), `offset`, `snippet_lines`, `detail` and `max_tokens`. The lexical side expands developer-verb synonyms and resolves `Type::member` and `module.fn` qualifiers. A `"double-quoted"` query is an exact phrase: lexical only whatever `alpha`, words consecutive and in order, with no prefix, synonym or any-word matching. A literal name match is boosted to first place. A second section lists prose string literals (error and log messages) that hold the phrase, as `path:line in <kind> <name> "text"`, case and diacritic insensitive. Today only `mct-lang-rust` (string literals) and `mct-lang-md` (paragraphs and table rows) extract them. The semantic half needs a `--features semantic` build of `mct-mcp-server` (`bge-small-en-v1.5` by default, `MCT_EMBEDDING_MODEL` to switch, downloaded on first use into `.mct-index/models`). Without it the tool returns the lexical ranking and says so on its first line. |
| Search by meaning only, with a cosine score and signature per hit? | `semantic_search`: the `top_k` (10, max 100) symbols nearest the query embedding, with no lexical side. `path` and `language` narrow it. It uses the same `semantic` build and stored vectors as `hybrid_search_like`. `mct-mcp-server --rebuild-embeddings` re-embeds everything and exits. |
| Who calls X directly? | `find_callers` |
| What does X call? | `find_calls` |
| Every reference to X (calls, imports, extends, implements, overrides, renders)? | `find_references`. A JSX/TSX element, or an Astro or Vue template tag naming a component, is a `renders` row (#636, #51). |
| Full blast radius before changing or removing X? | `impact_analysis`. Each affected test names its reason (`#[test]`, `path`, `name`) and whether it is `likely` (resolved) or `possible` (reached through an ambiguous relation). |
| What does this branch, or my uncommitted change, touch? | `diff_impact`: `base` (a commit, branch or tag; the diff starts at its merge base with the head) and `head` (omitted: the working tree, uncommitted changes included). Each changed definition, innermost only (the method, not its class), lists its callers, the tests that reach it within 8 hops (why each is a test, `confirmed` or `possible`) and the relations ambiguous between it and others. A definition the head removed is listed with the relations that still name it. A changed file the index holds with other bytes than the head's is named, and the answer is partial until a reindex. From a shell: `mct-cli impact --base main`, which reindexes first. |
| Does A reach B through calls, and by which hops? | `find_path`: `from` and `to` (exact names), `from_path`/`to_path`/`language` to pick a homonym, `direction` (`calls`, the default, or `references` to also follow a function passed as a value, a type named or a component rendered), `max_depth` (6, clamped to the maximum query depth). A breadth-first walk over resolved calls comes first, so a confirmed path is the shortest one. Only when there is none does a second walk step through ambiguous calls; that path is reported as possible, each ambiguous hop with its candidate count, never as confirmed. With no path, it says how many symbols it searched. |
| Which tests cover X, or which tests does this file hold? | `find_tests`: `symbol` (exact name) lists the tests that reach it within `depth` hops (2 by default, clamped to the maximum query depth), each with its reason (the declaring syntax such as `#[test]`, `test path` or `test name`), `likely` or `possible` (the relation to the symbol is ambiguous or unresolved) and its hop. Without `symbol`, it lists every function or method under `path` (or the whole project) that is a test, declared tests first, then the path convention, then the name convention. `path`/`language` pick the symbol's definitions; `limit`/`offset` page. Only Rust records declared tests today; a JS/TS `it(…)` callback is no symbol, so it is not listed. |
| What does class or interface X extend or implement, and what extends or implements it? | `type_hierarchy`: `symbol` (exact name), `direction` (`parents`, `children` or `both`, the default), `depth` (3 levels, clamped to the maximum query depth), `limit` (50 edges per direction; a cut walk says more exist). Each row is one `extends`/`implements` edge: its level, the file and line that declare it, the type, the type it names, the resolution and the definitions it reaches. A parent is followed through each of its candidates, so an ambiguous one still leads on; an unresolved or external parent (a library class) ends its branch. Each type is visited once, so a cycle stops. `path`/`language` pick which definitions of `symbol` the walk starts from. |
| Which files does this file or directory import, who imports it, any import cycle? | `get_dependency_graph`: `module` (repo-relative file or directory), `depth` (default 2, clamped to the maximum query depth), `limit`, `format` (`toon`), `export` (`dot` or `mermaid`). Only resolved imports are edges. A Go package of several files is one node, its directory. Unresolved and third-party imports are listed separately. It complements the symbol-level `impact_analysis`. |
| About to work on X: its definition, comment, source, callers, callees, dependencies and tests, without reading whole files? | `build_context_pack`: one call. It returns X's definitions with the comment or attribute block above them and the first `source_lines` lines (40, max 200). A longer body ends with a footer naming the hidden lines (`L491-L827`) and the `source_offset` (lines to skip, default 0) that pages to them; the doc comment shows on the first page only (#371). Then every related symbol once (roles merged, for example `caller,test:#[test]`; a test role names its reason) with its location and a one-line signature. File-level importers and unresolved callee names come as footers, and ambiguous callees go in a separate uncertain section, never picked, each with why (`receiver`: receiver type unproven; `candidates`: several definitions). `depth` walks both ways, `path` and `language` pick the definition of an ambiguous name, `limit` is 30, `format` is `toon`. For several symbols at once, pass `symbols` (up to 8 `{symbol, path?, language?}`): shared rows are listed once with roles like `callee@a+b`, under one `limit` and budget, and a cut pack says which symbol lost rows and how to get them back. Optional `detail` and `max_tokens` work as above: use `overview` to locate, and `detailed` with a budget when you need source. `overview` then `detailed` costs more than one call (ADR-016). It uses about 85% fewer tokens than `find_symbol` plus `find_calls`, `find_callers`, `impact_analysis` and reading the files (`crates/mct-mcp-server/tests/context_pack.rs`). |
| Candidate unused functions, classes, structs, enums, traits, interfaces or type aliases? | `find_dead_code`. A heuristic: zero indexed references, not true visibility. A reference resolved to another symbol, or marked external, does not count; an ambiguous one counts for every same-named symbol. |
| Server started with `MCT_TOOL_ATTENTION=1` (only `select_tools` listed)? | `select_tools` with the user's request first. It narrows `tools/list` and sends `tools/list_changed`. Every tool stays callable by name. |
| Several lookups whose queries you already know (`find_symbol`, `find_callers`, `get_file_skeleton`)? | `batch`: `queries: [{tool, args}]`, up to 25, any read-only tool (not `reindex`, not a nested `batch`). Each result sits under its own `[n] tool` header, and a failing sub-query is reported inline without failing the rest. It drops the per-call envelope, for at least 20% fewer tokens (measured in `crates/mct-mcp-server/tests/batch.rs`). |
| Is the index stale or healthy? | `get_indexing_status`. Use `reindex` only if it looks stale. |

`find_references`, `find_calls`, `find_callers` and `impact_analysis` also take `depth` (multi-hop breadth-first search beyond the direct hit, default 1, clamped to 32) and `offset` (pagination past `limit`). Try `depth` before you chain calls by hand to walk the relation graph further out.

For context packs and symbol searches, the estimated token limit includes
headings, status notes and literal matches. If those would exceed the limit,
the response gives compact retry advice when it fits. At the smallest budgets
it may contain only `…`. A `retry offset=N` instruction means to raise
`max_tokens` and retry that page.

## Markdown literal search

Use `hybrid_search_like` with a double-quoted phrase. `search_symbols_like` searches symbols only, even with quotes.

- Paragraphs and pipe-table header and body rows keep their Markdown source text with whitespace collapsed.
- Headings stay symbols. Frontmatter and code blocks are excluded from literals.
- The shared prose filter wants at least eight characters and two whitespace-separated words with letters, and rejects suspected secrets. It keeps the first 256 characters of each block and at most 500 distinct literals per file (the first occurrence supplies the line). Identifier-only or URL-only rows can therefore drop out.
- Files without a supported extension are not treated as Markdown.
- After upgrading an existing index to Markdown literal extraction, run `mct-cli --root <project> reindex --force` once, because unchanged files are otherwise skipped. The parser change needs no schema migration.
- Exact-phrase literal search works without the optional semantic feature.

## Progressive tool discovery

`discover_tool_categories` lists every registered tool's name and one-line purpose, grouped by category, with no input schemas. It is a cheap first call for a client that wants to defer the schema payload. `get_tool_schema` then returns one named tool's full input schema, description and contract (`PRE`, `POST` and `EFFECTS` from `tools.ttc`) on demand.

Both are additive. The standard MCP `tools/list` handshake still returns every tool's full schema up front, so ordinary clients are unaffected. These two tools only help a client built to use them.
## MCP prompts

The server also advertises the `prompts` capability. `prompts/list` returns the
same workflows as the `mct-*` skills, under the skill's name without the prefix:
`overview`, `tree`, `skeleton`, `symbols`, `find`, `search`, `meaning`,
`callers`, `calls`, `refs`, `impact`, `context`, `deps`, `dead-code`,
`duplicates`, `status` and `reindex`. `prompts/get` returns one user message
with the steps and the argument filled in; the argument is named like the
parameter of the first tool the prompt calls (`symbol`, `function`, `path`,
`query`, `name`, `module`).

A missing required argument, an argument the prompt does not take, or an unknown
prompt is `invalid_params`. Asking for a prompt runs no tool and does not
change `tools/list`. Every prompt starts by saying that, with Tool Attention
on, `tools/list` shows `select_tools` only and has to be called first; the tools
themselves stay callable by name. A test in `mct-cli` keeps each prompt equal to
its skill.
