# Category: markup and style language

Status: Draft, not reviewed yet (2026-11-29). Applies with the
[common requirements](spec.md) `LS-01`–`LS-17`.

A markup or style language describes structure, content or presentation and
does not model functions, classes or variables: HTML, CSS, XML, XAML and
Markdown on `main`. CSS is a style language; it shares this feature set.

## Feature set

Defined in [features.md](../../../docs/02-crates/parsers/features.md#markup-and-style-languages):

| ID | Feature |
|---|---|
| MK01 | Find a definition: element, selector, heading or note by its name |
| MK02 | Find references: links to the element |
| MK03 | Dead code: markup is never reported |
| MK04 | Repeated code: `mct-cli duplicates` covers the language |
| MK05 | Import graph: local file edges |
| MK06 | File outline |
| MK07 | Exact text in strings |

## What the parsers on `main` index

The definition of "a named element" differs per language. A change spec
states its own and does not copy another language's.

| Language | Named things indexed | File links | Known limits |
|---|---|---|---|
| HTML | Selected elements (elements without IDs are not separate symbols) | `<link>` and `<script src>` imports; `<a href>` and `<img src>` are not imports | Inline `<script>` and `<style>` bodies are not parsed |
| CSS | Rules, full selectors and their class, id, tag and pseudo components | `@import` | No cascade or specificity; no declarations or values (by design) |
| XML | Selected elements | None | No relations |
| XAML | Selected elements and relations | Resource URIs, some skipped | Events from a fixed list |
| Markdown | Notes, headings, references, aliases, prose literals | Links, embeds, wikilinks | The grammar accepts any input, so the corpus opts out of `malformed/` |

Sources: [language gaps](../../../docs/02-crates/parsers/language-gaps.md),
[CONTRIBUTING framework table](../../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table).

## Requirements

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LSM-01 | The change spec defines which named things become symbols (elements with an id, selectors, headings, notes) and lists what stays out (unnamed elements, inline bodies). | MK01; table above | Parser test per named thing |
| LSM-02 | Only literal links become relations. The change spec lists which attributes or directives are imports and which are not. | MK02, MK05; HTML row above | Parser and index integration tests |
| LSM-03 | `find_dead_code` never reports markup. | MK03; by-feature checklist `QU01` ("markup; it has no dead code") | A dead-code test through the index that finds no markup candidate |
| LSM-04 | Embedded code (inline scripts, styles) is either modeled under the [mixed-format requirements](spec.md#mixed-formats) or recorded as a known limit. | LSX-03, LSX-05 | Review |
| LSM-05 | `tests/parse.rs` has a definition test, a link test, and a syntax-error test unless the grammar accepts any input. The code-language cases of CONTRIBUTING step 5 (functions, calls) do not apply. | CONTRIBUTING step 5 and the corpus opt-out; `new-language-check.sh` checks the syntax-error assertion | `scripts/unix/new-language-check.sh <name>` |
| LSM-06 | A grammar that accepts any input opts out of the `malformed/` rule with `standard_tests!(Parser, malformed_may_parse = "why")`. | CONTRIBUTING, invalid syntax | `cargo test -p mct-lang-<name> --test corpus` |
| LSM-07 | A link to a file of another category (an HTML `<link href="app.css">`) is recorded by the parser that reads the link. It is not a claim that the target's parser checked it. | CONTRIBUTING, corpus rules | Corpus header comment and assertions |

## Examples a change spec must give

- each kind of named thing and its symbol name;
- each link form that is an import, and one similar form that is not;
- the outline of a short file;
- an embedded section and how it is handled;
- a malformed file, or the reason the grammar accepts any input.
