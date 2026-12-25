# Library indexing progress

Each example is application-owned source with a fixed external dependency version. Index it with `mct-cli --root examples/library-indexing/<language>/<library> init`; dependencies are not needed for indexing. The per-library observations below were made before later hierarchy expansions, so file counts describe the initial checks rather than the current project sizes.

## React 19.0.0

- `Counter` renders `CounterLabel` across files; `find_references CounterLabel` reports the `renders` relation resolved to the function.
- Both files parse, the React dependency is detected, and the index reports no parse issues.
- The named import is ambiguous between the same-named module and function; this observation needs separate resolution analysis.
- JSX props and event semantics are not modeled by the existing framework coverage.

## Angular 19.0.0

- Three source files parse and the Angular dependency is detected.
- `get_dependency_graph` resolves the component's `templateUrl` and `styleUrl` to the HTML and CSS files.
- Inline templates, selectors, template event bindings and dependency injection are outside this example's verified scope.

## Vue 3.5.13

- Both single-file components parse; the template's `CounterLabel` render resolves across files.
- The `@click` template expression references the script's `increment` function.
- Props, emitted events and globally registered components remain outside the modeled scope.

## jQuery 3.7.1

- The plugin assignment defines `jQuery.fn.markSelected` and the call in the application reaches it as an ambiguous receiver candidate, matching the documented scope.
- Both files parse; computed plugin names and selector resolution were not checked.

## Lodash 4.17.21

Everything is in [lodash/store](javascript-typescript/lodash/store/README.md).

Sources: Lodash [documentation](https://lodash.com/docs/4.17.15) (`_.chain`, implicit `_(value)` wrapper chains, `_.flow`, `_.conforms`, `_.memoize`, `_.debounce`, `_.template`, `_.mixin`) and the [per-method packages note](https://lodash.com/per-method-packages). Version from npm (`lodash` 4.17.21), 2026-12-06.

- `_.map` is external even when the project defines a different `map` function.
- `showOrderReport` calls `cachedRevenue` (a `memoize` wrapper), `createSaver`, `formatReport` and `topCustomers` across modules (resolved). The compiled template `row` is a local binding, so `row(...)` resolves to it.
- A local function passed by value is a `references` row: `normalize` in `_.map(rawOrders, normalize)` and `revenueByRegion` in `_.flow([...])`.
- Limitation: an imported function passed by value (`sumBy(group, lineTotal)`, `_.flow([cleanOrders, ...])`, `memoize(reportPipeline, ...)`) only has its `imports` row. A `const` passed by value (`isValid`) has no row.
- Negative cases: `_.map`, `_.chain` and `_.toPairs` are external; methods of a chain (`groupBy`, `mapValues`, `value`) and the default import of `lodash/sumBy.js` are unresolved. `_.percentOf(...)`, added by `_.mixin`, is external and does not link to the project function.
- With `lodash-es`, `map` on a namespace, default or aliased binding is external; named and per-method imports are unresolved.
- A default import of a relative `lodash.js` or `lodash-es.js` is wrongly reported `external`. A default import of an excluded relative `helpers.js` is wrongly linked by name to a project `List.map`.
- With the stand-in modules indexed, the named `lodash-es` import of `map` is wrongly linked to the project `lodash-es.js`.
- No dead-code candidates under `src/`; no circular dependencies.

## Underscore 1.13.7

Everything is in [underscore/store](javascript-typescript/underscore/store/README.md).

Sources: Underscore docs for [chaining](https://underscorejs.org/#chaining), [`template`](https://underscorejs.org/#template), [`partial`](https://underscorejs.org/#partial), [`debounce`](https://underscorejs.org/#debounce) and [`mixin`](https://underscorejs.org/#mixin). Version from npm (`underscore` 1.13.7), 2026-12-06.

- `_.map` is external even when the project defines a different `map` function.
- `showBookShelves` calls `shelves`, `byIsbn`, `byAuthor`, `clearance`, `renderShelf` and `bindSearch` across modules (resolved). `bookRow(...)`, a compiled template in a `const`, resolves.
- `partial(discounted, 0.3)` and `_.partial(matches, ...)` are resolved `references` rows.
- Negative cases: `_.chain`, `_.map`, `_.pluck` are external; chained steps and named Underscore imports (`indexBy`, `groupBy`) are unresolved.
- Limitations: an imported function passed to `.filter` (`inStock`) only has its `imports` row; a `_.mixin` function (`capitalize`) is not a symbol, so `_.capitalize(...)` is external.
- `U.map` on a default, namespace, specifier, dynamic or `require` binding of `"underscore"` is external; a `const map = U.map` alias is unresolved.
- With `import U = require("underscore")` the call is wrongly linked by name to a project `List.map`, as is `U.map` through a default import of an excluded project helper.
- No dead-code candidates under `src/`; no circular dependencies.

## GSAP 3.12.5

Everything is in [gsap/store](javascript-typescript/gsap/store/README.md).

Sources: GSAP docs for [Timeline](https://gsap.com/docs/v3/GSAP/Timeline/), [`gsap.registerEffect`](https://gsap.com/docs/v3/GSAP/gsap.registerEffect()), [`gsap.context`](https://gsap.com/docs/v3/GSAP/gsap.context()), [`gsap.matchMedia`](https://gsap.com/docs/v3/GSAP/gsap.matchMedia()) and [ScrollTrigger](https://gsap.com/docs/v3/Plugins/ScrollTrigger/). Version from npm (`gsap` 3.12.5), 2026-12-06.

- `gsap.to` is external even when the project defines a different `to` function.
- `mountPage` calls `registerEffects`, `heroTimeline` and `revealSections` inside `gsap.context`/`matchMedia` callbacks (resolved). Helpers in timeline options (`staggerFor`, `durationFor`) resolve.
- An `onComplete: markDone` callback is a resolved `references` row.
- Negative cases: `gsap.timeline`, `gsap.context`, `gsap.matchMedia` and `gsap.registerEffect` are external; timeline methods (`.from`, `.to`), `gsap.utils.toArray` and `ScrollTrigger.create` are unresolved.
- Limitation: an effect registered by name (`fadeUp`) is not a symbol, so `tl.fadeUp(...)` and `gsap.effects.fadeUp(...)` are unresolved.
- No dead-code candidates under `src/`; no circular dependencies.
- Plugin objects and timeline values are not modeled.
- With a project `gsap.js`, a named npm import from `"gsap"` bound as `gsap` is wrongly linked to that file (checked with `gsap` 3.15.1).
- A default or named import of a project `./lib/gsap.js` bound as `gsap` gets the right file edge, but its `from` call is wrongly reported `external`.
- Beside a project `gsap.js`, the npm default import `import gsap from "gsap"` is wrongly linked to it.

## Modernizr 3.13.1

Everything is in [modernizr/store](javascript-typescript/modernizr/store/README.md).

Sources: [Modernizr documentation](https://modernizr.com/docs) (custom builds and `modernizr-config.json`, `Modernizr.addTest`, `Modernizr.on`, `Modernizr.mq`, `Modernizr.prefixed`, `Modernizr.atRule`, `Modernizr.hasEvent`). Version from npm (`modernizr` 3.13.1), 2026-12-06.

- An unbound `Modernizr.addTest` global is external even when the project defines a different `addTest` function.
- `mountGallery` calls `registerCustomTests`, `currentLayout`, `transformProperty`, `canAnimate` and `whenImagesReady` across modules (resolved). Helpers inside `addTest` arguments and the `Modernizr.on` callback resolve.
- Negative cases: `modernizr.build` and the global `Modernizr.prefixed` are external; methods of an injected `Modernizr` are unresolved and never link to the project's own `prefixed`.
- Limitation: a detect added by name (`popover`) is not a symbol.
- With a project `modernizr.js`, a named npm import `build` from `"modernizr"`, aliased or not, is wrongly linked to that file's `build`.
- `Modernizr.build` on a default import of the project file is wrongly reported `external`.
- No dead-code candidates under `src/` or `build/`; no circular dependencies.

## Astro 5.1.0

- Both `.astro` files parse; the page's render of `Greeting` resolves to the component file.
- Template expressions, styling and content collections are outside the verified scope.

## Next.js 15.0.0

- The App Router page parses and `find_dead_code` annotates its default export as a possible Next.js entry point.
- Routing graphs, dynamic segments and layouts are outside this example's verified scope.

## cffi 1.17.1

- The decorated callback parses and is annotated as a possible `def_extern` entry point in `find_dead_code`.
- C declarations and C-side names are not modeled.

## boto3 1.35.0

- The example parses and `find_calls build_client` records `client`: `app.py,4,18,python,build_client,calls,client,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## packaging 24.2

- The example parses and `find_calls parse_version` records `Version`: `app.py,4,12,python,parse_version,calls,Version,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## typing-extensions 4.12.2

- The example parses and `find_calls make_item` records `Item`: `app.py,7,12,python,make_item,calls,Item,1,resolved,declared,1,L3`.
- This is a focused application-source check; it does not establish full framework coverage.

## certifi 2024.8.30

- The example parses and `find_calls ca_bundle` records `where`: `app.py,4,20,python,ca_bundle,calls,where,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## idna 3.10

- The example parses and `find_calls encode_host` records `encode`: `app.py,4,17,python,encode_host,calls,encode,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## urllib3 2.2.3

- The example parses and `find_calls make_pool` records `PoolManager`: `app.py,4,20,python,make_pool,calls,PoolManager,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## charset-normalizer 3.4.0

- The example parses and `find_calls detect` records `from_bytes`: `app.py,4,12,python,detect,calls,from_bytes,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## requests 2.32.3

- The example parses and `find_calls create_session` records `Session`: `app.py,4,21,python,create_session,calls,Session,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## cryptography 44.0.0

- The example parses and `find_calls cipher` records `Fernet`: `app.py,4,12,python,cipher,calls,Fernet,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## PySide6 6.8.1

- The example parses and `find_calls create_app` records `QApplication`: `app.py,4,12,python,create_app,calls,QApplication,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## customtkinter 5.2.2

- The example parses and `find_calls create_window` records `CTk`: `app.py,4,16,python,create_window,calls,CTk,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## kivy 2.3.0

- The example parses and `find_calls create_button` records `Button`: `app.py,4,12,python,create_button,calls,Button,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## pygame 2.6.1

- The example parses and `find_calls start` records `init`: `app.py,4,19,python,start,calls,init,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## dearpygui 2.0.0

- The example parses and `find_calls create_interface` records `add_button`: `app.py,4,16,python,create_interface,calls,add_button,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## Flask 3.1.0

- The example parses and `find_calls create_app` records `Flask`: `app.py,4,11,python,create_app,calls,Flask,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## Django 5.1.4

- The example parses and `find_calls routes` records `path`: `app.py,7,13,python,routes,calls,path,1,unresolved,,0,`.
- This is a focused application-source check; it does not establish full framework coverage.

## Express 5.3.0

Sources: [routing](https://expressjs.com/en/guide/routing.html) (5.x docs: verb methods, `app.route()`, `express.Router()` mounted with `app.use('/prefix', router)`, middleware with `next`) and [error handling](https://expressjs.com/en/guide/error-handling.html) (four-argument error middleware). Version from the npm registry, 2026-12-06.

- All nine source files parse; `get_indexing_status` reports one manifest with one declared dependency.
- `find_calls createApp` records `express()` as `src/app.js,7,15,…,calls,express,1,unresolved` and each `app.use`/`app.get` as an unresolved member call.
- `get_dependency_graph src/app.js` follows the router and middleware imports two levels deep and lists `Router` and `express` as external imports.
- Route registration is not modeled; a handler is linked only as an ordinary value. `app.get('/health', health)` with `health` in the same file is `createApp,references,health,…,resolved`. `productsRouter.get('/', indexProducts)` with an imported handler adds nothing: the import row in `src/routes/products.js` is its only reference. A scratch probe gave the same split for a module-level `router.get`. No route path or HTTP method is stored.
- Handlers stay out of `find_dead_code` because their import or value reference counts as a use, not because the route is known.
- A named import whose module file has the same name (`requireApiKey` from `requireApiKey.js`) also yields an `ambiguous` import row naming the module and the function, the same observation as React's `CounterLabel`.

## Fastify 5.12.8

Sources: [routes](https://fastify.dev/docs/latest/Reference/Routes/) (shorthand methods, `fastify.route({ method, url, schema, handler })`), [plugins](https://fastify.dev/docs/latest/Reference/Plugins/) (`register` with `prefix`, async plugin signature), [encapsulation](https://fastify.dev/docs/latest/Reference/Encapsulation/) (`fastify-plugin` lifts a plugin out of its scope) and [hooks](https://fastify.dev/docs/latest/Reference/Hooks/) (async `onRequest`). `fastify-plugin` 6.0.1, whose README documents `{ fastify: '5.x' }`. Versions from the npm registry, 2026-12-06.

- All ten source files parse; `get_indexing_status` reports one manifest with two declared dependencies.
- `Fastify()` is an unresolved call; `addHook`, `register` and `get` on the instance are unresolved member calls.
- `fp(catalogPlugin, …)` is `references catalogPlugin` because the plugin is declared in the same file.
- Imported values passed to Fastify add nothing beyond their import rows: handlers in `fastify.get`, `fastify.post` and `route({ handler })`, hooks in `addHook`, and schemas in `schema`. No route path, method, prefix or hook name is stored.
- A decorator is not modeled: `this.catalog.find(…)` in a handler is an unresolved `find` call, not linked to `createCatalog`'s `find`.

## Svelte 5.60.2 / SvelteKit 3.5.0

Sources: [routing](https://svelte.dev/docs/kit/routing) (`+page.svelte`, `+page.server.js`, `+server.js`, `[id]` parameters), [loading data](https://svelte.dev/docs/kit/load) (server `load`, `error()`), [`$state`](https://svelte.dev/docs/svelte/$state) and [`.svelte.js` files](https://svelte.dev/docs/svelte/svelte-js-files) (runes outside components), and Node's [subpath imports](https://nodejs.org/api/packages.html#subpath-imports) for `#lib`. Versions from the npm registry, 2026-12-06 (`@sveltejs/vite-plugin-svelte` 7.3.3, `@sveltejs/adapter-auto` 9.0.0, `vite` 8.4.1).

- The nine `.js` files and `app.html` parse; the five `.svelte` files are only catalogued (`find_files` category `other`, `unknown: unregistered extension .svelte`), so their imports, `$props`, `$derived` and markup add nothing.
- `#lib/server/products.js` resolves through the `package.json` `imports` map: `load` calls `listProducts` `resolved,declared`, with a graph edge. SvelteKit's `$lib/…` alias lives in generated config; a scratch probe linked it only by unique name (`ambiguous` and no edge once another file declares the same function).
- Route exports are not entry points: both `load` functions and `GET` are `find_dead_code` candidates without a `possible entry point` note. `error()` and `json()` from `@sveltejs/kit` are unresolved calls.
- `$state({…})` in `cart.svelte.js` is an unresolved call from the module. The `src/lib/index.js` re-exports are `references` with `name` evidence, so the library functions are not dead code.
- `export { … } from './cart.svelte.js'` gave no graph edge: the dotted stem was treated as an asset. Fixed in #732 (with a regression test); this example does not assert the edge, so it passes before and after that fix.

## Nuxt 4.7.1

Sources: [pages](https://nuxt.com/docs/4.x/directory-structure/app/pages), [layouts](https://nuxt.com/docs/4.x/directory-structure/app/layouts), [components](https://nuxt.com/docs/4.x/directory-structure/app/components) and [composables](https://nuxt.com/docs/4.x/directory-structure/app/composables) (auto-imports), [server](https://nuxt.com/docs/4.x/directory-structure/server) (`server/api`, `server/utils`, `defineEventHandler`, `getQuery`, `getRouterParam`, `createError`) and [`useFetch`](https://nuxt.com/docs/4.x/api/composables/use-fetch). Version from the npm registry, 2026-12-06.

- All twelve `.ts`, `.vue` and `.mjs` files parse; `.vue` script blocks and templates are indexed as in the Vue example.
- Auto-imports link by unique name only: `usePrice` (from `ProductCard.vue` and `products/[id].vue`), `listProducts` and `findProduct` (from the server routes) are `resolved,name`, and `<ProductCard>` in `pages/index.vue` is a `renders` row `resolved,name`. None of them adds a graph edge: `server/api/products.get.ts` and `app/pages/index.vue` have no edges. A duplicate name elsewhere would make them ambiguous.
- Nuxt and h3 globals stay unresolved: `defineEventHandler`, `getQuery`, `useFetch`, `useRoute`, `<NuxtPage>`, `<NuxtLink>`.
- `find_dead_code .` has no candidates here: server routes are default exports and the util/composable functions are referenced by name.
- The `~`/`~~` aliases and `.nuxt/tsconfig.json` are generated by Nuxt and not read; the example avoids them.

## Handlebars 4.7.10

Sources: [guide](https://handlebarsjs.com/guide/), [expressions and helpers](https://handlebarsjs.com/guide/expressions.html), [partials](https://handlebarsjs.com/guide/partials.html), [block helpers](https://handlebarsjs.com/guide/block-helpers.html) (`options.fn`/`options.inverse`), [built-in helpers](https://handlebarsjs.com/guide/builtin-helpers.html) and the [compilation](https://handlebarsjs.com/api-reference/compilation.html) and [runtime](https://handlebarsjs.com/api-reference/runtime.html) API (`compile` with `strict`, `create`, `registerHelper`, `registerPartial`). Version from the npm registry, 2026-12-06.

- The four `.js` files and the test parse; the two `.hbs` templates are only catalogued (`unknown: unregistered extension .hbs`), so `{{price}}`, `{{#inStock}}` and `{{> productCard}}` are not linked to anything.
- `Handlebars.create()`, `registerHelper`, `registerPartial` and `compile` are `unresolved` calls, not `external`: the JS parser marks member calls external only for its listed global objects (`_`, `gsap`, `Modernizr`; `crates/mct-lang-js-ts/src/libraries/namespaces.rs`). A scratch probe confirmed `_.map` external and `Handlebars.compile` unresolved with the same import shape.
- A helper passed by value (`registerHelper('price', formatPrice)`) adds no `references` row; the import keeps `formatPrice` off the dead-code list. A helper defined inline in `registerHelper` and never imported would only be reachable through the template.

## EJS 7.0.2

Sources: [EJS docs](https://ejs.co/#docs) (`<%= %>` escaped output, `<%- %>` unescaped output, `include(path, data)`), Express 5.x [using template engines](https://expressjs.com/en/guide/using-template-engines.html) (`app.set('views')`, `app.set('view engine', 'ejs')`), [`res.render`](https://expressjs.com/en/5x/api.html#res.render) and [`app.locals`](https://expressjs.com/en/5x/api.html#app.locals). Versions from the npm registry (ejs 7.0.2, express 5.3.0), 2026-12-06.

- The five `.js` files parse and the router resolves `listProducts`/`findProduct` from the service. The six `.ejs` views are only catalogued (`unknown: unregistered extension .ejs`).
- `res.render('products/index', …)` is an `unresolved` call. The view name is a string, so there is no edge from the router to the `.ejs` file. `include('../partials/…')` inside views is not recorded.
- `app.locals.formatPrice = formatPrice` exposes the formatter to every view but adds no reference. Only the import row from `src/app.js` keeps it off the dead-code list.

## Pug 3.0.4

Sources: [getting started](https://pugjs.org/api/getting-started.html) and [API reference](https://pugjs.org/api/reference.html) (`compileFile`, `cache`), [Express integration](https://pugjs.org/api/express.html), and the language pages for [includes](https://pugjs.org/language/includes.html), [inheritance](https://pugjs.org/language/inheritance.html) (`extends`/`block`), [mixins](https://pugjs.org/language/mixins.html) and [iteration](https://pugjs.org/language/iteration.html). Versions from the npm registry (pug 3.0.4, express 5.3.0), 2026-12-06.

- The six `.js` files and the test parse. The orders route resolves `buildReceipt`, and the compiled template function (`renderReceipt`) resolves to its local declaration. The six `.pug` views are only catalogued (`unknown: unregistered extension .pug`).
- `pug.compileFile` and `res.render` are `unresolved` calls, not `external`, and add no edge to a view file. `extends`, `include`, `block` and `+productCard` mixin calls are not recorded.
- `formatPrice` reaches templates through `app.locals` and as a template local (`renderReceipt({ formatPrice })`). Neither adds a reference: only the imports are recorded.

## Advanced projects

Second-round fixtures named `<library>-advanced`. They keep the basic fixture and its tests unchanged and add the structure a production app grows into. Official guides set the practices. Repositories linked as references were read for layout only; no code was copied.

### Express 5.3.0 (advanced)

Sources: Express [routing](https://expressjs.com/en/guide/routing.html) (`router.route`, `router.param`, `Router({ mergeParams })`), [error handling](https://expressjs.com/en/guide/error-handling.html) (four-argument handlers, `res.headersSent`), [performance best practices](https://expressjs.com/en/advanced/best-practice-performance.html), [graceful shutdown](https://expressjs.com/en/advanced/healthcheck-graceful-shutdown.html) and the [5.x migration guide](https://expressjs.com/en/guide/migrating-5.html). Layout references: [route-separation](https://github.com/expressjs/express/tree/master/examples/route-separation) and [params](https://github.com/expressjs/express/tree/master/examples/params) examples, [Node.js best practices](https://github.com/goldbergyoni/nodebestpractices) (component layering, error classes).

- Fourteen `.js` files across the composition root, router factories, middleware, the error hierarchy, the domain services and a repository class. No dead-code candidates; no cycles.
- `extends HttpError` and `super(...)` resolve to the base class. The error handler's `instanceof HttpError` is a `references` row to the imported class.
- A class method called on an injected repository (`repository.insert`) links as `ambiguous,receiver` to `InMemoryProductRepository`.
- Methods of the object a service factory returns (`get`, `list`, `forProduct`) are function symbols. Calls through the injected object (`products.get(id)`, `reviews.forProduct(...)`) stay `unresolved`, even when the name is unique.
- `return function validate(...)` inside the middleware factory is not a symbol. `find_symbol validate` returns only the `validate.js` module.

### Fastify 5.12.8 (advanced, TypeScript)

Sources: Fastify [plugins](https://fastify.dev/docs/latest/Reference/Plugins/), [plugins guide](https://fastify.dev/docs/latest/Guides/Plugins-Guide/), [encapsulation](https://fastify.dev/docs/latest/Reference/Encapsulation/), [decorators](https://fastify.dev/docs/latest/Reference/Decorators/), [hooks](https://fastify.dev/docs/latest/Reference/Hooks/), [validation and serialization](https://fastify.dev/docs/latest/Reference/Validation-and-Serialization/) (`addSchema`, `$ref`) and [testing](https://fastify.dev/docs/latest/Guides/Testing/). Versions from the npm registry (fastify 5.12.8, fastify-plugin 6.0.1, @fastify/autoload 6.6.0), 2026-12-06. Layout reference: [fastify/demo](https://github.com/fastify/demo) and [fastify-plugin](https://github.com/fastify/fastify-plugin).

- Twelve `.ts`/`.mjs` files parse. `implements Repository` and type-only imports (`NewProduct`) resolve.
- `fastify.products.insert(...)` is `ambiguous,receiver` between the class method and the interface method it implements.
- Each `declare module 'fastify'` block is a local `FastifyInstance` interface. Its fields (`products`) are field symbols.
- `@fastify/autoload` loads `plugins/` and `routes/` at runtime, so `src/app.ts` has no edges to them. They stay off the dead-code list for other reasons. A route plugin `const` is referenced by its own `export default` row. A function passed to `fp(async function repository …)` is not a symbol (`find_symbol repository` returns the module).
- `fastify.decorate('authenticate', …)` and `addHook('onRequest', fastify.authenticate)` record nothing for `authenticate`. `addSchema(productSchema)` keeps only the import row.
- `export default products` (a route plugin) was `ambiguous` between the local `const products` and the `products` field of the augmented interface. A separate parser fix marks exported bindings as top-level names. This example does not assert that row.

### Flask 3.1.3 (advanced)

Sources: Flask [application factories](https://flask.palletsprojects.com/en/stable/patterns/appfactories/), [blueprints](https://flask.palletsprojects.com/en/stable/blueprints/), [configuration](https://flask.palletsprojects.com/en/stable/config/) (`from_prefixed_env`), the tutorial's [database](https://flask.palletsprojects.com/en/stable/tutorial/database/) (`g`, `teardown_appcontext`, `click` command) and [views](https://flask.palletsprojects.com/en/stable/tutorial/views/) (`before_app_request`, `login_required` with `functools.wraps`), [class-based views](https://flask.palletsprojects.com/en/stable/views/) (`MethodView`, `as_view`, `init_every_request`), [error handling](https://flask.palletsprojects.com/en/stable/errorhandling/) and the [CLI](https://flask.palletsprojects.com/en/stable/cli/). Version from PyPI, 2026-12-06. Layout reference: the [Flask tutorial example](https://github.com/pallets/flask/tree/main/examples/tutorial).

- Ten `.py` files and six Jinja templates parse. Factory calls into sibling modules resolve: `db.init_app` and `api.register_api` by `name`, the imported `register_error_handlers` by `declared`.
- Functions passed to Flask hooks by value (`teardown_appcontext(close_db)`, `cli.add_command(init_db_command)`, `register_error_handler(HTTPException, handle_http_error)`) are `references` to the local definition.
- The bare decorator `@login_required` is a `references` row. `@bp.before_app_request` records nothing, so `load_logged_in_user` is a dead-code candidate.
- `ProductApi.as_view(...)` records an unresolved `as_view` call and no reference to `ProductApi`, so the `MethodView` class is a dead-code candidate. Its `get`/`post` verbs are not entry points.
- `@bp.route`/`@bp.get`/`@bp.post` handlers are HTTP entry points. The blueprint's `url_prefix` is not applied (`POST /login`, not `/auth/login`).
- `indexing_test_helper.py` gained `index_project`, the counterpart of the JS helper's `indexProject`, so Python tests can assert several tools on one index.

### Django 6.1.4 (advanced)

Sources: Django [generic display views](https://docs.djangoproject.com/en/stable/topics/class-based-views/generic-display/), [authentication](https://docs.djangoproject.com/en/stable/topics/auth/default/) (`LoginRequiredMixin`), [managers](https://docs.djangoproject.com/en/stable/topics/db/managers/) (`QuerySet.as_manager()`), [signals](https://docs.djangoproject.com/en/stable/topics/signals/) (`@receiver`, connected in `AppConfig.ready()`), [applications](https://docs.djangoproject.com/en/stable/ref/applications/), [custom management commands](https://docs.djangoproject.com/en/stable/howto/custom-management-commands/), [custom template tags and filters](https://docs.djangoproject.com/en/stable/howto/custom-template-tags/), [middleware](https://docs.djangoproject.com/en/stable/topics/http/middleware/) and [URL dispatcher](https://docs.djangoproject.com/en/stable/topics/http/urls/) (`app_name`, `include`). Version from PyPI, 2026-12-06. Layout reference: [djangoproject.com](https://github.com/django/djangoproject.com) (apps with `management/commands`, `templatetags`, signals).

- 23 `.py` files and four templates parse. `ProductQuerySet` methods called through `Product.objects` link: `published` by `name`, `cheaper_than` as `ambiguous,receiver`. The model property's `with_vat` call resolves `declared`, and `ready()` importing `signals` links the module.
- Ten classes and functions that Django reaches by convention are false dead-code candidates, plus two inner `Meta` classes:
  - class-based views used as `views.X.as_view()`;
  - `MIDDLEWARE` and `INSTALLED_APPS` dotted strings;
  - `@admin.register(Product)`, `@receiver(post_save, …)` and `@register.filter`;
  - the management `Command`;
  - `ProductQuerySet.as_manager()`.
- A call on a class (`X.as_view()`, `X.as_manager()`) records only the unresolved method, not a reference to `X`. The same gap leaves the Flask `MethodView` unreferenced.
- `include("catalog.urls")` is a string, so `config/urls.py` has no edges. `path()` routes are not entry points.

### React 19.3.1 + React Router 8.5.3 (advanced)

Sources: React [`lazy`](https://react.dev/reference/react/lazy), [`Suspense`](https://react.dev/reference/react/Suspense), [`useReducer`](https://react.dev/reference/react/useReducer), [scaling up with reducer and context](https://react.dev/learn/scaling-up-with-reducer-and-context), [error boundaries](https://react.dev/reference/react/Component#catching-rendering-errors-with-an-error-boundary), [`memo`](https://react.dev/reference/react/memo) and the [React 19 release notes](https://react.dev/blog/2024/12/05/react-19) (`ref` as a prop, `<Context>` as provider, `use`). React Router data mode: [routing](https://reactrouter.com/start/data/routing), [data loading](https://reactrouter.com/start/data/data-loading) and [actions](https://reactrouter.com/start/data/actions). Versions from the npm registry (react 19.3.1, react-router 8.5.3, vite 8.4.1), 2026-12-06. Reference: the [React Router examples](https://github.com/remix-run/react-router/tree/main/examples).

- Nineteen `.ts`/`.tsx` files parse. JSX renders resolve by `name`, including the provider in `main.tsx` and a `memo(function ProductGrid …)` component. Hooks and the reducer resolve `declared`. The lazy route and `lazy(() => import(…))` are dependency-graph edges.
- `import { SearchInput } from './SearchInput.tsx'` is `ambiguous` between the file's module and the export: [ADR-026](../../docs/01-architecture/adrs/026-same-file-module-shadowing.md) keeps module candidates for every `imports` row. The `renders` row still resolves.
- `const Reviews = lazy(() => import('./Reviews.tsx'))` and the default-exported `Reviews` are two candidates for `<Reviews />`.
- Route objects (`Component: ProductsPage`, `loader: productsLoader`) pass values in an object literal. Only the imports are recorded.
- `class ErrorBoundary extends Component` (imported from `react`) resolves by `name` to the lazy route's `export function Component`. A bare specifier is not treated as external, so a same-named repository symbol wins.
- The type arguments of `extends Component<Props, State>` are not references, so `interface Props` is a dead-code candidate.

### Next.js 16.5.0 (advanced)

Sources: Next.js [fetching data](https://nextjs.org/docs/app/getting-started/fetching-data), [mutating data](https://nextjs.org/docs/app/getting-started/mutating-data) and [`'use server'`](https://nextjs.org/docs/app/api-reference/directives/use-server) (authorize inside every action), [route handlers](https://nextjs.org/docs/app/api-reference/file-conventions/route), [proxy](https://nextjs.org/docs/app/api-reference/file-conventions/proxy) (`middleware` renamed in v16), [`generateStaticParams`](https://nextjs.org/docs/app/api-reference/functions/generate-static-params), [`generateMetadata`](https://nextjs.org/docs/app/api-reference/functions/generate-metadata), [error](https://nextjs.org/docs/app/api-reference/file-conventions/error) and [loading](https://nextjs.org/docs/app/api-reference/file-conventions/loading) files, [route groups](https://nextjs.org/docs/app/api-reference/file-conventions/route-groups) and [`revalidatePath`](https://nextjs.org/docs/app/api-reference/functions/revalidatePath). Version from the npm registry, 2026-12-06. Reference: the [Next.js examples](https://github.com/vercel/next.js/tree/canary/examples).

- Sixteen `.ts`/`.tsx` files parse, including paths with `(group)` and `[slug]` segments.
- All eleven dead-code candidates carry a `possible entry point` note:
  - the layout and the pages;
  - `loading`/`error`/`not-found`;
  - `generateStaticParams` and `generateMetadata`;
  - the `GET` route handler;
  - `proxy` in `proxy.ts` (`proxy-file-convention`).
- The server action is passed by value to `useActionState`, so `createProduct` keeps only its import row. `'use client'`/`'use server'` boundaries are not recorded.
- Named imports of a component from a file of the same name (`import { PriceTag } from '…/PriceTag.tsx'`) are `ambiguous` with the module, as in the React example. Both candidates sit on line 1 here.

### Vue 3.5.47 + Vue Router 5.6.1 (advanced)

Sources: Vue [composables](https://vuejs.org/guide/reusability/composables.html), [provide/inject](https://vuejs.org/guide/components/provide-inject.html) (typed `InjectionKey`), [component v-model](https://vuejs.org/guide/components/v-model.html) (`defineModel`), [async components](https://vuejs.org/guide/components/async.html) and [TypeScript with the Composition API](https://vuejs.org/guide/typescript/composition-api.html). Vue Router: [navigation guards](https://router.vuejs.org/guide/advanced/navigation-guards.html), [lazy loading](https://router.vuejs.org/guide/advanced/lazy-loading.html) and [passing props](https://router.vuejs.org/guide/essentials/passing-props.html). Versions from the npm registry, 2026-12-06. Reference: the [Vue SFC playground](https://github.com/vuejs/core/tree/main/packages-private/sfc-playground) for `<script setup lang="ts">` shape.

- Eighteen `.ts`/`.vue` files parse, and default-imported SFCs render by `name`. Lazy route components (`component: () => import('./views/X.vue')`) are dependency-graph edges.
- Each composable is named after its file (`useFetch.ts` exports `useFetch`). The call resolves `declared`, but the named import is `ambiguous` with the module (ADR-026), as with React components.
- `const ReviewList = defineAsyncComponent(() => import('…/ReviewList.vue'))` gives `<ReviewList>` two candidates: the SFC and the local.
- `formatPrice` called only inside `<template>` keeps its import rows. `requireAdmin` passed to `router.beforeEach` keeps only its import.
- `cart.add` (used as `@add="cart.add"`) and the `customRef` `get`/`set` are dead-code candidates with an `object-literal-callback` possible-entry-point note.

### Angular 22.3.2 (advanced)

Sources: Angular [signals](https://angular.dev/guide/signals), [dependency injection](https://angular.dev/guide/di/dependency-injection), [HTTP interceptors](https://angular.dev/guide/http/interceptors), [lazy loading](https://angular.dev/guide/routing/lazy-loading), [data resolvers](https://angular.dev/guide/routing/data-resolvers), [route guards](https://angular.dev/guide/routing/route-guards), [inputs](https://angular.dev/guide/components/inputs), [outputs](https://angular.dev/guide/components/outputs) and [control flow](https://angular.dev/guide/templates/control-flow). Version from the npm registry, 2026-12-06. Reference: the [angular.dev examples](https://github.com/angular/angular/tree/main/adev/src/content/examples).

- Eighteen `.ts` files and two HTML files parse. Class methods calling imported helpers resolve `declared` (`add` → `withProduct`).
- DI tokens (`inject(CartStore)`) and standalone `imports: [ProductCardComponent]` arrays record only the import row, with no use at the call site.
- The functional interceptor, guard and resolver are passed by value. Each keeps one import row.
- `loadComponent: () => import('./admin/admin.component.ts').then((m) => m.AdminComponent)` is a graph edge, but `m.AdminComponent` names nothing. `AdminComponent` is the only dead-code candidate, and it has no possible-entry-point note.
- A method called only from a template (`cart.add($event)`, in a `templateUrl` file and an inline template) has no reference.

### SvelteKit 3.5.0 + Svelte 5.60.2 (advanced)

Sources: SvelteKit [migrating to v3](https://svelte.dev/docs/kit/migrating-to-sveltekit-3), [routing](https://svelte.dev/docs/kit/routing), [loading data](https://svelte.dev/docs/kit/load), [form actions](https://svelte.dev/docs/kit/form-actions), [hooks](https://svelte.dev/docs/kit/hooks), [errors](https://svelte.dev/docs/kit/errors) and [`#lib`](https://svelte.dev/docs/kit/$lib). Svelte [`$state`](https://svelte.dev/docs/svelte/$state), [`$derived`](https://svelte.dev/docs/svelte/$derived), [`$props`](https://svelte.dev/docs/svelte/$props), [snippets](https://svelte.dev/docs/svelte/snippet), [`.svelte.js` files](https://svelte.dev/docs/svelte/svelte-js-files) and [context](https://svelte.dev/docs/svelte/context). Versions from the npm registry, 2026-12-06. Reference: [sveltejs/realworld](https://github.com/sveltejs/realworld).

- SvelteKit 3 changes that the fixture follows:
  - `svelte.config.js` is gone (config goes in `sveltekit({ … })`);
  - `$lib` became `#lib` in `package.json` `imports`;
  - `json()` is deprecated;
  - hook types live in `@sveltejs/kit/hooks`.
- `#lib/…` imports in `.js` route modules resolve `declared`, and they are graph edges.
- `sequence(authenticate, securityHeaders)` records `references` rows to the local handles.
- A call inside a form action (`actions = { review: async (…) => … }`) is owned by the module (`+page.server`), not by the action.
- The five `.svelte` files are not parsed (category `other`). So the `.svelte.js` context helpers `setCart`/`getCart` and the `Cart#add` method have no references. The `Stars` component is unknown.
- Seven dead-code candidates have no possible-entry-point note:
  - `load` in each server route;
  - the `GET` handler;
  - `handleError`;
  - the two context helpers.

### Nuxt 4.7.1 (advanced)

Sources: Nuxt [server directory](https://nuxt.com/docs/guide/directory-structure/server), [shared directory](https://nuxt.com/docs/guide/directory-structure/shared), [composables](https://nuxt.com/docs/guide/directory-structure/composables), [utils](https://nuxt.com/docs/guide/directory-structure/utils), [route middleware](https://nuxt.com/docs/guide/directory-structure/middleware), [plugins](https://nuxt.com/docs/guide/directory-structure/plugins), [`useFetch`](https://nuxt.com/docs/api/composables/use-fetch), [`useState`](https://nuxt.com/docs/api/composables/use-state), [auto-imports](https://nuxt.com/docs/guide/concepts/auto-imports) and [error handling](https://nuxt.com/docs/getting-started/error-handling). Version from the npm registry, 2026-12-06. Reference: [nuxt/examples](https://github.com/nuxt/examples).

- No source file imports another. Auto-imported `server/utils` and `app/composables` calls resolve by unique `name`, never `declared`, and the dependency graph has no edges between them.
- A `shared/utils` function has no app or server reference in two cases:
  - passed by value (`readValidatedBody(event, validateProduct)`);
  - used only in a template (`formatPrice`).
- `components/Product/Card.vue` is used as `<ProductCard>`, Nuxt's path-prefixed name. The `renders` row is `unresolved`.
- Negative case: `$fetch.create(...)` in a plugin resolves by unique name to the unrelated `create` function in `pages/admin.vue`. That is a false link.
- Convention files (`server/api`, middleware, plugins) export anonymous defaults, so the only dead-code candidate is the `onRequest` fetch hook (an `object-literal-callback` possible entry point).

### Astro 7.4.14 (advanced)

Sources: Astro [content collections](https://docs.astro.build/en/guides/content-collections/), [`astro:content`](https://docs.astro.build/en/reference/modules/astro-content/), [actions](https://docs.astro.build/en/guides/actions/), [middleware](https://docs.astro.build/en/guides/middleware/), [endpoints](https://docs.astro.build/en/guides/endpoints/), [server islands](https://docs.astro.build/en/guides/server-islands/), [on-demand rendering](https://docs.astro.build/en/guides/on-demand-rendering/) and [routing](https://docs.astro.build/en/guides/routing/). Versions from the npm registry (`astro` 7.4.14, `@astrojs/node` 11.1.15), 2026-12-06.

- Components, layouts and the `server:defer` island render by `name` from their imports. The page's dependency graph reaches `src/lib` through the components.
- A call inside an action `handler` is owned by the actions module. `actions.addReview` in a page names nothing.
- Middleware built with `defineMiddleware(...)` and stored in a `const` gets no row from `sequence(authenticate, securityHeaders)`. SvelteKit's function-declaration handles do get `references` rows.
- Content collections (`collections`, `reference('categories')`, `getEntry`) are not modeled.
- Five dead-code candidates:
  - three `interface Props` declarations that Astro reads implicitly;
  - the `App.Locals` augmentation in `src/env.d.ts`.

  None of these has a note. `getStaticPaths` keeps its `astro-page-convention` note.

### PySide6 6.12.1 (advanced)

Sources: Qt for Python [signals and slots](https://doc.qt.io/qtforpython-6/tutorials/basictutorial/signals_and_slots.html), [model/view programming](https://doc.qt.io/qtforpython-6/overviews/qtwidgets-model-view-programming.html), [`QAbstractListModel`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/QAbstractListModel.html), [`QSortFilterProxyModel`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/QSortFilterProxyModel.html), [`QThreadPool`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/QThreadPool.html), [`QRunnable`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/QRunnable.html), [`QAction`](https://doc.qt.io/qtforpython-6/PySide6/QtGui/QAction.html), [`QSettings`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/QSettings.html) and [`Property`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/Property.html). Version from PyPI (`PySide6` 6.12.1), 2026-12-06.

- Slots connected through `self` and the `Property` getter are `references` to the class's method.
- Another object's method as a slot (`self.model.replace_all`, `self.proxy.setFilterFixedString`) records nothing.
- `Signal` fields have no reference from `.emit()` or `.connect()`.
- Qt's virtual overrides (`rowCount`, `data`, `roleNames`, `filterAcceptsRow`, `closeEvent`) have no caller in the project. They are methods, so `find_dead_code` does not list them. It reports 0 candidates under `tracker/`.
- `self.sourceModel().data(...)` is `ambiguous` by receiver to `TaskListModel.data`.
- `super().closeEvent(event)` is `ambiguous` by receiver, and its only candidate is the class's own `closeEvent`. `super().m()` lists every project method named `m`, the caller's own included. The test does not pin it.
- `find_calls` for `run` returns the calls of both `tracker/app.py:run` and `LoadTasksWorker.run`.

### Pygame 2.6.1 (advanced)

Sources: pygame [sprite module](https://www.pygame.org/docs/ref/sprite.html), [sprite tutorial](https://www.pygame.org/docs/tut/SpriteIntro.html), [time](https://www.pygame.org/docs/ref/time.html), [event](https://www.pygame.org/docs/ref/event.html), [Rect](https://www.pygame.org/docs/ref/rect.html), [display](https://www.pygame.org/docs/ref/display.html), [key](https://www.pygame.org/docs/ref/key.html) and the [newbie guide](https://www.pygame.org/docs/tut/newbieguide.html). Version from PyPI (`pygame` 2.6.1), 2026-12-06.

- Scenes share a `Scene` base. `type_hierarchy` lists the three scenes as resolved `extends` children.
- `self.scene.handle_event(event)` in the game loop lists all four `handle_event` methods. `self.scene.update(dt)` also lists `Player.update` and `Rock.update`, because the receiver type is not known.
- Negative case: `self.all_sprites.update(...)` and `self.all_sprites.draw(screen)` call pygame's `Group` methods, but they list the project's `update` and `draw` methods as candidates.
- An inherited `Sprite` method (`self.kill()`) is unresolved. The custom event constant (`SPAWN_EVENT`) has resolved `references` rows.
- `super().__init__(...)` lists every project `__init__` (7 candidates). The test does not pin it, because the `super()` fix changes it.
- No dead-code candidates under `dodger/`: methods are not listed, and every class is called.

### Requests 2.32.3 (advanced)

Sources: Requests [advanced usage](https://requests.readthedocs.io/en/latest/user/advanced/) (sessions, transport adapters, custom authentication, event hooks, streaming downloads, link headers, timeouts), [API reference](https://requests.readthedocs.io/en/latest/api/) and urllib3 [`Retry`](https://urllib3.readthedocs.io/en/stable/reference/urllib3.util.html#urllib3.util.Retry). Version from PyPI (`requests` 2.32.3), 2026-12-06.

- `GitHubClient.repo` and `GitHubClient.issues` call `self._get(...)`, which resolves to the method in the same class.
- Helpers resolve across modules: `parse_issue`, `next_url` and `error_for` have resolved `calls` rows to their declarations.
- `build_session` calls `TokenAuth` and `TimeoutAdapter` (resolved). The response hook `log_response` is appended as a value, so it has a resolved `references` row.
- Negative cases: `self.session.get(...)`, `response.raise_for_status()` and `response.iter_content(...)` are Requests methods, so they are unresolved. `type_hierarchy` stops at `HTTPAdapter` and `AuthBase` (unresolved).
- `super().send(...)` in `TimeoutAdapter` is ambiguous today. The test does not pin it, because the `super()` fix changes it.
- No dead-code candidates under `ghclient/`.

### jQuery 3.7.1 (advanced)

Sources: jQuery [advanced plugin concepts](https://learn.jquery.com/plugins/advanced-plugin-concepts/) (public defaults, `$.extend`), [event delegation](https://learn.jquery.com/events/event-delegation/), [`jQuery.ajax`](https://api.jquery.com/jQuery.ajax/), [`jQuery.getJSON`](https://api.jquery.com/jQuery.getJSON/), [`jQuery.Deferred`](https://api.jquery.com/jQuery.Deferred/) and [`jQuery.fn.extend`](https://api.jquery.com/jQuery.fn.extend/). Version from npm (`jquery` 3.7.1), 2026-12-06.

- `$.fn.stepper = function` is a method of `jQuery.fn`; `$(...).stepper(...)` is an `ambiguous` call by receiver to it.
- A delegated handler (`.on('change', 'input.qty', onQuantityChange)`) and a `.then(normalizeCart)` callback are resolved `references` rows.
- `bindCart`, `onQuantityChange` and `renderItems` resolve their calls to the service and format modules.
- Limitation: a method added with `$.fn.extend({ highlight() {} })` is a plain function, and `$input.highlight()` is unresolved.
- Negative cases: `$(...)`, `.closest`, `.done`, `.fail` and `$.Deferred` are unresolved (jQuery objects, not project code).
- No dead-code candidates under `src/`; no circular dependencies.

### Handlebars 4.7.10 (advanced)

Sources: [Handlebars guide](https://handlebarsjs.com/guide/) ([block helpers](https://handlebarsjs.com/guide/block-helpers.html), [partials](https://handlebarsjs.com/guide/partials.html)) and [API reference](https://handlebarsjs.com/api-reference/). Version from npm (`handlebars` 4.7.10), 2026-12-06.

- `createEngine` calls `formatMoney`/`sumLines` inside a helper lambda, `makeLink` and the local `read` (resolved); the block helper `ifOverdue` calls `isOverdue` (resolved).
- Negative cases: `Handlebars.create`, `registerHelper`, `registerPartial`, `compile`, `precompile`, `options.fn`/`options.inverse`, `Utils.escapeExpression` and the compiled template call are unresolved.
- Limitations: a helper registered by value (`ifOverdue`) only has its `imports` row; helper and partial names in `.hbs` templates are not linked.
- No dead-code candidates under `src/`; no circular dependencies.

### EJS 7.0.2 (advanced)

Sources: [EJS documentation](https://ejs.co/#docs) (options, includes, custom delimiters, caching, custom file loader) and the Express [template engine guide](https://expressjs.com/en/guide/using-template-engines.html). Versions from npm (`ejs` 7.0.2, `express` 5.3.0), 2026-12-06.

- Route handlers call `listOrders`, `findOrder`, `receiptHtml` and the compiled `ordersCsv` (resolved); `receiptHtml` calls `orderTotal` (resolved).
- A local `escape` option (`escapeCsv`) and a local `ejs.fileLoader` (`loadTemplate`) are resolved `references` rows.
- Negative cases: `ejs.renderFile`, `ejs.compile`, `res.render`, `Router` and `app.set` are unresolved.
- Limitations: imported functions used as values (`orders.map(orderTotal)`, `app.locals.formatDate`) only have `imports` rows; calls inside `.ejs` views are not indexed.
- No dead-code candidates under `src/`; no circular dependencies.

### Pug 3.0.4 (advanced)

Sources: Pug [API reference](https://pugjs.org/api/reference.html) and language docs for [inheritance](https://pugjs.org/language/inheritance.html), [includes](https://pugjs.org/language/includes.html), [mixins](https://pugjs.org/language/mixins.html), [filters](https://pugjs.org/language/filters.html), [iteration](https://pugjs.org/language/iteration.html) and [case](https://pugjs.org/language/case.html). Version from npm (`pug` 3.0.4), 2026-12-06.

- `buildSite` calls `loadReport`, `summarize`, `compileReport` and `badgeClientSource` across modules (resolved).
- A local filter (`money`) in the `filters` option object is a resolved `references` row.
- Negative cases: `pug.compileFile`, `pug.compileFileClient` and the compiled function in a local (`renderReport`) are unresolved.
- Limitation: `import { filters } from './filters.js'` is `ambiguous` between the module `filters` and the exported const; filters and mixins used in `.pug` are not linked.
- No dead-code candidates under `src/`; no circular dependencies.

### Kivy 2.3.0 (advanced)

Sources: Kivy 2.3 docs for [events and properties](https://kivy.org/doc/stable/guide/events.html), [the KV language](https://kivy.org/doc/stable/guide/lang.html), [`Clock`](https://kivy.org/doc/stable/api-kivy.clock.html) and [`ScreenManager`](https://kivy.org/doc/stable/api-kivy.uix.screenmanager.html). Version from PyPI (`kivy` 2.3.0), 2026-12-06.

- `build` creates `Stopwatch`, `TimerScreen` and `HistoryScreen` across modules (resolved); handlers reach `format_seconds` and `LapLog.record`.
- `Clock.schedule_interval(self._tick, ...)` and `bind(elapsed=self._show, on_lap=self._record)` are resolved `references` rows.
- Negative cases: `schedule_interval`, `dispatch`, `bind`, `add_widget` are unresolved; `EventDispatcher`, `Screen`, `App` are unresolved bases.
- Limitations: `dispatch("on_lap")`, the `on_running` property handler and KV-string calls (`root.stopwatch.toggle()`) are not linked.
- No dead-code candidates under `stopwatch/`; no circular dependencies.

### CustomTkinter 5.2.2 (advanced)

Sources: [CustomTkinter documentation](https://customtkinter.tomschimansky.com/documentation/) (`CTk`, `CTkFrame`, `CTkScrollableFrame`, `CTkToplevel`, `CTkEntry`, `CTkTextbox`, `CTkOptionMenu`, `CTkSegmentedButton`, appearance mode and themes). Version from PyPI (`customtkinter` 5.2.2), 2026-12-06.

- The window builds `NoteList`, `Editor` and `ConfirmDialog` across modules (resolved); handlers reach `NoteStore` and `Editor` methods, also inside `lambda` commands.
- Methods given as `command=`, `on_pick=`, `trace_add(...)` and `bind(...)` values are resolved `references` rows.
- Negative cases: widget constructors, `StringVar`, `trace_add`, `set_appearance_mode`, `mainloop` are unresolved; `command=ctk.set_appearance_mode` records no project row; CustomTkinter bases are unresolved.
- Limitation: a callback received as a parameter (`on_confirm()`) is unresolved.
- No dead-code candidates under `notes/`.

### Dear PyGui 2.0.0 (advanced)

Sources: [Dear PyGui documentation](https://dearpygui.readthedocs.io/en/latest/) (item callbacks, item handlers and registries, plots, themes, render loop). Version from PyPI (`dearpygui` 2.0.0), 2026-12-06.

- `run` calls `build_window`, `SampleBuffer` and `refresh` across modules; `refresh` calls `moving_average` and `over_threshold` (resolved).
- `callback=` values are resolved `references` rows for a local function (`toggle_pause`) and imported ones (`on_threshold`, `on_clear`).
- Negative cases: context managers, `add_*` constructors, `set_value` and render-loop functions are unresolved.
- Limitations: `state["buffer"].push(...)` keeps its only candidate as `ambiguous,receiver`; item tags link nothing.
- No dead-code candidates under `monitor/`; no circular dependencies.

### Boto3 1.35.0 (advanced)

Sources: Boto3 1.35.0 guides for [sessions](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/session.html), [configuration](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/configuration.html), [paginators](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/paginators.html), [error handling](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/error-handling.html), [S3 uploads](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/s3-uploading-files.html), [presigned URLs](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/s3-presigned-urls.html) and [DynamoDB](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/dynamodb.html). Version from PyPI (`boto3` 1.35.0), 2026-12-06.

- `sync_folder` builds `ObjectArchive` and `Catalog` and their method calls resolve; error, progress and config helpers resolve across modules; the imported `RETRY_CONFIG` is a resolved `references` row.
- Negative cases: `client`, `resource`, `Table`, `create_bucket`, `get_waiter`, `get_paginator`/`paginate`, `upload_file`, `query`, `Key`/`Attr` and `ClientError` are unresolved.
- Limitation: `Config=MULTIPART`, a same-module constant, records no reference.
- No dead-code candidates under `archive/`.

### urllib3 2.2.3 (advanced)

Sources: urllib3 2.2.3 [user guide](https://urllib3.readthedocs.io/en/2.2.3/user-guide.html) and API reference for [`Retry`](https://urllib3.readthedocs.io/en/2.2.3/reference/urllib3.util.html#urllib3.util.Retry) and [`PoolManager`](https://urllib3.readthedocs.io/en/2.2.3/reference/urllib3.poolmanager.html). Version from PyPI (`urllib3` 2.2.3), 2026-12-06.

- `all_items` calls `_get_json`, `items_of` and `next_cursor` (resolved); `default_retries` builds the project's `LoggingRetry`; the imported `TIMEOUT` is a resolved `references` row.
- Negative cases: `PoolManager`, `make_headers`, `request`, `json`, `stream`, `release_conn`, `MaxRetryError` are unresolved; `Retry` is an unresolved base.
- `super().increment(...)` in the `Retry` subclass is not pinned: it depends on the `super()` receiver rule.
- No dead-code candidates under `feeds/`.

### cryptography 44.0.0 (advanced)

Sources: cryptography 44.0.0 docs for [Fernet and MultiFernet](https://cryptography.io/en/44.0.0/fernet/), [Scrypt](https://cryptography.io/en/44.0.0/hazmat/primitives/key-derivation-functions/#scrypt), [Ed25519](https://cryptography.io/en/44.0.0/hazmat/primitives/asymmetric/ed25519/) and [key serialization](https://cryptography.io/en/44.0.0/hazmat/primitives/asymmetric/serialization/). Version from PyPI (`cryptography` 44.0.0), 2026-12-06.

- `Vault` calls `new_salt`, `derive_key`, `keyring`, `Signer`, `pack`, `b64`, `unpack`, `unb64` and `verify` across modules (resolved).
- Negative cases: `Scrypt`, `Fernet`/`MultiFernet`, `encrypt`/`decrypt`, `load_pem_public_key`, `public_bytes`, `InvalidToken`, `InvalidSignature` are unresolved; `public_key.verify(...)` never links to the project's `verify`.
- Limitation: `self.fernet.rotate(...)` is `resolved,name` to `Vault.rotate` and `self.private_key.sign(...)` to `Signer.sign` (name evidence, not proof).
- No dead-code candidates under `vault/`; no circular dependencies.

### cffi 1.17.1 (advanced)

Sources: cffi 1.17.1 docs for [the main modes of usage](https://cffi.readthedocs.io/en/v1.17.1/overview.html), [extern "Python"](https://cffi.readthedocs.io/en/v1.17.1/using.html#extern-python-new-style-callbacks) and the [ffi/lib reference](https://cffi.readthedocs.io/en/v1.17.1/ref.html). Version from PyPI (`cffi` 1.17.1), 2026-12-06.

- `@ffi.def_extern()` callbacks call `three_way`, `descending` and `as_int` (resolved).
- Negative cases: `ffi.new`, `ffi.cast`, `ffi.sizeof`, `ffi.string`, `lib.qsort`, `C.getenv`/`C.strlen`, `ffibuilder.compile` and the import from the generated `native._sorter` are unresolved.
- Limitation: nothing in the source references the callbacks (`lib.compare_ints` is an attribute), so `find_dead_code` lists them as possible cffi entry points.

### packaging 24.2 (advanced)

Sources: packaging 24.2 docs for [versions](https://packaging.pypa.io/en/24.2/version.html), [specifiers](https://packaging.pypa.io/en/24.2/specifiers.html), [requirements](https://packaging.pypa.io/en/24.2/requirements.html), [markers](https://packaging.pypa.io/en/24.2/markers.html) and [utilities](https://packaging.pypa.io/en/24.2/utils.html). Version from PyPI (`packaging` 24.2), 2026-12-06.

- `check` calls `parse_requirements`, `parse_pins`, `pins_from_wheels`, `verdict`, `status_line` and `summary` across modules (resolved).
- Negative cases: `Requirement`, `marker.evaluate`, `default_environment`, `canonicalize_name`, `Version`, `parse_wheel_filename`, `SpecifierSet`, `InvalidVersion` are unresolved.
- Limitation: `from lockcheck.check import check` (a function named like its module) gives an `ambiguous` import row with two candidates; the call resolves to the function.
- No dead-code candidates under `lockcheck/`.

### typing_extensions 4.12.2 (advanced)

Sources: [typing_extensions documentation](https://typing-extensions.readthedocs.io/en/latest/) for 4.12 (`TypedDict`, `ReadOnly`, `Protocol`, `runtime_checkable`, `Self`, `override`, `deprecated`, `TypeIs`, `assert_never`, `ParamSpec`, `TypeAlias`). Version from PyPI (`typing_extensions` 4.12.2), 2026-12-06.

- `TypedDict` and `Protocol` annotations and the `@logged` decorator are resolved `references` rows; `@override describe` has an `overrides` row to `BaseHandler.describe`.
- `handler.handle(...)` on the protocol is `ambiguous,receiver` with three candidates.
- Negative cases: `assert_never` and `ParamSpec` are unresolved; `TypedDict` and `Protocol` are unresolved bases.
- Limitations: `Self` returns are not followed (`renamed(...).describe()` keeps two candidates); structural `Protocol` matches get no hierarchy row.
- No dead-code candidates under `events/`.

### idna 3.10 (advanced)

Sources: [idna 3.10 documentation on PyPI](https://pypi.org/project/idna/3.10/) (usage, codec module, UTS 46 mapping, transitional processing, exceptions). Version from PyPI (`idna` 3.10), 2026-12-06.

- Normalizing calls `split_host`, `to_ascii`, `to_unicode` and `join_host` across modules (resolved); `HostError` caught in another module is a resolved `references` row.
- Negative cases: `idna.encode`, `idna.decode`, `alabel`, `ulabel` and the `idna.codec` import are unresolved.
- Limitation: `except idna.IDNAError` (dotted) records no row; the `"idna2008"` codec name links nothing.
- No dead-code candidates under `hosts/`.

### certifi 2024.8.30 (advanced)

Sources: [certifi documentation on PyPI](https://pypi.org/project/certifi/2024.8.30/) (`where()`, `contents()`) and the Python [`ssl` docs](https://docs.python.org/3/library/ssl.html#ssl.create_default_context). Version from PyPI (`certifi` 2024.8.30), 2026-12-06.

- The probes call `make_context`, which calls `bundle_path` and `pick_cafile`; `bundle_info` calls `bundle_size` and `count_certificates` (resolved).
- Negative cases: `where()` and `contents()`, from-imported or through `certifi.`, are unresolved.
- Limitations: standard-library TLS calls are unresolved, not external; nothing links the `cafile=` value to certifi's bundle (no data flow).
- No dead-code candidates under `tlscheck/`; no circular dependencies.

### charset-normalizer 3.4.0 (advanced)

Sources: charset-normalizer 3.4.0 docs for [basic usage](https://charset-normalizer.readthedocs.io/en/3.4.0/user/getstarted.html), [advanced search](https://charset-normalizer.readthedocs.io/en/3.4.0/user/advanced_search.html) and the [API reference](https://charset-normalizer.readthedocs.io/en/3.4.0/api.html). Version from PyPI (`charset-normalizer` 3.4.0), 2026-12-06.

- `convert_file` calls `guess_file`, `target_name` and `describe`; `best_guess` calls `acceptable` (resolved); `UndecodableError` caught in another module is a resolved `references` row.
- Negative cases: `from_bytes`, `from_path`, `is_binary`, `best()` and `output()` are unresolved.
- Limitation: match attributes (`encoding`, `chaos`, `coherence`) are reads and record no row.
- No dead-code candidates under `decoder/`; no circular dependencies.

## Project hierarchy expansion

- React: added Vite entry, app, components, pages, hook, service, styles and assets. `ProductCard` rendering resolves across files.
- Vue: added Vite entry, app, components, views, router, store, service and assets. `ProductCard` rendering resolves across files.
- Angular: bootstrapping, root and products components, template, stylesheet, service and model.
- Astro: pages, layout, components, service, styles and public asset.
- Next.js: App Router layout, page and API route, component, data module and public asset.
- jQuery: HTML entry, plugin, application module, product service, data, rendering and styles.
- Lodash: HTML entry, application module, product service, data, rendering and styles.
- Underscore: HTML entry, application module, product service, data, rendering and styles.
- GSAP: HTML entry, animation modules, page lifecycle, product service, data, rendering and styles.
- Modernizr: HTML entry, feature module, product service, data, rendering and styles.
- Django: management entry, project settings and routes, ASGI/WSGI, products app, model, view, admin, routes, tests, migrations, templates and static assets.
- Flask: application factory, WSGI entry, blueprint, product model and service, templates, static assets and tests.
- cffi: callback module, interop declarations, configuration, entry and configuration test.
- boto3: storage package, settings, service, entry and configuration test.
- packaging: versions package, settings, service, entry and configuration test.
- typing-extensions: catalog package, settings, service, entry and configuration test.
- certifi: certificates package, settings, service, entry and configuration test.
- idna: domains package, settings, service, entry and configuration test.
- urllib3: transport package, settings, service, entry and configuration test.
- charset-normalizer: encoding package, settings, service, entry and configuration test.
- requests: HTTP client package, settings, service, entry and configuration test.
- cryptography: security package, settings, service, entry and configuration test.
- PySide6: desktop settings, service, entry, counter window, signal/slot connection and test.
- CustomTkinter: desktop settings, service, entry, counter window, callback and test.
- Kivy: mobile settings, service, entry, counter screen, event binding and test.
- Pygame: game settings, service, entry, scene and test.
- Dear PyGui: interface settings, service, entry, layout and test.

Each expanded example was reindexed and checked for one library-specific query plus an import edge between its project files. These are indexing fixtures; they do not prove that the applications run with installed dependencies or that every library relationship is captured.

## Per-project indexing tests

Each of the 10 JavaScript/TypeScript examples and 17 Python examples now has its own runnable integration test with library-specific query and import expectations. All 27 passed against the locally built MCT CLI. These tests cover representative indexing behavior, not the full runtime behavior of the libraries.

## Final verification

- All 27 examples passed `check.py` after expansion. Each local indexing test also passed.
- The 10 JavaScript/TypeScript examples passed 25 Node tests, including their indexing tests. Lodash and Underscore were installed for their runtime tests.
- All 17 Python example unittest discovery suites passed with Python 3.11; Django also passed three tests using its own test runner.
- GUI rendering, browser rendering and complete framework builds were not exercised. Network operations in application tests use mocks.
