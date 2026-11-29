# Capability: language support

Status: Draft, not reviewed yet (2026-11-29). Describes `main` on that date.

Requirements every new parser, and every change to what a parser extracts,
must meet. Category requirements are in separate files; a change applies this
file plus each category its files need.

## Objective

A contributor or agent can make files of a new kind indexable so the MCP tools
answer questions about them, without changing `mct-core`, `mct-index`,
`mct-cli` or `mct-mcp-server` beyond the documented wiring, and without
reading the parser's code to learn what it extracts.

## How the project handles a file today

Verified in [AGENTS.md](../../../AGENTS.md#architecture),
[CONTRIBUTING.md](../../../CONTRIBUTING.md#adding-a-new-language) and
`crates/mct-languages/src/lib.rs::build_registry`:

- Source and markup files reach a parser by extension, through
  `LanguageRegistry`. Each `crates/mct-lang-<name>` crate implements
  `mct_core::LanguageParser` (`language_id()`, `file_extensions()`, `parse()`).
  `build_registry` registers 18 parsers.
- Dependency manifests and other non-source files are routed by file name in
  `mct-index` (`manifests.rs`), not through the registry. A parser can also
  claim a manifest's extension, so the same file gives dependencies and symbols
  ([ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md)).
- Parsers do not share one technology. The language crates use their own
  tree-sitter grammar and the grammar-neutral helpers in `mct-tree-sitter`.
  GDScript reads `.tscn` and `.tres` as text sections. A LuaRocks rockspec is
  read by a Lua-data reader in `mct-index` that folds constants and never runs
  the file. The requirements below are about behavior, not about how a parser
  is built.
- Parsers do not extract the same concepts. Code languages and markup
  languages have different feature sets in
  [features.md](../../../docs/02-crates/parsers/features.md), and each
  language marks inapplicable features with a reason in the
  [by-language checklist](../../../docs/02-crates/parsers/checklists/by-language.md).

## Categories

| Category | File | Parsers on `main` | Feature set |
|---|---|---|---|
| Programming language | [programming-language.md](programming-language.md) | Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, GDScript, Bash, PowerShell (13) | `FN`, `TY`, `DA`, `RE`, `SE`, `QU`, `ST` |
| Markup and style language | [markup-language.md](markup-language.md) | HTML, CSS, XML, XAML, Markdown (5) | `MK01`–`MK07` |
| Other format | [other-format.md](other-format.md) | Dependency manifests in `mct-index`; `project.godot`, `.tscn`, `.tres` claimed by the GDScript parser | None of its own: `LB01`, `ST03`, or the feature set of whatever the file yields |
| Mixed format | [Mixed formats](#mixed-formats), below, plus each category it contains | `.vue` and `.astro` (JS/TS parser), Blade templates (PHP parser), `project.godot` (manifest and source) | The union of its sections' sets |

Scripting languages (Bash, PowerShell, Lua, GDScript) are programming
languages here: they use the code feature set and mark more rows not
applicable. CSS is a style language, not markup, but it shares the markup
feature set, so it lives in the markup file.

## Common requirements

Each requirement names its source. **[Rec]** marks a recommendation of this
spec that no repository rule states yet. How to read the Source column:
[Rules and recommendations](../../README.md#rules-and-recommendations).

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LS-01 | Each extension has exactly one parser. A new parser does not claim an extension another parser owns. `LanguageRegistry::register` panics on a conflict at startup, a configuration error that repository content cannot trigger. | CONTRIBUTING step 2 | `crates/mct-languages` test `a_representative_extension_resolves_for_each_language` |
| LS-02 | `language_id()` is a stable lowercase identifier. It is stored in the `language` column of `files`. | CONTRIBUTING step 2, AGENTS.md architecture | Review |
| LS-03 | Parsing never executes, evaluates or loads the input, including inputs that are code in another language (a rockspec is Lua and is only read). | AGENTS.md "Adding a language" step 2, [library support](../../../docs/01-architecture/library-support.md) | Review; fuzz harness |
| LS-04 | No panic on repository content: no `unwrap`, `expect` or `panic!` on a path that processes it. This holds for every component that reads a file: a `LanguageParser`, a manifest format module or a query-time reader. What a component returns for input it cannot read is LS-17 for a parser and [other-format.md](other-format.md) for the rest. | AGENTS.md code style | CI Clippy with `-D clippy::unwrap_used -D clippy::expect_used -D clippy::panic`; fuzz harness |
| LS-05 | The crate depends on `mct-core` (and `mct-tree-sitter` when it uses tree-sitter) and knows neither SQLite nor MCP. Wiring is the root `Cargo.toml`, one dependency and one `register` line in `crates/mct-languages`, and the `fuzz-smoke` matrix entry. Nothing else in `mct-core`, `mct-index`, `mct-cli` or `mct-mcp-server` changes. | CONTRIBUTING steps 1 and 4 | `scripts/unix/new-language-check.sh <name>` |
| LS-06 | A need the shared crates do not meet is solved with an optional `LanguageParser` hook with a neutral default, not with language names in a shared crate. A new hook or a changed trait method is a cross-cutting change: open an issue first. | [ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md), AGENTS.md cross-cutting changes | Issue link in the change spec |
| LS-07 | The tree-sitter grammar dependency uses the full validated version with a caret; `Cargo.lock` is the exact pin. A grammar that needs local fixes is vendored under `vendor/` and patched in the root `Cargo.toml`, with the upstream issues and the condition for dropping the patch written next to it, as `tree-sitter-md` does. | [ADR-004](../../../docs/01-architecture/adrs/004-grammar-version-requirements.md), root `Cargo.toml` | Review of `Cargo.toml` |
| LS-08 | Constructs map to the existing symbol kinds and relation kinds. A new kind changes the shared model and the SQLite schema: issue first. | AGENTS.md cross-cutting changes, [language crate base](../../../docs/06-templates/lang-crate-base.md#mapping-the-ast-to-the-shared-index-model) | Review |
| LS-09 | A symbol's range covers its whole definition, so every relation lies inside its owner's range. Exceptions are bugs or documented decorator or attribute lines. | CONTRIBUTING, language corpus | `scripts/unix/corpus-report.sh <lang>` range check |
| LS-10 | A target the parser cannot prove stays unresolved or ambiguous. The parser never picks one of several same-named symbols, and never claims a relation it does not extract. | [ADR-002](../../../docs/01-architecture/adrs/002-qualified-relation-resolution.md), CONTRIBUTING corpus rules | Corpus `relation(...)` assertions |
| LS-11 | Tests: `tests/parse.rs` with the minimum cases of the category, including the syntax-error case; a corpus under `tests/corpus/` (`project/`, `expected.snap`, `malformed/`) whose `malformed/` files are all rejected, unless the grammar accepts any input and the opt-out names why; a `cargo-fuzz` harness in `fuzz/`. | CONTRIBUTING steps 5 and 5a, language corpus | `new-language-check.sh`; `cargo test -p mct-lang-<name>` |
| LS-12 | Limits are written down where they apply. A deliberate limit is stated in the parser's module doc and a test asserting it says `Known limit:`. A bug is fixed or asserted correctly under `#[ignore = "#NN: …"]`. Valid code the upstream grammar rejects is recorded as an upstream rejection in `internal/corpus-progress.md` and, when it shows up in an index, in `errors/REGISTRY.md`. | CONTRIBUTING, known bugs and limits | Corpus review checklist |
| LS-13 | Records move in the same PR: the feature status per language in the parser checklists, with totals (`python3 scripts/check-parser-checklists.py`); for a new language, the `README.md` language table and `internal/checklist.md`. | AGENTS.md contributor workflow, CONTRIBUTING step 6 | `check-parser-checklists.py`; `new-language-check.sh` |
| LS-14 | The change decides whether the language has a token source for repeated-code analysis (`build_token_sources` in `crates/mct-languages`) and records the result as `QU02` or `MK04`. | [features.md](../../../docs/02-crates/parsers/features.md), `crates/mct-languages` test `token_sources_cover_their_parsers_ids` | `cargo test -p mct-languages` |
| LS-15 | A use the parser can see is a relation, so `find_dead_code` does not report a used symbol. The dead-code consequences of the change are part of its acceptance. | [dead-code spec](../code-analysis/dead-code/spec.md) DC-03 | A dead-code test through the index |
| LS-16 | **[Rec]** A per-language note in `docs/02-crates/parsers/` only when the language has special behavior, security-relevant edge cases or macro-like syntax. Otherwise the checklists are enough. | [lang-spec-template](../../../docs/06-templates/lang-spec-template.md) | Review |
| LS-17 | A `LanguageParser` returns `ParseError::Syntax` for a syntax error in a file it claims. It applies to `LanguageParser` implementations only. A grammar that accepts any input has no syntax-error case, and its corpus opt-out says why (LS-11). A manifest format module is not a `LanguageParser` and does not return it. | AGENTS.md "Adding a language" step 2 | `tests/parse.rs` syntax-error test; corpus `malformed/` |

## Mixed formats

A mixed format holds sections of more than one category in one file. On
`main`:

| File | Owning parser | Sections modeled | Not modeled |
|---|---|---|---|
| `.vue` | JS/TS | `<script>` and `<script setup>` as TS or TSX at the file's own lines; template component tags as `renders`; script names read by template expressions as `references` | `<style>`, `src=` blocks, Pug templates, props, emitted events |
| `.astro` | JS/TS | Frontmatter and JavaScript `<script>` bodies as TypeScript at the file's own lines; component tags as `renders` | Template `{…}` expressions as code, `<style>`, content collections |
| `.blade.php` | PHP | Blade directives with literal names as `imports`; `<x-name>` as `references` | `@php` blocks, `{{ }}` expressions |
| `project.godot` | `mct-index` manifest module and the GDScript parser | Editor plugins as dependencies; autoloads as symbols | Computed resource paths |
| `.html` | HTML | Elements and `<link>`/`<script src>` imports | Inline `<script>` and `<style>` bodies (known limit) |

Sources: [CONTRIBUTING framework table](../../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table),
[library support](../../../docs/01-architecture/library-support.md),
[ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md),
[language gaps](../../../docs/02-crates/parsers/language-gaps.md).

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LSX-01 | One parser owns the file (LS-01). It handles every section it models. No parser on `main` hands a section to another registered parser, so a change that needs this is a design decision for the change spec. | LS-01; observed on `main` | Review |
| LSX-02 | An embedded section is parsed at the file's own line numbers, so ranges and relations point at the real file. | Vue and Astro rows above | Parser test with a section that does not start at line 1 |
| LSX-03 | **[Rec]** Each modeled section meets the requirements of its own category: a script section the programming-language file, a template the markup file. | This spec | The change spec lists the category of each section |
| LSX-04 | A section that holds data stays data (Astro keeps `<script type="application/ld+json">` as data). | [library support](../../../docs/01-architecture/library-support.md) | Parser test |
| LSX-05 | The change spec lists the sections it does not model, and the same list goes into the coverage record. | CONTRIBUTING framework table | Review |
| LSX-06 | A file that is both a manifest and a source goes through both paths: dependencies from the manifest module, symbols from the parser that claims its extension. Invalid UTF-8 drops its symbols and keeps the last good dependency list. | [ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md) | `crates/mct-index/tests/parser_hooks.rs` |

## What a change spec adds

A language change folder in `specs/changes/language-support/` holds what this
file cannot know:

- the category of the language and of each section of a mixed format;
- the grammar or reader, its version and why it was chosen;
- the extensions claimed, and a check that no other parser owns them;
- the mapping from constructs to symbol and relation kinds, as examples;
- every feature row of the category marked done, partial, not done or not
  applicable with its reason;
- decisions, known limits, upstream grammar rejections, risks and tasks.

## Commands

```sh
scripts/unix/new-language-check.sh <name>     # wiring, tests, fuzz and docs still missing
scripts/unix/check.sh -p mct-lang-<name>      # fmt, tests, CI Clippy, mct-eval
scripts/unix/corpus-report.sh <name> --bless --update-progress
scripts/unix/parse-probe.sh <files…>          # first syntax error and its line, without indexing
python3 scripts/check-parser-checklists.py
```

PowerShell has the same scripts in `scripts/windows/`.

## Open questions

- None recorded.
