# Contributing

Thanks for helping. This page covers how to get the project running and how a change reaches `main`. The extension points, such as adding a language, come after it.

## Getting started

You need Git and the Rust toolchain from [rustup](https://rustup.rs) (built and tested with Rust 1.96.0). On Windows, also install the "Desktop development with C++" workload from Visual Studio Build Tools.

```sh
git clone https://github.com/Zubiarka8/mini-consumes-tokens.git
cd mini-consumes-tokens
cargo build --workspace
```

Run the programs from the clone without installing them:

```sh
cargo run -p mct-cli -- --root . init
cargo run -p mct-cli -- --root . status
cargo run -p mct-cli -- --root . web
```

## Before you open a pull request

Run the same checks CI runs. One command prints a short summary and keeps the full logs in `target/script-logs/`:

```sh
scripts/unix/check.sh            # macOS and Linux
scripts\windows\check.ps1       # Windows PowerShell
```

It runs the formatting check, the tests, Clippy with unwrap, expect and panic denied, and the `mct-eval` quality gate. To check one crate, add `-p <crate>`.

The dashboard front end has its own tests. See [`crates/mct-cli/web-ui/README.md`](crates/mct-cli/web-ui/README.md) for the bundles and how to rebuild them.

## Working on a change

1. Start a branch in its own worktree, cut from `origin/main`: `scripts/unix/branch-worktree.sh <type>/<short-name>`. Types in use are `feat`, `fix`, `perf`, `docs`, `refactor`, `test`, `ci` and `chore`.
2. Keep the change small enough to review. A bug fix gets a test that fails without the fix. The [selection guide](docs/08-methodologies/selection-guide.md) suggests proportionate practices (TDD, a spec, acceptance tests, a risk register…) for the change; it does not add mandatory approval gates.
3. Write commit messages in English, as `type(scope): what changed`.
4. Open the pull request with `scripts/unix/publish-branch.sh <branch>`. `scripts/unix/pr-body.sh` drafts a description whose verification section comes from your last `check.sh` run.
5. When the branch is merged, remove its worktree.

Repository content (code, comments, docs, commit messages, issues and pull requests) is written in English. The full working rules are in [`AGENTS.md`](AGENTS.md). Security reports go through [SECURITY.md](SECURITY.md), not a public issue.

## Working with an AI assistant

Any editor or assistant works, and none is required. The project rules for agents live in one file, [AGENTS.md](AGENTS.md). It covers the English-only rule, how to explore this repository's source with its own MCP tools, the build and check commands, and the architecture rules. Longer references are in [docs/07-agents/](docs/07-agents/) and an agent opens them only when it needs them.

- Codex and other tools read `AGENTS.md` directly. `CLAUDE.md` in the repository root is a one-line pointer to `AGENTS.md`, because Claude Code reads `CLAUDE.md`. Check your tool's documentation for the instruction file it loads.
- If your tool reads another file (for example `.cursorrules`, `.github/copilot-instructions.md` or `GEMINI.md`), keep that file to a pointer too, along the lines of "Read `AGENTS.md` at the start of each session". Do not copy rules into it. Copies drift, and `AGENTS.md` stays the single source of truth.
- Change a rule in `AGENTS.md`, never in a pointer file. Keep `AGENTS.md` short: it is read at the start of every session, so put long reference material in `docs/07-agents/` and link to it.
- For instructions that apply only to your checkout, use a `LOCAL_INSTRUCTIONS.md`. It is optional, it never blocks a contribution, and it cannot override `AGENTS.md`.
- Do not put personal model choices, subscription limits or private agent state in shared files.

## What is already implemented

Before you pick a parser or framework task, check what the index already covers. The parser checklists in `docs/02-crates/parsers/` show it per language and per feature, with `[x]` done, `[~]` partial, `[ ]` not done and `[?]` not verified. Each one lists the checks it was built from.

- [By language](docs/02-crates/parsers/checklists/by-language.md): one checklist for each of the 25 languages, with a summary table of counts.
- [By feature](docs/02-crates/parsers/checklists/by-feature.md): each feature across all languages.
- [By library](docs/02-crates/parsers/checklists/by-library.md): framework and package support, and [by feature and library](docs/02-crates/parsers/checklists/by-feature-library.md).
- [Symbol coverage](docs/02-crates/parsers/symbol-coverage.md), [language gaps](docs/02-crates/parsers/language-gaps.md) and the [feature definitions](docs/02-crates/parsers/features.md).

A `[ ]` or `[~]` entry is a good place to start. If your change moves a mark, update the checklist in the same pull request.

## Adding a new language

Use this path when the repository needs to parse a new programming or markup
language and its files are not handled by an existing parser. Start with the
[language crate template](docs/06-templates/lang-crate-base.md), then follow
this checklist and finish with `scripts/unix/new-language-check.sh <name>`
(PowerShell equivalent: `scripts\windows\new-language-check.ps1 <name>`).
The shared requirements by category (programming, markup, other formats,
mixed formats) and a change-spec template are in
[`specs/`](specs/capabilities/language-support/spec.md).

This is the extension point most contributions will touch, so it gets its own checklist:

1. **New crate.** `crates/mct-lang-<name>`, depending on `mct-core` (path dependency), `mct-tree-sitter` (shared first-error/location helpers and `push_symbol`/`push_relation`, which the walker's same-named methods delegate to), `tree-sitter` and `tree-sitter-<name>` at the full version you validated, e.g. `"0.25.1"` (caret, not `=`; `Cargo.lock` is the exact pin — see [ADR-004](docs/01-architecture/adrs/004-grammar-version-requirements.md)). Start from the shared base in [docs/06-templates/lang-crate-base.md](docs/06-templates/lang-crate-base.md) so every language gets the same layout.
2. **Implement `mct_core::LanguageParser`:**
   - `language_id()` — a stable lowercase identifier (`"go"`, `"kotlin"`), stored in the index's `language` column.
   - `file_extensions()` — extensions this parser owns, without the leading dot. Two parsers can never claim the same extension (`LanguageRegistry::register` panics on conflict — a startup-time configuration error, not something repo content can trigger).
   - `parse()` — must never execute, `eval`, or otherwise run any part of the input; parsing is purely AST-based. A syntax error in the input is a `ParseError::Syntax` return value, never a panic — this method runs over arbitrary third-party source.
3. **No `unwrap()`/`panic!`** on any path that processes file content from the indexed repo. `.unwrap_or_default()` / early-return on `Option`/`Result` instead.
4. **Wire it in** — nowhere else in `mct-core`, `mct-index`, `mct-cli` or `mct-mcp-server` changes:
   - the root `Cargo.toml`: a `members` entry and a `[workspace.dependencies]` entry.
   - `crates/mct-languages`: one dependency in its `Cargo.toml`, one `registry.register(...)` line in `src/lib.rs::build_registry`, and a representative extension in that file's test. The CLI, the MCP server and `mct-eval` all index through this one registry, so they cannot ship different language sets.
   - the `matrix.crate` list in `.github/workflows/ci-nightly.yml`'s `fuzz-smoke` job, for the `fuzz/` harness from step 5a — otherwise CI silently never fuzzes it.
5. **Tests** in `crates/mct-lang-<name>/tests/parse.rs`:
   - A function-and-call extraction test.
   - At least one test covering the language's distinctive idiomatic syntax (generics for C#/Java, templates for C++, decorators for Python — whatever the equivalent is for your language).
   - A syntax-error case asserting `ParseError::Syntax`, not a panic.
5a. **Add a `cargo-fuzz` harness** (`crates/mct-lang-<name>/fuzz/`) — copy the structure of an existing one (e.g. `mct-lang-lua/fuzz/`): a standalone-workspace `Cargo.toml` (`[workspace]` empty table, so it stays out of the root workspace's members/lockfile) and one `fuzz_targets/parse_<name>.rs` calling `<Name>Parser::parse` on arbitrary bytes. Remember the CI matrix entry from step 4.
6. **Update docs:** the "Language coverage" section in `internal/checklist.md`, and the [parser checklists](docs/02-crates/parsers/checklists/by-language.md).

   `scripts/unix/new-language-check.sh <name>` (macOS/Linux) or `scripts\windows\new-language-check.ps1 <name>` checks steps 1–6 and lists whatever is still missing.
7. **Run the workspace test suite** (`cargo test --workspace`) and fix any regressions before opening a PR — or `scripts/unix/check.sh`, which runs the tests, the CI clippy invocation and the `mct-eval` gate and prints only a summary (see `scripts/README.md`).

## Framework/library coverage, beyond the language table

Use the library path when the language parser already handles the source files
and you are documenting or improving a framework-specific pattern. Start with
the [library module template](docs/06-templates/library-module-template.md).
That template distinguishes a focused regression test from actual production
support: tests alone do not add extraction behavior. The shared requirements
for libraries and frameworks are in
[`specs/capabilities/library-support/`](specs/capabilities/library-support/spec.md).

For dependency-manifest modules, JS/TS import/export modules, the boundary between package detection and framework parsing, and where framework tests go (`crates/mct-lang-<language>/src/libraries/<name>/`), see the [library support implementation map](docs/01-architecture/library-support.md). Update the table below in the same PR as any framework behavior change.

The [parser checklists](docs/02-crates/parsers/checklists/by-language.md) say which *languages* have a `LanguageParser`. It does not say how well the index captures the *frameworks/libraries* built on top of those languages — a `.tsx` file parses fine, but that doesn't mean every structural relationship a framework introduces is modeled. Tracked in [#51](https://github.com/Zubiarka8/mini-consumes-tokens/issues/51):

| Library/framework | Status | Gap |
|---|---|---|
| React (`.jsx`/`.tsx`) | Partial | Component opening/self-closing tags (`<Button />`) produce ordinary `References` from their enclosing function/method/module, available through `find_references`. DOM tags are excluded, closing tags do not duplicate uses, and member names retain qualification (`UI.Button`). Component logic and hooks remain ordinary symbols/`Calls`. There is no dedicated render relation, JSX attribute model, or framework-specific member/alias resolution. Advanced fixture [`examples/library-indexing/javascript-typescript/react-advanced`](examples/library-indexing/javascript-typescript/react-advanced): `import { X } from './X'` is ambiguous with the module; `extends Component` from `react` can resolve to a same-named repository symbol; heritage type arguments are not references. |
| Astro (`.astro`) | Partial | The JS/TS parser reads `.astro`: the frontmatter and the template's JavaScript `<script>` bodies are TypeScript at the file's own lines, component tags are `renders` from the file's module, and `getStaticPaths`, `src/pages/` endpoint handlers and middleware `onRequest` are possible entry points when `package.json` declares `astro`. Not modeled: template `{…}` expressions as code, `<style>` blocks, content collections, a moved `srcDir`. Advanced fixture [`examples/library-indexing/javascript-typescript/astro-advanced`](examples/library-indexing/javascript-typescript/astro-advanced): `interface Props` and `App.Locals` are dead-code candidates; `defineMiddleware` consts passed to `sequence` and `actions.x` uses record nothing. |
| Vue (`.vue` SFCs) | Partial | The JS/TS parser reads `.vue`: `<script>`/`<script setup>` blocks are parsed at the file's own lines (`lang="ts"`/`"tsx"` respected), template component tags (`<MyButton>`, `<my-button>` as `MyButton`, `<Form.Item>`) are `renders` from the file's module, and script names read in `{{ }}` or directive values (`@click="save"`) are `references`, so a `<script setup>` binding used only by its template is not dead. `<script setup>` compiler macros are external. Not modeled: `<style>` blocks, `src=` blocks, Pug templates, props/emitted events, globally registered or aliased components. Advanced fixture [`examples/library-indexing/javascript-typescript/vue-advanced`](examples/library-indexing/javascript-typescript/vue-advanced): imported helpers called only in `<template>` keep only their import; `defineAsyncComponent` locals compete with the SFC; a composable named after its file has an ambiguous named import. |
| jQuery | Partial | A plugin assigned to `$.fn.NAME`, `jQuery.fn.NAME` or `jQuery.prototype.NAME` is a method of `jQuery.fn`, so `$('.x').NAME()` lists it as a candidate (ambiguous: the receiver is unproven); `$.fn.extend({…})` methods are object-literal callbacks. Not modeled: a computed plugin name, another alias of `jQuery`, selector strings linked to HTML/CSS, `$.Deferred`/event names. |
| Lodash, Underscore | Partial | `_.map(…)` and every other `_.f(…)` is an external call when `_` is imported from `lodash`, `lodash-es` or `underscore`, bound only by `require` of one of them, or never bound in the file (a `<script>` global), so it no longer lands on a same-named project method. A name the same file adds with `_.mixin({…})` stays the project's. Not modeled: a mixin added in another file (reported external), calls on a `_.chain(…)` wrapper, per-method packages (`lodash.debounce`). |
| GSAP | Partial | `gsap.to(…)`, `gsap.timeline()`, `gsap.registerPlugin(…)` and the GSAP 2 `TweenMax`/`TweenLite`/`TimelineMax`/`TimelineLite` calls are external when the object is imported from `gsap`, bound only by `require('gsap')`, or unbound in the file. Not modeled: calls on a timeline value (member calls on an unproven receiver), effects registered with `registerEffect` and played through `gsap.effects`, plugin objects (`ScrollTrigger`), selector strings linked to HTML/CSS. |
| Modernizr | Partial | `Modernizr.addTest(…)`, `Modernizr.on(…)`, `Modernizr.mq(…)` and other calls on `Modernizr` are external when it is unbound in the file (the usual built script) or bound only by `require('modernizr')`. Not modeled: detected features read as properties (`Modernizr.webp`), the `.webp`/`.no-webp` classes on `<html>` linked to CSS rules. |
| CSS frameworks (Tailwind, Bootstrap, Bulma, etc.) | Partial by design | `mct-lang-css` indexes full selectors and their atomic class/id/tag/pseudo components (compound selectors, descendant combinators, escaped Tailwind utility names). No specificity/cascade modeling (would need a DOM, not an AST) and no indexing of declarations/values inside a rule's block — selectors only. This is a deliberate scope boundary, not a bug. |
| Laravel (PHP) | Partial | Routes → controller methods, `withRouting`, `view()`/Blade dependencies, Blade components, anonymous migrations and `composer.json` dependencies are extracted (Laravel 11/12 skeletons, documentation-derived fixtures). Not modeled: string route actions, middleware aliases, policy/listener auto-discovery (so `find_dead_code` reports them), config/route-name lookups, table names, Eloquent relationship kinds, Laravel 13. Details: [library support](docs/01-architecture/library-support.md#laravel). |
| Next.js | Partial | The exports Next.js loads by file name (App Router `page`/`layout`/`route` files, Pages Router pages and their `getStaticProps`/`getStaticPaths`/`getServerSideProps`, `pages/api` handlers, `_app`/`_document`/`_error`, root `middleware`/`proxy`/`instrumentation`) stay `find_dead_code` candidates with a possible-entry-point note when `<root>/package.json` declares a `next` major that reads them. Not modeled: the route graph, dynamic segments, layouts per subtree, rewrites/redirects, custom `pageExtensions`. Advanced fixture [`examples/library-indexing/javascript-typescript/nextjs-advanced`](examples/library-indexing/javascript-typescript/nextjs-advanced): route groups, `generateStaticParams`/`generateMetadata`, `loading`/`error`/`not-found` and the v16 `proxy.ts` are possible entry points; a server action passed to `useActionState` keeps only its import row. |
| Angular | Partial | A `@Component` imported from `@angular/core` links its class to the files it loads: `templateUrl` to the HTML template's module and `styleUrl`/`styleUrls` to each `.css` sheet's module, as `imports` pinned to the resolved path and language. The decorator is a call to `Component`. Not modeled: selectors and the template tags that use them, inline `template`/`styles`, Sass/Less sheets, routes, dependency injection. Advanced fixture [`examples/library-indexing/javascript-typescript/angular-advanced`](examples/library-indexing/javascript-typescript/angular-advanced): `inject(X)` and standalone `imports: [X]` keep only the import; a `loadComponent` target reached through `.then((m) => m.X)` is a false dead-code candidate; template-only method calls have no reference. |
| Python libraries (boto3, packaging, typing-extensions, certifi, idna, urllib3, charset-normalizer, Requests, cryptography, cffi, PySide6, CustomTkinter, Kivy, Pygame, Dear PyGui) | Partial | Application code using them is ordinary Python and is indexed; the tested patterns and gaps per library are in [library support](docs/01-architecture/library-support.md#python-libraries). Library source is not indexed. |
| Flask | Not modeled (audited) | Route decorators (`@app.route`, `@bp.get`, …) make HTTP entry points, but a blueprint's `url_prefix` is not applied. Functions passed to hooks by value are references, and a bare decorator is a reference. `@bp.before_app_request` and `MethodView.as_view(...)` record nothing for their target, so both targets are false dead-code candidates. Fixtures: [`examples/library-indexing/python/flask`](examples/library-indexing/python/flask), [`examples/library-indexing/python/flask-advanced`](examples/library-indexing/python/flask-advanced). |
| Django | Not modeled (audited) | Model, queryset, form and view code is ordinary Python: manager methods link through `Model.objects`. What Django reaches by convention records nothing, so it is a false dead-code candidate: class-based views (`X.as_view()`), `MIDDLEWARE`/`INSTALLED_APPS` dotted strings, `@receiver`, `@register.filter`, `@admin.register`, management `Command` classes and `QuerySet.as_manager()`. `include("app.urls")` adds no edge and `path()` routes are not entry points. Fixtures: [`examples/library-indexing/python/django`](examples/library-indexing/python/django), [`examples/library-indexing/python/django-advanced`](examples/library-indexing/python/django-advanced). |
| Express | Not modeled (audited) | Application code is ordinary JS/TS: handlers, middleware and services are symbols, imports link the app to its routers and controllers, and `express()`/`app.use` are unresolved calls. `router.get('/path', handler)` stores no route path or method: a same-file handler is an ordinary `references` value and an imported handler keeps only its import row. Fixture: [`examples/library-indexing/javascript-typescript/express`](examples/library-indexing/javascript-typescript/express). Advanced fixture [`examples/library-indexing/javascript-typescript/express-advanced`](examples/library-indexing/javascript-typescript/express-advanced): calls through an object returned by a service factory are `unresolved`; class methods link by receiver. |
| Fastify | Not modeled (audited) | Plugins, handlers, hooks and schemas are ordinary JS/TS symbols linked by imports; `Fastify()`, `register`, `addHook` and route shorthands are unresolved calls. A same-file plugin passed to `fp(…)` is a `references` value; imported handlers, hooks and schemas keep only their import rows. Route paths, prefixes, hook names and decorators (`this.catalog`) are not modeled. Fixture: [`examples/library-indexing/javascript-typescript/fastify`](examples/library-indexing/javascript-typescript/fastify). Advanced TypeScript fixture [`examples/library-indexing/javascript-typescript/fastify-advanced`](examples/library-indexing/javascript-typescript/fastify-advanced): `@fastify/autoload` directories add no edges, and decorators registered by string add no references. |
| Svelte / SvelteKit | Not modeled (audited) | `.svelte` files are not parsed (unregistered extension), so components, markup, `$props` and `$derived` add nothing. `.js` route modules, `.svelte.js` rune modules and `src/lib` are ordinary JS: `#lib` (`package.json` `imports`) resolves, `$lib` links only by unique name. File-based routes are not entry points: `load` and `GET` are dead-code candidates with no note. Fixture: [`examples/library-indexing/javascript-typescript/svelte`](examples/library-indexing/javascript-typescript/svelte). Advanced fixture [`examples/library-indexing/javascript-typescript/svelte-advanced`](examples/library-indexing/javascript-typescript/svelte-advanced) (SvelteKit 3): `sequence(...)` hooks reference their handles; calls inside form `actions` belong to the module; `handleError` and `.svelte.js` helpers used only from `.svelte` are dead-code candidates. |
| Nuxt | Not modeled (audited) | `.vue` and `.ts` files parse. Auto-imported composables, server utils and components link only by unique name (`resolved,name`) and add no graph edge. Nuxt/h3 globals (`defineEventHandler`, `useFetch`, `<NuxtLink>`) are unresolved; `~` aliases from generated config are not read. File-based routes are not entry points. Fixture: [`examples/library-indexing/javascript-typescript/nuxt`](examples/library-indexing/javascript-typescript/nuxt). Advanced fixture [`examples/library-indexing/javascript-typescript/nuxt-advanced`](examples/library-indexing/javascript-typescript/nuxt-advanced): path-prefixed components (`components/Product/Card.vue` as `<ProductCard>`) are unresolved; a member call such as `$fetch.create` can link by unique name to an unrelated top-level `create`. |
| Handlebars | Not modeled (audited) | `.hbs` templates are not parsed (unregistered extension): helper, block-helper and partial names in templates are not linked to the JS that registers them. `Handlebars.*` and environment calls are `unresolved`, not `external`. A helper passed by value to `registerHelper` adds no reference. Fixture: [`examples/library-indexing/javascript-typescript/handlebars`](examples/library-indexing/javascript-typescript/handlebars). |
| EJS | Not modeled (audited) | `.ejs` views are not parsed (unregistered extension): `include` and template variables are not linked. `res.render('view')` is an `unresolved` call with no edge to the view file. Values shared through `app.locals` add no reference. Fixture: [`examples/library-indexing/javascript-typescript/ejs`](examples/library-indexing/javascript-typescript/ejs). |
| Pug | Not modeled (audited) | `.pug` views are not parsed (unregistered extension): `extends`, `include`, blocks and mixins are not linked. `pug.compileFile` and `res.render` are `unresolved` calls with no edge to the view file. A function passed as a template local adds no reference. Fixture: [`examples/library-indexing/javascript-typescript/pug`](examples/library-indexing/javascript-typescript/pug). |

Extending `mct-core`'s symbol/relation model to represent generic "component renders/uses component" relationships (needed for React JSX, Vue, Svelte, Angular alike) is a schema/trait change — it falls under "Changing the `LanguageParser` trait, the SQLite schema, or an already-published MCP tool signature" below, not a per-language drive-by. Adding a new `mct-lang-vue`/`mct-lang-svelte` crate for SFC parsing follows the normal "Adding a new language" checklist above, but note SFCs mix `<template>`/`<script>`/`<style>` in one file, so the parser needs to walk more than one grammar/section.

## Language corpus (`tests/corpus/`)

Every `mct-lang-*` crate carries a long-fixture corpus ([#74](https://github.com/Zubiarka8/mini-consumes-tokens/issues/74)) that pins what the parser extracts from realistic code. The shared harness is `crates/mct-corpus`, which also holds the `parse_source` and `open_indexed` helpers used by the crates' `tests/parse.rs` and `tests/index_integration.rs`; review a corpus with `scripts/unix/corpus-report.sh <lang>` instead of reading `expected.snap`.

```text
crates/mct-lang-<name>/tests/
  corpus.rs                     standard_tests!(Parser) + language-specific assertions
  corpus/project/<scenario>/…   the index root, one directory per app/scenario
  corpus/expected.snap          golden symbols and relations (--bless regenerates it)
  corpus/malformed/             at least one large file the parser must reject
```

**What goes in `project/`:**
- **Code an application team would write and maintain.** Files reference each other the way a real project does, and they cover the language's constructs, not just `print`/`if`. No padding to reach a line count, and no copied, recreated, or generated third-party code: no CSS framework bundles, no JIT/compiler output, no vendored libraries.
- **External dependencies stay external.** Name each one with an exact version, for example `bootstrap@5.3.3` in a header comment or a manifest the scenario already needs. Test the app's own code against it.
- **One directory per scenario**, for example `bootstrap-shop/` or `django_site/`, not one per framework. A short header comment in the scenario's main file says which parser reads it, which framework and version, what code is owned, and which relations the parser is expected to extract.
- **Don't claim relations MCT does not extract.** A `render_template("x.html")` call is not an edge to the template. An HTML `<link href="app.css">` is an HTML import; it doesn't mean the CSS parser checked that link.
- **Size.** At least 5 files of 300–700 lines. Other files may be shorter, so a project keeps its natural shape (a small `urls.py` next to `models.py`). No file may exceed 700 lines. `assert_size` enforces this.

**Invalid syntax:**
- Every file in `malformed/` must end in `ParseError::Syntax`; `assert_malformed_rejected` enforces it. A fixture that parses proves nothing. Only a grammar that accepts any input may opt out, with `standard_tests!(Parser, malformed_may_parse = "why")`, Markdown for example.
- Valid code the upstream grammar rejects stays out of `project/`. Reproduce it with `scripts/unix/parse-probe.sh` on a one-line file and record it as an upstream rejection, with its issue when there is one, in this language's row of `internal/corpus-progress.md` and in [`errors/REGISTRY.md`](errors/REGISTRY.md) when it shows up in an index. Never attribute it to the local parser.

**Known bugs and limits:**
- **Fix small, well-scoped parser bugs in the corpus PR**, with a test that fails before the fix.
- **For a larger bug, assert the correct behavior in a test marked `#[ignore = "#NN: what is wrong"]`.** Use `#[ignore = "bug, not filed yet: …"]` until the issue exists. Never assert the buggy output as if it were correct.
- **A limit by design** (a construct the parser deliberately doesn't model) may be asserted as current behavior. Its comment must say `Known limit:` and point to the parser's module doc that states it.

**Ranges and the relation metric:**
- A symbol's range covers its whole definition, so every relation lies inside its owner's range. The report's "relation outside its `from` symbol's range" check lists the exceptions; each one is a bug or a documented decorator/attribute line.
- The **"name-matched across files"** count (snapshot `(name-matched: path)`, report, progress table) counts relations whose target *name* is defined in another corpus file. It is not resolution: a call to the standard library's `get` matches any `get` in the corpus. Assert the cross-file relations that matter one by one with `Corpus::relation`.

**Review checklist** for a corpus PR:
- [ ] `corpus-report.sh <lang> --bless --update-progress` ran; the `expected.snap` diff is understood line by line, and the progress row matches the report.
- [ ] Every checked-in file is owned application code: no padding, bundles, or generated output. Dependencies are named with a version.
- [ ] Each scenario's header comment matches what the parser actually extracts.
- [ ] `malformed/` is rejected, or the opt-out names its reason.
- [ ] No test asserts a bug as correct. Bugs are fixed or `#[ignore = "#NN…"]`, and limits are labelled `Known limit:`.
- [ ] The report's heuristic hits are explained: fixed, ignored with an issue, or a documented limit.
- [ ] Grammar rejections are kept apart from parser bugs, each with a repro.
- [ ] Cross-file claims are individual `relation(...)` assertions, not the name-matched count.

### Malformed fixtures and the working index

Indexing this repository reports each `malformed/` file as a parse failure (`errors/REGISTRY.md` ERR-003). That is expected: the fixtures and their rejection test stay. In a working index used day to day, though, they bury a real failure among 16 expected ones. To keep them out of *your* index only, add this line to your local `.mctignore` (the file is in `.gitignore`, so each checkout keeps its own) and run `mct-cli --root . reindex`:

```text
crates/*/tests/corpus/malformed/
```

The corpus tests read the fixtures from disk, and a CI checkout has no `.mctignore`, so neither is affected. Exclude only expected rejections this way, never an unexpected failure, and record `errors/` observations from an index without the line.

## Indexing coverage (`tests/coverage/`)

Next to the corpus, a language crate can carry a small checklist of what it
must index: `tests/coverage/` holds short source files with one of each
construct (globals and locals, functions with and without parameters and
return types, classes, superclasses, methods, routes, language features,
library patterns), and `tests/coverage/expected.toon` lists the symbols,
relations, declaration details, HTTP routes, entry points and absent names
the parser must produce. `tests/coverage.rs` calls
`mct_corpus::coverage::check`, which prints one `ok`/`MISSING` line per row
and the symbols the manifest does not list, and fails on a missing row:

```sh
cargo test -p mct-lang-swift --test coverage -- --nocapture
```

Write a row from the language and the crate's documented contract, not from
the parser's output. A miss is either a parser gap to fix or a documented
decision; in the second case, change the row and cite the decision.

`tests/unused/` does the same for dead code: a small project with used and
unused functions and types, including library patterns a framework calls by
convention (route handlers, rendered components, `@main`, a function stored
as a callback). Its `expected.toon` has a `dead{file,name}` table (must be
reported unused) and an `alive{file,name}` table (must not be), and
`tests/unused.rs` calls `mct_corpus::coverage::check_dead_code`. When a use
crosses languages (an HTML `onclick` calling a script function), it calls
`check_dead_code_with` with every parser involved.

`tests/duplicates/` does the same for duplicate code: renamed copies of the
same functions, methods and library patterns, and look-alikes that differ in
structure. Its `expected.toon` has a `clones{group,file,name}` table (each
group must come out as exactly one duplicate group) and a
`distinct{file,name}` table (in no group), and
`tests/duplicates_coverage.rs` calls `mct_corpus::coverage::check_duplicates`,
which also fails when a function is skipped because the token source's
callable span does not match the indexed symbol.

## Adding a new MCP tool, and the TTC description format

`crates/mct-mcp-server/src/server.rs` defines each tool's name, parameters and `#[tool(...)]` attribute, but that attribute's `description` is only a short fallback literal — the description an MCP client actually receives comes from `crates/mct-mcp-server/src/tools.ttc`, parsed by `crates/mct-mcp-server/src/ttc.rs` and applied to the tool router in `MctServer::new`. This is TTC (Tool Terse Catalog): a compact `WHEN`/`ERR`/`TAGS` format that replaced long prose descriptions to shrink the catalog's token footprint (~68% smaller, measured when the format was introduced; the catalog now has 23 tools by default, 24 with the opt-in `select_tools`) without dropping the "when to use this" / "when NOT to" information an agent actually needs.

When adding a tool, add a block to `tools.ttc`:

```
TOOL your_tool_name
WHEN one line: when an agent should reach for this tool.
ERR  one line: what NOT to use it for, or its caveats/failure modes.
TAGS comma-separated short keywords, for discovery.
PRE  contract: what must hold before a call (required args, scope).
POST contract: what a successful call returns.
EFFECTS none|read|write; what it touches.
```

`PRE`/`POST`/`EFFECTS` are the tool's contract (issue #17). They stay out of the catalog description; `get_tool_schema` shows them on demand. The `EFFECTS` class (`none`, `read` or `write`, the text before `;`) sets the MCP `readOnlyHint`/`destructiveHint` annotations, and `batch` refuses any tool not marked read-only. Every successful call must return some text; the server rejects an empty success as a contract violation.

Every field may appear in any order after the `TOOL` line, but each must appear exactly once, on a single line — no wrapping. A line starting with `#` is a comment anywhere in the file. `ttc::parse` never panics on malformed input (a missing/duplicate field, an unrecognized line, a bad `TOOL` header, an unknown `EFFECTS` class all return a `TtcParseError`); if it fails at server startup, `MctServer::new` logs a warning and falls back to every tool's compiled-in `#[tool(description = "...")]` literal instead of refusing to start.

`scripts/unix/new-tool-check.sh <tool>` (macOS/Linux) lists every place a new tool must be wired into and which ones still miss it.

Two tests keep `tools.ttc` and `server.rs` from drifting apart:
- `ttc::tests::catalog_source_parses_and_covers_every_known_tool` (in `ttc.rs`) checks `tools.ttc` parses and has exactly one block per name in `ttc::KNOWN_TOOL_NAMES` — update that list when adding/removing a tool.
- `catalog.rs` (integration test) checks the *live* tool router's installed descriptions actually equal `tools.ttc`'s expansion, not the compiled-in fallback.

## Windows build prerequisites

Building this workspace on Windows needs nothing beyond the standard Rust-on-Windows setup — no manual system dependency to install for `git2` or any tree-sitter grammar specifically:

- **`git2`** is a dependency with `default-features = false` (see `mct-index/Cargo.toml`) — it skips the `ssh`/`https` transports and their system OpenSSL/libssh2 requirement, since this project only reads local repo state (blob hashing), never clones/fetches/pushes. No OpenSSL install needed on any OS for this reason.
- **tree-sitter grammars** (and `rusqlite`'s bundled SQLite) are plain C, compiled via the `cc` crate at build time. On Windows that means the MSVC linker/toolset (`link.exe`, `cl.exe`) must be available — in practice, the **Desktop development with C++** workload from Visual Studio Build Tools (or full Visual Studio), which `rustup`'s own Windows installer already prompts for as a prerequisite of the `x86_64-pc-windows-msvc` toolchain. If that's installed (required to use Rust on Windows at all), building this workspace needs nothing further.
- GitHub's `windows-latest` Actions runner ships Visual Studio 2022 with the C++ toolset preinstalled, so CI needs no extra setup step for this either — confirmed by `.github/workflows/ci.yml`'s `build-test` job actually building and testing green on `windows-latest`.

If `cargo build` fails on Windows with a `link.exe`/`cl.exe`-not-found error, the fix is installing the C++ Build Tools workload, not a project-specific dependency.

## Continuous integration

`.github/workflows/ci.yml` runs these jobs on every push and PR (design and evidence: [ci-cd.md](docs/01-architecture/ci-cd.md)):

- **`plan`** — observation only: which crates and platforms the change needs, by `scripts/ci/main.py plan` and `scripts/ci/ci_policy.toml`, written to the run summary. Nothing uses it yet.
- **`ci-scripts`** — the `scripts/ci/tests` unittest suite and a checksum-pinned `actionlint` over the workflows.
- **`web-bundles`** — the committed dashboard bundles match their source, and the web tests pass.
- **`ci-gate`** — runs last, even after a failure, and fails unless every job in `[gate].required` succeeded. A skipped, cancelled or missing required job blocks it.

- **`fmt`** — `cargo fmt --all --check` on one Linux run (rustfmt output does not depend on the OS).
- **`build-test`** — matrix over Linux/macOS/Windows: `cargo build --locked --workspace --all-targets`, `cargo test --locked --workspace`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic`; `--locked` fails the job when `Cargo.lock` would need an update. Runs on every push/PR, on all three OS, no exceptions.
- **`cargo-audit`** — Linux only (one run is enough for a dependency audit). Two passes: a full report of every severity (informational, never fails the job — low/medium findings stay visible in the log), then a second pass with `severity_threshold = "high"` in a generated `.cargo/audit.toml`, whose exit code is what actually gates the job. Advisories with no CVSS score bypass the severity filter and always fail this step (fail-safe for unscored issues).
- **`fuzz-smoke`** (in `.github/workflows/ci-nightly.yml`: Linux on every push to `main` and nightly, macOS nightly only) — matrix over `{ubuntu-latest, macos-latest} × {every crate listed in matrix.crate}` (every `mct-lang-*` crate plus `mct-index`; check the workflow file for the authoritative list rather than a count that goes stale), short (30s) `cargo-fuzz` campaigns confirming each harness builds and runs without crashing. **Deliberately excludes Windows** — see the long comment above that job in the workflow file for exactly why (an ASan runtime DLL PATH issue and a separate MSVC linker limitation with sancov instrumentation, both confirmed locally before this decision was made). The regular `build-test` job still covers Windows fully; only fuzzing is Linux/macOS-only.

## Quality evaluation

`crates/mct-eval` scores the MCP tools on accuracy, MRR, success rate, latency and token cost over a fixed suite (`crates/mct-eval/suite.json`, run against the `omni-app` fixture) and compares the run with `crates/mct-eval/baseline.json` — see `benchmarks/quality-eval.md` for the metrics and thresholds.

- **Per-PR gate:** `crates/mct-eval/tests/regression.rs` runs inside `cargo test --workspace`, so `build-test` fails on any regression.
- **Monthly report:** `.github/workflows/quality-report.yml` (1st of each month, or on demand via *Run workflow*) re-runs the suite in a release build and publishes the report as the job summary plus a JSON/Markdown artifact.

A change that intentionally moves a number (a new case, a better ranking, a deliberate output change) refreshes the baseline in the same PR: `cargo run -p mct-eval -- --write-baseline`, then commit `baseline.json`.

## Changing the `LanguageParser` trait, the SQLite schema, or an already-published MCP tool signature

These are cross-cutting: the trait is implemented by every language crate, the schema is shared by every language's data, and a published tool signature is part of the contract Claude Code agents rely on. Open an issue describing the change before sending a PR — these need explicit sign-off, not a drive-by PR.

## Code style

- No `unwrap()`/`panic!` on repo-input processing paths, in any crate.
- Single responsibility per crate: `mct-core` doesn't know about any specific language or about SQLite; a `mct-lang-*` crate doesn't know about SQLite or MCP.
- Comment the *why*, not the *what* — non-obvious constraints, not a restatement of the code.

## Commit messages

`type(scope): short description` — types: `feat` / `fix` / `refactor` / `docs` / `test` / `chore` / `perf`. Mark breaking changes explicitly.
