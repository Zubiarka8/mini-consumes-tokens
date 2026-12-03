# Parser checklists by library

Libraries and packages, with the same marks as the feature checklists. Definitions are in
[features.md](../features.md#libraries-and-packages). Every language is named: a language a library
does not apply to is listed under *Not applicable* with the reason.

Sources: the repository records named in each note (the CONTRIBUTING.md framework table, library-support.md,
the library module docs and the manifest tests), plus the MCT probes noted below. Other rows have not been re-run in this audit. `[?]` means not audited.

Marks:

- `[x]` done
- `[~]` partial: works only in some forms; the note says which
- `[ ]` not done
- `[?]` not verified

## Package manifests (LB01)

*Done when:* The manifest is read and the package is stored in `dependencies` with its version as written.

Done 11 · Partial 2 · Not done 0 · Not verified 0 · Not applicable 7

- [x] JS/TS: `package.json`: all four dependency sections (test: `package_json_reads_all_four_dependency_sections`)
- [x] Python: `requirements.txt`, `pyproject.toml` (PEP 621 dependencies and extras, PEP 735 groups, Poetry) and Pipenv `Pipfile` (tests: `pyproject_toml_reads_pep_621_dependencies_extras_and_groups`, `pyproject_toml_reads_poetry_tables_and_skips_python`, `pipfile_reads_packages_and_dev_packages`); `setup.py`/`setup.cfg` are not read
- [x] Rust: `Cargo.toml`, one name kept once across sections (test covers it)
- [x] Go: `go.mod`, block and single-line `require` (test: `go_mod_reads_block_and_single_line_require`)
- [x] Lua: LuaRocks rockspec, `luarocks.lock` and tree manifest, analysed without running the rockspec
- [x] Java: Status lists Maven POMs, Groovy Gradle scripts and version catalogs.
- [x] Kotlin: Status lists Kotlin Gradle scripts. Shared catalogs appear under Java.
- [x] C#: `.csproj` `PackageReference`, version from the attribute or a `<Version>` element (tests: `csproj_reads_package_references_with_attribute_or_element_versions`, `csproj_package_references_appear_in_status_under_csharp`); `Directory.Packages.props` and `packages.config` are not read
- [x] C++: Status lists vcpkg and Conan dependencies.
- [~] C: vcpkg and Conan dependencies appear under C++.
- [x] Swift: Status lists SwiftPM, CocoaPods and Carthage dependencies.
- [~] Objective-C: CocoaPods and Carthage dependencies appear under Swift.
- [x] PHP: `composer.json` `require` and `require-dev` (test: `composer_json_reads_packages_and_skips_platform_requirements`)
- — Bash: Bash scripts have no package manifest.
- — PowerShell: PowerShell scripts have no package manifest.
- — HTML: HTML is markup; it declares no packages.
- — CSS: CSS is markup; it declares no packages (CSS frameworks are listed below).
- — XML: XML is markup; it declares no packages.
- — XAML: XAML is markup; it declares no packages.
- — Markdown: Markdown is markup; it declares no packages.

## Frameworks and libraries

### React

Host language: JS/TS

Done 1 · Partial 3 · Not done 0 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: declared in `package.json`
- [~] LB02 Framework structure: function components are ordinary symbols; JSX elements are not symbols (roadmap 35)
- [~] LB03 Framework calls and hooks: component-to-component JSX use is indexed; `useState` remained unresolved in the MCT context probe
- [~] LB04 Template and markup links: JSX opening and self-closing tags are generic `References`; no render relation or attribute model
- — LB05 Stylesheet selectors: not applicable to React

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: React is a JavaScript UI library; these languages have no React support.

### Astro (`.astro`)

Host language: JS/TS

Done 2 · Partial 2 · Not done 0 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: declared in `package.json`
- [x] LB02 Framework structure: one `module` per `.astro` file; the frontmatter and JavaScript `<script>` bodies are TypeScript at the file's own lines
- [~] LB03 Framework calls and hooks: `getStaticPaths`, `src/pages/` endpoint handlers and middleware `onRequest` are possible entry points when `package.json` declares `astro`; content collections and `Astro.*` globals are not modeled
- [~] LB04 Template and markup links: component tags are `renders` from the file's module; template `{…}` expressions are not code
- — LB05 Stylesheet selectors: not applicable to Astro (`<style>` blocks are not parsed)

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Astro is a JavaScript web framework; these languages have no Astro support.

### Vue (`.vue` SFCs)

Host language: JS/TS

Done 2 · Partial 2 · Not done 0 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: declared in `package.json`; plain `.ts`/`.js` Vue code is covered by JS/TS
- [x] LB02 Framework structure: `.vue` is a JS/TS extension; the `<script>` blocks are parsed at the file's own lines and the file is one `module` named after its stem
- [~] LB03 Framework calls and hooks: script calls and composables are ordinary JS/TS calls; the `<script setup>` compiler macros (`defineProps`…) are external; no hook semantics
- [~] LB04 Template and markup links: template component tags (PascalCase or kebab-case) are `renders`; script names read in `{{ }}` and directive values are `references`; props and emitted events are not linked
- — LB05 Stylesheet selectors: not applicable to Vue

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Vue is a JavaScript framework; SFCs are parsed by the JS/TS parser only; these languages have no Vue support.

### Angular

Host language: JS/TS

Done 2 · Partial 1 · Not done 1 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: declared in `package.json`
- [x] LB02 Framework structure: a component is a class, and its `@Component(…)` decorator is a call from the class to Angular's `Component`
- [ ] LB03 Framework calls and hooks: no Angular-specific call or hook model observed in the TSX probe
- [~] LB04 Template and markup links: `templateUrl`, `styleUrl` and `styleUrls` are `imports` from the class to the HTML template's and `.css` sheets' modules; inline templates and selectors are not linked
- — LB05 Stylesheet selectors: not applicable to Angular

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Angular is a TypeScript framework; these languages have no Angular support.

### Svelte

Host language: JS/TS

Done 1 · Partial 0 · Not done 3 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: declared in `package.json`
- [ ] LB02 Framework structure: `.svelte` fixture is not indexed; no component symbol returned
- [ ] LB03 Framework calls and hooks: `.svelte` files are not indexed, so their calls/hooks are unavailable
- [ ] LB04 Template and markup links: `.svelte` markup is not indexed
- — LB05 Stylesheet selectors: not applicable to Svelte

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Svelte is a JavaScript framework; these languages have no Svelte support.

### Next.js and Nuxt routing

Host language: JS/TS

Done 1 · Partial 1 · Not done 0 · Not verified 0 · Not applicable 3

- — LB01 Declared dependency: not applicable to Next.js and Nuxt routing
- [x] LB02 Framework structure: Next `src/app/page.tsx` route file is indexed as `Page`
- [~] LB03 Framework calls and hooks: the exports Next.js loads by file name (App Router files, Pages Router pages, `pages/api` handlers, `_app`/`_document`/`_error`, `middleware`, `proxy`, `instrumentation`) stay `find_dead_code` candidates with a possible-entry-point note (ADR-027); no route model
- — LB04 Template and markup links: not applicable to Next.js and Nuxt routing
- — LB05 Stylesheet selectors: not applicable to Next.js and Nuxt routing

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Next.js and Nuxt are JavaScript frameworks; these languages have no Next.js and Nuxt routing support.

### Express and Fastify route registration

Host language: JS/TS

Done 0 · Partial 1 · Not done 1 · Not verified 0 · Not applicable 3

- — LB01 Declared dependency: not applicable to Express and Fastify route registration
- [~] LB02 Framework structure: handler function is indexed, but no framework route relation was found
- [ ] LB03 Framework calls and hooks: no Express/Fastify-specific route or hook relations observed
- — LB04 Template and markup links: not applicable to Express and Fastify route registration
- — LB05 Stylesheet selectors: not applicable to Express and Fastify route registration

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Express and Fastify are JavaScript frameworks; these languages have no Express and Fastify route registration support.

### Handlebars, EJS and Pug templates

Host language: JS/TS

Done 0 · Partial 0 · Not done 1 · Not verified 0 · Not applicable 4

- — LB01 Declared dependency: not applicable to Handlebars, EJS and Pug templates
- — LB02 Framework structure: not applicable to Handlebars, EJS and Pug templates
- — LB03 Framework calls and hooks: not applicable to Handlebars, EJS and Pug templates
- [ ] LB04 Template and markup links: `.hbs`, `.ejs` and `.pug` are not registered extensions; templates are not indexed
- — LB05 Stylesheet selectors: not applicable to Handlebars, EJS and Pug templates

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Handlebars, EJS and Pug are JavaScript template engines; these languages have no Handlebars, EJS and Pug templates support.

### jQuery

Host language: JS/TS

Done 1 · Partial 1 · Not done 0 · Not verified 0 · Not applicable 3

- [x] LB01 Declared dependency: declared in `package.json`
- [~] LB02 Framework structure: a plugin assigned to `$.fn.NAME`, `jQuery.fn.NAME` or `jQuery.prototype.NAME` is a `jQuery.fn` method; `$.fn.extend({…})` methods are object-literal callbacks. A computed name or another alias of `jQuery` is not read
- — LB03 Framework calls and hooks: not applicable to jQuery (a `$('.x').plugin()` call is an ordinary member call; its plugin is a candidate)
- — LB04 Template and markup links: not applicable to jQuery
- — LB05 Stylesheet selectors: not applicable to jQuery (selector strings are not linked to CSS)

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: jQuery is a JavaScript DOM library; these languages have no jQuery support.

### Lodash and Underscore

Host language: JS/TS

Done 1 · Partial 1 · Not done 0 · Not verified 0 · Not applicable 3

- [x] LB01 Declared dependency: declared in `package.json`
- — LB02 Framework structure: not applicable to Lodash and Underscore (utility libraries)
- [~] LB03 Framework calls and hooks: `_.f(…)` is an external call when `_` is imported from `lodash`, `lodash-es` or `underscore`, bound only by `require` of one of them, or unbound; a name the same file adds with `_.mixin` stays the project's. A mixin from another file and calls on a `_.chain(…)` wrapper are not modeled
- — LB04 Template and markup links: not applicable to Lodash and Underscore
- — LB05 Stylesheet selectors: not applicable to Lodash and Underscore

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Lodash and Underscore are JavaScript utility libraries; these languages have no Lodash or Underscore support.

### GSAP

Host language: JS/TS

Done 1 · Partial 1 · Not done 0 · Not verified 0 · Not applicable 3

- [x] LB01 Declared dependency: declared in `package.json`
- — LB02 Framework structure: not applicable to GSAP (an animation library)
- [~] LB03 Framework calls and hooks: `gsap.f(…)` (and GSAP 2 `TweenMax`/`TweenLite`/`TimelineMax`/`TimelineLite`) is an external call when the object is imported from `gsap`, bound only by `require('gsap')`, or unbound. Calls on a timeline value and effects played through `gsap.effects` are not modeled
- — LB04 Template and markup links: not applicable to GSAP
- — LB05 Stylesheet selectors: not applicable to GSAP (selector strings are not linked to CSS)

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: GSAP is a JavaScript animation library; these languages have no GSAP support.

### Modernizr

Host language: JS/TS

Done 0 · Partial 1 · Not done 1 · Not verified 0 · Not applicable 3

- — LB01 Declared dependency: not applicable to Modernizr when it ships as a built script; the `modernizr` builder package is read from `package.json` like any dependency
- — LB02 Framework structure: not applicable to Modernizr (a feature-detection library)
- [~] LB03 Framework calls and hooks: `Modernizr.addTest`, `on`, `mq`, `prefixed` and other calls on `Modernizr` are external when it is unbound in the file or bound only by `require('modernizr')`; a detected feature (`Modernizr.webp`) is a property, not a call
- — LB04 Template and markup links: not applicable to Modernizr
- [ ] LB05 Stylesheet selectors: the `.webp`/`.no-webp` classes Modernizr sets on `<html>` are not linked to the CSS rules that use them

**Not applicable:**

- — Rust, Python, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Modernizr is a JavaScript feature-detection library; these languages have no Modernizr support.

### Django

Host language: Python

Done 3 · Partial 0 · Not done 1 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: `requirements.txt`, `pyproject.toml` or `Pipfile` (see the Python manifest row)
- [x] LB02 Framework structure: `django_view` and its `@login_required` reference are indexed (MCT probe; no framework-specific route model)
- [x] LB03 Framework calls and hooks: `render` call and Django imports are indexed (MCT probe)
- [ ] LB04 Template and markup links: `render(request, "page.html")` creates no edge to `templates/page.html` (MCT probe)
- — LB05 Stylesheet selectors: not applicable to Django

**Not applicable:**

- — Rust, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Django is a Python web framework; these languages have no Django support.

### Flask

Host language: Python

Done 3 · Partial 0 · Not done 1 · Not verified 0 · Not applicable 1

- [x] LB01 Declared dependency: `requirements.txt`, `pyproject.toml` or `Pipfile` (see the Python manifest row)
- [x] LB02 Framework structure: `flask_view` and its `@app.route` reference are indexed (MCT probe; no framework-specific route model)
- [x] LB03 Framework calls and hooks: `flask_render` call and Flask imports are indexed (MCT probe)
- [ ] LB04 Template and markup links: `flask_render("page.html")` creates no edge to `templates/page.html` (MCT probe)
- — LB05 Stylesheet selectors: not applicable to Flask

**Not applicable:**

- — Rust, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: Flask is a Python web framework; these languages have no Flask support.

### Bootstrap

Host language: CSS

Done 3 · Partial 0 · Not done 0 · Not verified 0 · Not applicable 2

- [x] LB01 Declared dependency: declared in `package.json`
- — LB02 Framework structure: not applicable to Bootstrap
- — LB03 Framework calls and hooks: not applicable to Bootstrap
- [x] LB04 Template and markup links: HTML class selector references resolve to matching elements (HTML integration tests)
- [x] LB05 Stylesheet selectors: selectors and imports in application CSS (library module tests)

**Not applicable:**

- — Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, XML, XAML, Markdown: Bootstrap is a CSS framework; only CSS handles it; these languages have no Bootstrap support.

### Tailwind

Host language: CSS

Done 2 · Partial 1 · Not done 0 · Not verified 0 · Not applicable 2

- [x] LB01 Declared dependency: declared in `package.json`
- — LB02 Framework structure: not applicable to Tailwind
- — LB03 Framework calls and hooks: not applicable to Tailwind
- [x] LB04 Template and markup links: HTML class selector references resolve to matching elements (HTML integration tests)
- [~] LB05 Stylesheet selectors: selectors indexed, including escaped utility names; `@source`, `@theme`, nesting and some `@import` forms are not (#87, #115, #116)

**Not applicable:**

- — Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, XML, XAML, Markdown: Tailwind is a CSS framework; only CSS handles it; these languages have no Tailwind support.

### Bulma

Host language: CSS

Done 2 · Partial 1 · Not done 0 · Not verified 0 · Not applicable 2

- [x] LB01 Declared dependency: `package.json` dependencies are read by the JS/TS manifest parser
- — LB02 Framework structure: not applicable to a CSS framework
- — LB03 Framework calls and hooks: not applicable to a CSS framework
- [x] LB04 Template and markup links: HTML class selector references resolve to matching elements (HTML integration tests)
- [~] LB05 Stylesheet selectors: the shared CSS parser indexes selectors; it does not index declarations or values, and there is no Bulma-specific regression fixture

**Not applicable:**

- — Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, HTML, XML, XAML, Markdown: Bulma is a CSS framework; these languages have no Bulma stylesheet-selector support.

### OpenResty (`ngx_lua`)

Host language: Lua

Done 0 · Partial 3 · Not done 1 · Not verified 0 · Not applicable 1

- [~] LB01 Declared dependency: `resty.*` imports resolve to nothing local; LuaRocks rows cover declared modules
- [~] LB02 Framework structure: module tables indexed; `ngx.*` calls are recorded by name, handlers are not framework-aware
- [~] LB03 Framework calls and hooks: `ngx.*` calls recorded by name only
- [ ] LB04 Template and markup links: nginx.conf phase bindings (`content_by_lua_file`) are not indexed, so the entry point is not found
- — LB05 Stylesheet selectors: not applicable to OpenResty

**Not applicable:**

- — Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Bash, PowerShell, HTML, CSS, XML, XAML, Markdown: OpenResty is a Lua web platform; these languages have no OpenResty support.
