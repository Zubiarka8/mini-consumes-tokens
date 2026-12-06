# Library and framework support

Library support has three independent responsibilities: detect declared packages, index application source, and capture relationships introduced by a framework. A supported language does not imply complete framework coverage or an index of installed third-party source.

## Implementation map

| Responsibility | Entry point | Implementation |
| --- | --- | --- |
| Recognize dependency manifests and deduplicate package names | [`manifests.rs`](../../crates/mct-index/src/manifests.rs) | Private format modules under [`manifests/`](../../crates/mct-index/src/manifests) |
| Read JS/TS packages from `package.json` | `manifests::parse_manifest` | [`manifests/javascript.rs`](../../crates/mct-index/src/manifests/javascript.rs) |
| Read PHP packages from `composer.json` (`require`, `require-dev`) | `manifests::parse_manifest` | [`manifests/composer.rs`](../../crates/mct-index/src/manifests/composer.rs) |
| Read C# NuGet packages from `*.csproj` `<PackageReference>` items (version from the attribute or a `<Version>` element; not `Directory.Packages.props` or `packages.config`) | `manifests::parse_manifest` | [`manifests/csproj.rs`](../../crates/mct-index/src/manifests/csproj.rs) |
| Read Python packages from `requirements.txt`, `pyproject.toml` and `Pipfile` | `manifests::parse_manifest` | [`manifests/python.rs`](../../crates/mct-index/src/manifests/python.rs) |
| Read Maven `pom.xml` dependencies (`groupId:artifactId`, `<properties>` versions) | `manifests::parse_manifest` | [`manifests/maven.rs`](../../crates/mct-index/src/manifests/maven.rs) |
| Read Gradle build-script coordinates (`build.gradle`, `build.gradle.kts`, literal only) and `*.versions.toml` catalogs | `manifests::parse_manifest` | [`manifests/gradle.rs`](../../crates/mct-index/src/manifests/gradle.rs) |
| Read C/C++ ports and references from `vcpkg.json` and `conanfile.txt` | `manifests::parse_manifest` | [`manifests/cpp.rs`](../../crates/mct-index/src/manifests/cpp.rs) |
| Read Swift/Objective-C packages from `Package.swift`, `Podfile` and `Cartfile` | `manifests::parse_manifest` | [`manifests/apple.rs`](../../crates/mct-index/src/manifests/apple.rs) |
| Analyse LuaRocks rockspecs (scopes, constraints, platform tables, module maps) without executing them | `manifests::lua::analyse` | [`manifests/lua/`](../../crates/mct-index/src/manifests/lua): `data.rs` (Lua-data reader), `rockspec.rs`, `tree.rs` (tree `manifest`, `luarocks.lock`), `version.rs` |
| Report declared, installed and pinned LuaRocks state and import origins | `mct_index::luarocks` | [`luarocks.rs`](../../crates/mct-index/src/luarocks.rs), shown only by the MCP tools `get_indexing_status` and `get_dependency_graph` |
| Select a JS/TS/TSX grammar and validate syntax | [`mct-lang-js-ts/src/lib.rs`](../../crates/mct-lang-js-ts/src/lib.rs) | The public `JsTsParser`; source traversal in [`walker.rs`](../../crates/mct-lang-js-ts/src/walker.rs) |
| Extract JS/TS imports and CommonJS require paths | `walker::Walker` | [`walker/imports.rs`](../../crates/mct-lang-js-ts/src/walker/imports.rs) |
| Extract JS/TS exports and CommonJS assignments | `walker::Walker` | [`walker/exports.rs`](../../crates/mct-lang-js-ts/src/walker/exports.rs) |
| Extract Python source symbols and relations | [`mct-lang-python/src/lib.rs`](../../crates/mct-lang-python/src/lib.rs) | `PythonParser` and its AST walker |
| Extract PHP symbols, namespace-aware relations and Laravel routes, views, Blade and migrations | [`mct-lang-php/src/lib.rs`](../../crates/mct-lang-php/src/lib.rs) | `PhpParser`, [`names.rs`](../../crates/mct-lang-php/src/names.rs) and [`libraries/laravel/`](../../crates/mct-lang-php/src/libraries/laravel) |
| Extract CSS selectors and imports | [`mct-lang-css/src/lib.rs`](../../crates/mct-lang-css/src/lib.rs) | `CssParser` and its selector helpers |

A rockspec is Lua code and is never run: the reader folds exact constants and stops at anything else, marking every section `incomplete`. The indexer writes the full detail to `rockspec_items` and, from the same analysis in the same transaction, the name/version projection in `dependencies` that every ecosystem shares. Installed trees and `luarocks.lock` are read at query time, through the exclusion rules, root containment and size caps; an unreadable source makes an answer unknown or incomplete, never absent. See [issue #267](https://github.com/Zubiarka8/mini-consumes-tokens/issues/267).

Rust, Go and Godot manifests have their own private `manifests/rust.rs`, `manifests/go.rs` and `manifests/godot.rs` (`project.godot` editor plugins) modules. The indexer owns persistence; format modules return `ManifestDependency` values and do not access SQLite. Language parsers implement `LanguageParser` and do not read package manifests or install packages. All JS/TS traversal modules share one private walker state; module boundaries do not change symbol ownership or extraction order.

## Coverage and scope

The authoritative framework coverage table is in [CONTRIBUTING.md](../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table); detailed fixture findings are in [corpus progress](../../internal/corpus-progress.md). Update those records when behavior changes rather than maintaining competing coverage tables.

- JS/TS dependencies include the four `package.json` dependency sections. A function Next.js loads by file convention stays a `find_dead_code` candidate and carries a possible-entry-point note ([ADR-027](adrs/027-possible-entry-points.md)) when `<root>/package.json` declares `next` at the convention's major, implemented in [`nextjs.rs`](../../crates/mct-lang-js-ts/src/nextjs.rs): `app-router-file-convention` (13+: a `page`/`layout` default export, a `route` handler such as `GET`, `generateStaticParams`), `pages-router-file-convention` (9+: a page's default export and `getStaticProps`/`getStaticPaths`/`getServerSideProps`, a `pages/api` handler, `_app` with `reportWebVitals`, `_document`, `_error`), `middleware-file-convention` (12+), `proxy-file-convention` (16+) and `instrumentation-file-convention` (15+: `register`, `onRequestError`). JSX component opening/self-closing tags produce generic `References`; a dedicated render relation and framework-specific resolution remain gaps.
- Astro components (`.astro`) are read by the JS/TS parser, in [`astro.rs`](../../crates/mct-lang-js-ts/src/astro.rs): the frontmatter and the template's JavaScript `<script>` bodies are TypeScript at the file's own lines (a `<script type="application/ld+json">` stays data), each component tag is a `renders` from the file's module, and `getStaticPaths`, endpoint handlers (`GET`, `POST`…) under `src/pages/` and middleware `onRequest` carry a possible-entry-point note when `<root>/package.json` declares `astro` ([ADR-027](adrs/027-possible-entry-points.md)).
- Vue single-file components (`.vue`) are read by the JS/TS parser, in [`libraries/vue/`](../../crates/mct-lang-js-ts/src/libraries/vue/mod.rs): the `<script>`/`<script setup>` blocks are parsed at the file's own lines (TypeScript, or TSX for `lang="tsx"`/`"jsx"`), each template component tag is a `renders` from the file's module (`<my-button>` is recorded as `MyButton`, the name Vue resolves it to; built-ins such as `<Transition>` are not), and each name a template expression (`{{ }}`, `v-…`, `:prop`, `@event`, `#slot`) reads that the script declares at file level is a `references`, so a `<script setup>` handler used only by its template is no `find_dead_code` candidate. The compiler macros (`defineProps`, `defineEmits`…) are external when the file binds them nowhere. The template scan is shared with Astro ([`template.rs`](../../crates/mct-lang-js-ts/src/template.rs)). Not read: `<style>` blocks, `src=` blocks, Pug templates, props, emitted events, and components registered globally or under an alias.
- An Angular `@Component` imported from `@angular/core` names its template and stylesheets by URL; [`libraries/angular/`](../../crates/mct-lang-js-ts/src/libraries/angular/mod.rs) reads `templateUrl`, `styleUrl` and `styleUrls` as `imports` from the class to the HTML and `.css` modules, pinned to the path resolved against the component's file and to that file's language. Sass, Less, inline templates and selectors are not linked.
- Python manifest support covers `requirements.txt`, `pyproject.toml` (PEP 621 `dependencies` and `optional-dependencies`, PEP 735 `dependency-groups`, Poetry's dependency tables without the `python` entry) and Pipenv's `Pipfile` (`packages`, `dev-packages`). `[build-system] requires`, `setup.py` and `setup.cfg` are not read. Flask and Django corpus scenarios exercise application code, not framework internals. Flask and Django corpus scenarios exercise application code, not framework internals.
- CSS framework packages can be declared in `package.json` and detected by the JS ecosystem manifest parser. CSS extraction handles selectors and imports, not a browser's cascade or computed styles; Tailwind grammar limitations are documented separately.
- Declared versions are kept as written. There is no package installation, lockfile dependency resolution, or automatic external-source indexing. `node_modules/` and `vendor/` are built-in exclusions.

The Python corpus directory `project/library/` models a lending library (books, members and loans); it is application-domain code, not a directory of third-party packages. Fixture directories describe realistic applications and should retain their import relationships when moved or renamed.

## Laravel

Verified against the official documentation of Laravel 11, 12 and 13 (13.x released 2026-03-17, PHP 8.3+; checked 2026-10-31: directory structure, `bootstrap/app.php`/`routes/`, controllers and resource routing, event discovery). The 13.x pages show the same skeleton and the same routing, controller and resource syntax as 12; its additions (`#[Middleware]`/`#[Authorize]` controller attributes, `softDeletableResources`, `Queue::route`) are read by the generic attribute and `::class` references, plus `softDeletableResources`. No Laravel 13 application was run or cloned: the claim is documentation-level. The tests use a skeleton written from that documentation (`crates/mct-lang-php/tests/fixtures/laravel-app`), not a project cloned from a real application.

| Pattern | Recorded as | Where to query it |
| --- | --- | --- |
| `Route::get/post/put/patch/delete/options/any/match/fallback(…, [Controller::class, 'm'])` | `calls` from the route file to `Controller::m` | `find_callers m` |
| `Route::get('/', Controller::class)` (invokable) | `calls` to `Controller::__invoke` | `find_callers __invoke` |
| `Route::controller(C::class)->group(fn)` with `Route::get('/x', 'm')` inside | `calls` to `C::m` | `find_callers m` |
| `Route::resource/apiResource/singleton/apiSingleton(…, C::class)` and `resources/apiResources/softDeletableResources([…])`, with literal `only`/`except` and `creatable()`/`destroyable()` | `calls` to each remaining conventional method | `find_callers index` … |
| `bootstrap/app.php` `withRouting(web: __DIR__.'/../routes/web.php', …)` | `imports` of the route files | `get_dependency_graph` |
| `view('a.b')`, `View::make`, `Route::view` | `imports` of `resources/views/a/b.blade.php` (under the application root derived from the file's own path) | `get_dependency_graph`, `find_references` |
| Blade `@extends/@include/@includeIf/@includeWhen/@includeUnless/@includeFirst/@each/@component` with literals | `imports` of the template | `get_dependency_graph` |
| Blade `<x-name>` | `references` to class `App\View\Components\Name` and to `components/name.blade.php` | `find_references Name`, and `find_references name.blade` for the anonymous template (a Blade file's module is named with its `.blade` suffix) |
| Blade `@inject`, `@use` | `references` / `imports` of the class | `find_references` |
| `return new class extends Migration { up/down }` | `up`/`down` as methods of the migration file's module | `list_symbols` |
| Providers in `bootstrap/providers.php`, `Model::class` in relations/policies/middleware lists, type-hinted controller parameters and listener `handle(Event $e)` | generic PHP `references` (no Laravel logic needed) | `find_references` |

Not determinable from source, so left unrecorded rather than guessed: string actions (`'Controller@method'`), route middleware aliases, policy/listener/job auto-discovery, `route('name')`/`config('a.b')`/`__('key')` lookups, model table names and relationship kinds, container bindings made with closures, package-namespaced views (`pkg::view`), `@php` blocks and `{{ }}` expressions, `Route` registered through a variable (`$router->get`), a resource whose `only`/`except` list is computed, and a renamed application root namespace for `<x-…>` classes. A `View::composer` or a view built from a computed name is unknown. A listener the framework finds by convention alone (a `handle(OrderPlaced $e)` method in `app/Listeners`) has no reference in the source, so `find_dead_code` keeps reporting it as a candidate. When the project's own `composer.json` declares `laravel/framework` 11 or later, the candidate also carries a `possible entry point (laravel, event-listener-discovery)` note ([ADR-027](adrs/027-possible-entry-points.md)): a possibility, never a claim that Laravel loads it, because discovery can be configured with `withEvents`, cached with `event:cache`, or opted out of at run time. One named in source (`Event::listen(OrderPlaced::class, AuditOrder::class)`) is referenced and not reported. Directories set with `withEvents`, a monorepo application without its own `composer.json`, policies and commands get no note.

`composer.json` `require`/`require-dev` are listed by `get_indexing_status` (for example `laravel/framework ^12.0`). Nothing is excluded for being Laravel's. `storage/framework/` (compiled Blade views, sessions, cache) and `bootstrap/cache/` (cached config, routes, events) are generated, but a path cannot say that a project is a Laravel application: the same names hold hand-written code in other stacks, and in a monorepo each application has its own. So they are indexed unless the project lists them in `.mctignore`, relative to the project root:

```text
storage/framework/
bootstrap/cache/
# a Laravel application below the root: repeat the lines with its prefix
apps/shop/storage/framework/
apps/shop/bootstrap/cache/
```

Without those lines a compiled view such as `storage/framework/views/0a1b2c.php` is indexed as a PHP file and files the view's code a second time. `storage/app`, `storage/logs` and the rest of `bootstrap/` are ordinary source.

## Python libraries

Except for cffi, these libraries need no library-specific extraction for the patterns below: the shared Python parser already records them, and a test module under `crates/mct-lang-python/src/libraries/<name>/` parses an inline application file and pins the result. Nothing is learned from the library's own source, which is never indexed. A row is a tested scope, not a claim of complete support.

| Library | Pinned by tests | Not modeled |
| --- | --- | --- |
| boto3 | `boto3.Session(…)`, `boto3.client(…)` and `boto3.resource(…)` are calls with module evidence `boto3`; service operations (`upload_file`, `get_paginator`, `query`) are calls with no type claim; `ClientError` and `Key` are imports; client fields set in `__init__` are fields | The service a client talks to (`"s3"` is a string), operation names generated from service models, waiters and paginators by name Advanced fixture [`examples/library-indexing/boto3-advanced`](../../examples/library-indexing/boto3-advanced): methods of locally built project objects resolve; clients, resources, paginators, waiters and `Key`/`Attr` conditions are unresolved; a same-module constant passed as a keyword value records no reference. |
| packaging | `from packaging.<module> import …` names the submodule (`version`, `specifiers`, `requirements`, `markers`, `utils`), and calls to `Version`, `Requirement`, `canonicalize_name`, `default_environment` keep it; `Version` as a function value and in annotations is a reference; a caught `InvalidVersion`/`InvalidRequirement` is a reference | Methods of parsed objects (`specifier.contains`, `marker.evaluate`) have no type claim; version comparison semantics |
| typing-extensions (`typing_extensions`) | `TypedDict`/`Protocol` bases are `extends` with module evidence `typing_extensions`; `@final`, `@override`, `@overload`, `@deprecated`, `@runtime_checkable` are decorator references; `Self`, `Literal`, `Annotated`, `NotRequired` in annotations are references; `@override` keeps the `overrides` relation to the base method; imports under `if TYPE_CHECKING:` are imports; each `@overload` stub is its own function | Type checking itself: no inference from `Self` or `Literal`, no merge of overload stubs, no `TypedDict` key typing |
| certifi | `certifi.where()`, the from-imported `where()` and `certifi.contents()` are calls with module evidence `certifi`; the TLS consumer (`ssl.create_default_context`) keeps its own module | The bundle path is a string handed to the consumer: no link from a TLS context to the CA file |
| idna | `idna.encode`/`idna.decode` and their from-imported forms are calls with module evidence `idna`; `idna.codec.Codec()` names the `codec` module; a caught `IDNAError` is a reference; `.decode("ascii")` on the encoded bytes is a member call, not idna's | Which labels a host name holds, UTS #46 options passed as keywords |
| urllib3 | `urllib3.PoolManager`, `urllib3.disable_warnings` and `Retry`/`Timeout` from `urllib3.util` are calls with their module; caught `MaxRetryError`/`NewConnectionError` are references; requests through a pool field and `response.json()` carry no module claim | A dotted class passed as a value (`urllib3.exceptions.InsecureRequestWarning`) records no reference; pool and retry configuration values Advanced fixture [`examples/library-indexing/urllib3-advanced`](../../examples/library-indexing/urllib3-advanced): a `Retry` subclass is `extends` with an unresolved base; pool, request and streaming calls (`request`, `stream`, `release_conn`) are unresolved; an imported `Timeout` constant passed as `timeout=` is a resolved `references`. |
| charset-normalizer (`charset_normalizer`) | `from_bytes`, `from_path` and `is_binary` are calls with module evidence `charset_normalizer`; `.best()` on the match list is a member call with no type claim | The detected encoding (a run-time result); `CharsetMatch` attributes |
| Requests (`requests`) | `requests.Session`/`requests.head` keep module `requests`; `HTTPAdapter` and `Retry` keep `adapters`/`util`; an `AuthBase` subclass is `extends` with module `auth` and its `__call__` is a method; a response hook appended to `session.hooks` or passed in `hooks={…}` is a reference to the local function; caught `HTTPError`/`Timeout` are references; session and response methods are member calls. Advanced fixture [`examples/library-indexing/requests-advanced`](../../examples/library-indexing/requests-advanced): a session-wrapping client resolves its helpers across modules; `HTTPAdapter`/`AuthBase` subclasses stop the hierarchy at the library base | URLs and HTTP methods are strings, so no link from a call to the endpoint it reaches; mounted adapter prefixes |
| cryptography | `Fernet` and `PBKDF2HMAC` keep their submodule (`fernet`, `pbkdf2`); caught `InvalidToken`/`InvalidSignature` are references; key objects' methods are member calls | `from …primitives import hashes` may bind a module or a class, so `hashes.SHA256()` and `ec.generate_private_key()` are calls with no module claim; algorithm choices and key types Advanced fixture [`examples/library-indexing/cryptography-advanced`](../../examples/library-indexing/cryptography-advanced): Scrypt, MultiFernet, Ed25519 and serialization calls are unresolved; a library object in an attribute borrows project methods by name (`self.fernet.rotate` is `resolved,name` to `Vault.rotate`). |
| cffi | `FFI()` is a call with module `cffi`; `cdef`, `dlopen`, `new` and library functions are untyped calls; a function decorated with `@ffi.def_extern()` (module level or in a class) stays a `find_dead_code` candidate with a `possible entry point (cffi, def-extern-callback)` note ([ADR-027](adrs/027-possible-entry-points.md)), with no manifest requirement | C declarations inside the `cdef` string are not symbols; `@ffi.callback(…)` gets no note; the C name set with `name=` is not linked to the C side |
| PySide6 | `QObject`/`QMainWindow` subclasses are `extends` with their Qt module (`QtCore`, `QtWidgets`); a `Signal(…)` class attribute is a field; `@Slot(…)` is a decorator reference; a slot connected through `self` (`clicked.connect(self.on_clicked)`, `QTimer.singleShot(0, self.refresh)`) is a reference to the class's method, and a module function connected as a slot keeps its path evidence; layout and application methods have the local's class as receiver | Another object's method as a slot (`connect(counter.increment)`), string-based `SIGNAL`/`SLOT` connections, `.ui`/`.qml` files, Qt's calls to virtual overrides (`closeEvent`). Advanced fixture [`examples/library-indexing/pyside6-advanced`](../../examples/library-indexing/pyside6-advanced): signal fields get no reference from `emit`/`connect`; `self.model.replace_all` as a slot records nothing |
| CustomTkinter (`customtkinter`) | `CTk`/`CTkFrame` subclasses are `extends` with module `customtkinter` (through the `ctk` alias or a from-import); widgets are calls with that module; `command=self.submit_form`, `bind(…, self.on_enter)`, `after(…, self.tick)` and `protocol(…, self.on_close)` reference the class's method, and `command=change_theme` keeps the function's path evidence | Inherited Tk methods (`title`, `geometry`, `mainloop`) have no target; event sequence strings (`"<Return>"`); `textvariable` bindings Advanced fixture [`examples/library-indexing/customtkinter-advanced`](../../examples/library-indexing/customtkinter-advanced): methods given as `command=`, `trace_add(...)` and `bind(...)` values are resolved `references`; `command=ctk.set_appearance_mode` records no project row; a callback received as a parameter is unresolved. |
| Kivy (`kivy`) | `App`/`BoxLayout` subclasses keep the last module of their `kivy.uix.*` import; `NumericProperty`/`StringProperty` class attributes are fields built by a call; `bind(on_press=self.increment)`, `self.bind(count=self.on_count_changed)` and `Clock.schedule_interval(self.tick, …)` reference the class's method; `build`, `on_start` and `on_<property>` handlers are methods | `.kv` language files are not indexed; the `on_<property>` naming convention links nothing; `ids` lookups Advanced fixture [`examples/library-indexing/kivy-advanced`](../../examples/library-indexing/kivy-advanced): methods passed to `Clock.schedule_interval` and `bind(...)` are resolved `references`; `dispatch("on_lap")`, `on_<property>` handlers and KV-string calls reach methods by name only. |
| Pygame (`pygame`) | A `pygame.sprite.Sprite` subclass is `extends` with module `sprite` and its `update` a method; subsystem calls keep the last module of the path (`display.set_mode`, `time.Clock`, `event.get`, `key.get_pressed`); the loop's own functions are local calls; `pygame.locals` constants are imports | `Group.update(…)` calling each sprite's `update` at run time is a member call, not linked to `Player.update`; event types compared at run time. Advanced fixture [`examples/library-indexing/pygame-advanced`](../../examples/library-indexing/pygame-advanced): `group.update(…)`/`group.draw(…)` list the project's same-named methods; a scene dispatch also lists the sprites' `update` |
| Dear PyGui (`dearpygui`) | With `import dearpygui.dearpygui as dpg`, every `dpg.*` call names the `dearpygui` module; `callback=save_callback` on items and handlers and a function passed to `set_viewport_resize_callback` reference the module function with path evidence; `callback=self.on_volume` references the class's method | Item tags (`tag="panel"`) are strings, so `get_value("name")` links to no item; `with dpg.window(…)` parent/child structure Advanced fixture [`examples/library-indexing/dearpygui-advanced`](../../examples/library-indexing/dearpygui-advanced): `callback=` values are resolved `references` for local and imported functions; calls on values from a state dict keep `ambiguous,receiver`; item tags link nothing. |

## Library directory layout

For a step-by-step contribution flow and copyable test skeleton, see the
[library module template](../06-templates/library-module-template.md). The
template covers manifest support, language-wide parser changes, framework
specific extraction, fixture expectations, and the documentation that must
stay in sync.

Use the English plural `libraries` and the established lowercase package name:

```text
crates/
  mct-lang-js-ts/src/libraries/angular/
  mct-lang-js-ts/src/libraries/jquery/
  mct-lang-js-ts/src/libraries/react/
  mct-lang-js-ts/src/libraries/vue/
  mct-lang-python/src/libraries/django/
  mct-lang-python/src/libraries/boto3/
  mct-lang-python/src/libraries/cffi/
  mct-lang-python/src/libraries/flask/
  mct-lang-css/src/libraries/bootstrap/
  mct-lang-css/src/libraries/tailwind/
```

Each directory holds a `mod.rs`: a module doc stating its scope, then the tests or the extraction. A test-only module (React, Django, Flask, Bootstrap, Tailwind) is enabled with `#[cfg(test)]` and groups parser regression tests by library, while extraction stays in the shared language parser. A module with production code (Laravel, Vue, Angular, jQuery) is called explicitly by its language parser and keeps its tests next to it. A folder's existence does not mean production support; this page is the scope record, so do not add per-library README files that repeat it.

These tests read the corpus fixtures under `tests/corpus/project/`, but they are unit tests of the library target, not part of the `corpus` test binary. `corpus-report.sh`/`corpus-report.ps1` therefore run both `--test corpus` and `--lib libraries`; a new library module needs no script change.

[`libraries/namespaces.rs`](../../crates/mct-lang-js-ts/src/libraries/namespaces.rs) lists the libraries reached through one global object (Lodash and Underscore as `_`, GSAP as `gsap` and its GSAP 2 objects, Modernizr as `Modernizr`): a member call on that object is external when the file imports it from the library's package, binds it only by `require`, or never binds it. The advanced fixture [`examples/library-indexing/lodash-advanced`](../../examples/library-indexing/lodash-advanced) pins chains, per-method modules and mixins: `_.chain(…)` is external, but chained methods and default imports from `lodash/<method>.js` are unresolved, and a `_.mixin` function called as `_.name(…)` stays external. The jQuery module is production extraction: it names the plugin methods a `$.fn.NAME = function` assignment defines, which the walker records as methods of `jQuery.fn`. The React tests cover JSX/TSX component `renders` relations, ownership, member names, intrinsic exclusions, component logic and hook calls. Django and Flask tests cover application classes, decorators, imports and calls. The [Python libraries](#python-libraries) table lists what each other Python module pins. Bootstrap and Tailwind tests cover application CSS selectors and imports, including assertions documenting unsupported constructs. These are parser tests against source examples, not tests running the frameworks.

Keep the shared grammar and AST traversal outside library directories. Add production code to a library directory only when a concrete framework pattern needs specialized extraction; connect that code explicitly to the parser and test it. Do not create empty adapters or duplicate language behavior to populate a directory. Keep multi-file fixtures, corpus snapshots and index integration in `tests/`; moving those fixtures can change import relationships and expected locations.

## Extending support safely

1. Choose the responsibility being changed. A new dependency file belongs in the appropriate manifest-format module; shared source-language behavior belongs in its language parser, and library-specific behavior and focused regressions belong under `src/libraries/<name>/`.
2. Keep detection and dispatch in `manifests.rs` and deduplication in the shared entry point. Do not make the indexer understand npm, pip or framework syntax.
3. Verify a format change with manifest unit tests and [`mct-index/tests/manifests.rs`](../../crates/mct-index/tests/manifests.rs). Verify source extraction with the parser's parse, corpus and index-integration tests.
4. Keep existing corpus snapshots unchanged for a behavior-preserving refactor. Add focused regressions for behavior changes and document any intentional snapshot changes.
5. Follow the repository's issue-first rule for changes to core symbol/relation contracts, SQLite schema or published MCP signatures.

Useful focused checks:

```sh
scripts/unix/check.sh -p mct-index
scripts/unix/check.sh -p mct-lang-js-ts
scripts/unix/check.sh -p mct-lang-python
scripts/unix/check.sh -p mct-lang-css
```

Windows uses the equivalent `scripts/windows/check.ps1 -p <crate>`. Existing passing tests demonstrate their covered patterns, not complete framework support.
