# Storefront indexing audit

[JavaScript/TypeScript](#javascripttypescript) · [Python](#python) · [PHP](#php) · [Java](#java) · [C#](#c) · [Kotlin](#kotlin) · [Rust](#rust) · [MCT tool coverage](#mct-tool-coverage) · [Probe replay appendix](#probe-replay-appendix)

**✅ Indexed** means the named query produced the artifact. **❌ Not indexed** means a relevant source-backed probe was run and the requested artifact was absent. **🟡 Partial** means the results are mixed, or the query captured a weaker artifact such as an unresolved reference or module-only link. **⚪ Unverified** means a conclusive probe is missing. **`-` Not applicable** means the construct is absent at the stated scope.

## JavaScript/TypeScript

| Feature | [Angular](#angular) | [Astro](#astro) | [Express](#express) | [Next.js](#nextjs) | [Nuxt](#nuxt) | [React](#react) | [Svelte](#svelte) | [Vue](#vue) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Module globals and constants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Function locals | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Named user functions | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ | 🟡 | ✅ |
| Classes | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Methods | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| Class and model fields | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Lambda and arrow symbols | ⚪ | 🟡 | ❌ | ❌ | 🟡 | ❌ | ❌ | ❌ |
| Inline callback attribution | ⚪ | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 |
| Parameter names in signatures | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Structured parameter names | ⚪ | 🟡 | ✅ | 🟡 | ✅ | 🟡 | 🟡 | ✅ |
| Parameter types in signatures | ✅ | 🟡 | - | ✅ | ✅ | ✅ | - | ✅ |
| Structured parameter types | ⚪ | 🟡 | - | 🟡 | ✅ | 🟡 | 🟡 | ✅ |
| Parameter defaults | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Annotated returns in signatures | ✅ | ✅ | - | ✅ | ✅ | ✅ | - | ✅ |
| Structured annotated returns | ⚪ | 🟡 | - | ✅ | ✅ | ✅ | - | ✅ |
| Structured JSDoc returns | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | ✅ | ⚪ |
| Inferred return types | ⚪ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| User calls resolved to definitions | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Library calls resolved to definitions | ⚪ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Internal static imports | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| External import references | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| Lazy import targets | ❌ | ⚪ | ⚪ | ⚪ | ⚪ | ✅ | - | ✅ |
| Named export to definition | ⚪ | ✅ | ✅ | ✅ | ⚪ | ✅ | ✅ | ⚪ |
| Default export to definition | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | 🟡 | ❌ | ⚪ |
| Named re-export binding | ⚪ | 🟡 | ✅ | ⚪ | ⚪ | 🟡 | ✅ | ⚪ |
| Wildcard `export *` binding | ⚪ | - | 🟡 | - | - | 🟡 | ✅ | ⚪ |
| Decorator-driven relations | 🟡 | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | - | ⚪ |
| Angular injection relation | ❌ | - | - | - | - | - | - | - |
| Route declarations and handlers | 🟡 | ✅ | 🟡 | ✅ | ✅ | 🟡 | 🟡 | 🟡 |
| Literal URL or endpoint resolution | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Nested router or URLconf resolution | ⚪ | - | ✅ | - | - | 🟡 | - | ⚪ |
| Template or component discovery | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Template or component symbols | 🟡 | ✅ | ❌ | ✅ | ✅ | ✅ | ❌ | ✅ |
| Component render to definition | ⚪ | 🟡 | - | ✅ | 🟡 | ✅ | ❌ | 🟡 |
| Server render to template file | - | - | ❌ | - | - | - | - | - |
| Angular `templateUrl` edge | ✅ | - | - | - | - | - | - | - |
| Template expression bindings | ❌ | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | ❌ | ⚪ |
| Template include links | - | - | ❌ | - | - | - | - | - |
| File conventions and discovery | 🟡 | ✅ | 🟡 | ✅ | ✅ | ✅ | 🟡 | ✅ |
| JSX and TSX source | - | - | - | ✅ | - | ✅ | - | - |
| Vue SFC script and template | - | - | - | - | ✅ | - | - | ✅ |
| Astro pages and frontmatter | - | ✅ | - | - | - | - | - | - |
| SvelteKit page and handler files | - | - | - | - | - | - | 🟡 | - |
| Next.js App Router layouts and handlers | - | - | - | ✅ | - | - | - | - |
| Nuxt pages and `server/api` | - | - | - | - | ✅ | - | - | - |
| Express EJS view symbols | - | - | ❌ | - | - | - | - | - |
| jQuery plugin method (`jQuery.fn`) | - | - | ✅ | - | - | - | - | - |
| jQuery plugin call linked to its method | - | - | 🟡 | - | - | - | - | - |
| jQuery AJAX call (`$.getJSON` with a template path) joined to an Express route handler | - | - | ✅ | - | - | - | - | - |
| Axios call (`axios.get` with a template path) joined to an Express route handler | - | - | ✅ | - | - | - | - | - |
| Axios method (`axios.get`) linked to a definition | - | - | ❌ | - | - | - | - | - |
| `XMLHttpRequest` call (`xhr.open("GET", "/health")`) joined to an Express route handler | - | - | ✅ | - | - | - | - | - |
| jQuery HTTP forms (`$.get`, `jQuery.get`, `$.getJSON` with a template path, `$.ajax` with `method` or `type`) joined to Express handlers in a synthetic test fixture, not in the storefront | - | - | ✅ | - | - | - | - | - |
| Valid jQuery calls the walker does not read (`$.ajax(url, settings)`, `$.get({ url })`) in the same fixture | - | - | ❌ | - | - | - | - | - |
| `XMLHttpRequest` methods (`open`, `send`) linked to a definition | - | - | ❌ | - | - | - | - | - |
| Lodash namespace call (`_.map`) classified `external` | - | - | ✅ | - | - | - | - | - |
| Lodash namespace call linked to a project definition | - | - | - | - | - | - | - | - |
| `_.map` from `lodash-es` (default, namespace or aliased import) in a resolver fixture classified `external` (Item 95) | - | - | ✅ | - | - | - | - | - |
| Named and per-method `lodash-es` imports (`map()`) in the same fixture classified `external` (Item 95; also with indexed local copies, Item 99) | - | - | ❌ | - | - | - | - | - |
| Project module named `lodash.js` or `lodash-es.js`: its `_.map` wrongly classified `external` (Item 95, target excluded; confirmed indexed, Item 99) | - | - | ❌ | - | - | - | - | - |
| `_.map` on an indexed project `helpers.js` linked to its definition; observed `ambiguous` (Item 99) | - | - | ❌ | - | - | - | - | - |
| npm `import { map } from "lodash-es"` kept off an indexed project `lodash-es.js` (Item 99) | - | - | ❌ | - | - | - | - | - |
| Underscore namespace call (`_.reduce`) classified `external` | ✅ | - | - | - | - | - | - | - |
| Underscore namespace call linked to a project definition | - | - | - | - | - | - | - | - |
| Underscore default, namespace, `default`-specifier, dynamic-import or `require` alias (`U.map`) in a resolver fixture classified `external` (Item 96) | ✅ | - | - | - | - | - | - | - |
| TypeScript `import U = require("underscore")` alias in the same fixture classified `external`; observed a false project link (Item 96) | ❌ | - | - | - | - | - | - | - |
| Aliased Underscore function (`map as collect`) in the same fixture classified `external` (Item 96) | ❌ | - | - | - | - | - | - | - |
| `U.map` on an indexed project `helpers.js` with an arrow-property `map` linked to that file; observed a false `List.map` link (Item 103) | ❌ | - | - | - | - | - | - | - |
| The same call with the helper's `map` as a method shorthand linked to that file; observed `ambiguous` (Item 103 control) | ❌ | - | - | - | - | - | - | - |
| GSAP namespace call (`gsap.from`) classified `external` | - | - | - | - | - | - | ✅ | - |
| GSAP namespace call linked to a project definition | - | - | - | - | - | - | - | - |
| GSAP 2 alias member calls (`TweenMax.to`, `TweenLite.to`, `TimelineLite.exportRoot`) in a test control classified `external` (Item 94) | - | - | - | - | - | - | ✅ | - |
| GSAP 2 alias member call linked to a project definition (Item 94) | - | - | - | - | - | - | - | - |
| GSAP 2 alias constructors (`new TimelineMax()`, the only `TimelineMax` call form in the control, and `new TimelineLite()`) classified `external` (Item 94) | - | - | - | - | - | - | ❌ | - |
| `gsap.from` on a default import of a project `./lib/gsap.js` linked to its definition (Item 97) | - | - | - | - | - | - | ❌ | - |
| The same call on a default import of a project `./lib/helpers.js` linked to its definition, alone in the index (Item 97 control) | - | - | - | - | - | - | ✅ | - |
| npm `import gsap from "gsap"` kept off a project `gsap.js` (Item 97) | - | - | - | - | - | - | ❌ | - |
| npm `import { signal } from "@angular/core"` kept off a project `core.js` (Item 106) | ❌ | - | - | - | - | - | - | - |
| `signal` imported from a project `./core.js` linked to its definition (Item 106 control) | ✅ | - | - | - | - | - | - | - |
| npm `import { toSignal } from "@angular/core/rxjs-interop"` kept off a project `rxjs-interop.js` (Item 108) | ❌ | - | - | - | - | - | - | - |
| `toSignal` imported from a project `./rxjs-interop.js` linked to its definition (Item 108 control) | ✅ | - | - | - | - | - | - | - |
| Modernizr feature read (`Modernizr.fetch`) recorded as a reference | - | ❌ | - | - | - | - | - | - |
| Modernizr gate helper called from a `.astro` script linked to its definition | - | ✅ | - | - | - | - | - | - |
| Modernizr method calls (`addTest`, `on`, `mq`, `prefixed`) in a test control classified `external` | - | ✅ | - | - | - | - | - | - |
| Modernizr method call linked to a project definition | - | - | - | - | - | - | - | - |
| npm `import { build } from "modernizr"` kept off a project `modernizr.js` (Item 110) | - | ❌ | - | - | - | - | - | - |
| `build` imported from a project `./lib/modernizr.js` linked to its definition (Item 110 control) | - | ✅ | - | - | - | - | - | - |
| `Modernizr.build` on the npm builder's default import classified `external` (Item 110) | - | ✅ | - | - | - | - | - | - |
| `Modernizr.build` on a default import of a project `./lib/modernizr.js` linked to its definition (Item 110 control) | - | ❌ | - | - | - | - | - | - |
| Aliased npm import `build as compile` kept off a project `modernizr.js` (Item 111) | - | ❌ | - | - | - | - | - | - |
| Named import link and file edge follow the exported name rather than the local alias (Item 111) | - | ❌ | - | - | - | - | - | - |
| Aliased named call follows the exported name rather than the local alias (Item 111) | - | ✅ | - | - | - | - | - | - |
| Angular standalone component and routes | 🟡 | - | - | - | - | - | - | - |
| Convention-based entry-point hints | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | ⚪ | ❌ | ⚪ |

### JavaScript/TypeScript fixtures

| Framework | Storefront roots |
|---|---|
| Angular | [Storefront](javascript-typescript/angular/) |
| Astro | [Storefront](javascript-typescript/astro/) and [Review routes](javascript-typescript/astro-%61dvanced/) |
| Express | [Storefront](javascript-typescript/express/) and [Nested routers](javascript-typescript/express-%61dvanced/) |
| Next.js | [Storefront](javascript-typescript/nextjs/) and [Grouped routes](javascript-typescript/nextjs-%61dvanced/) |
| Nuxt | [Storefront](javascript-typescript/nuxt/) and [Product API](javascript-typescript/nuxt-%61dvanced/) |
| React | [Storefront](javascript-typescript/react/) and [Data router](javascript-typescript/react-%61dvanced/) |
| Svelte | [Storefront](javascript-typescript/svelte/) and [Store and endpoints](javascript-typescript/svelte-%61dvanced/) |
| Vue | [Storefront](javascript-typescript/vue/) and [Cart composable](javascript-typescript/vue-%61dvanced/) |

### JavaScript/TypeScript evidence

#### Angular

| Snapshot and source | Command | Observed output |
|---|---|---|
| Provisional `shared/money.js:2,4`, `src/app/utils/catalog.ts:3–4`, `src/app/core/cart.service.ts:43` | `find_symbol currency`, `term`, `filterProducts`, `slug` | Top-level constant versus parameter variable, local `term`, typed `filterProducts` signature and untyped child `slug` row. `angular-provisional/queries` · `angular-provisional/more` |
| Final `src/app/core/cart.service.ts:25,27,43–49` | `find_symbol summary`, `add`; `find_calls add`; scoped `find_references message`, `ApiService` | Field row prints `readonly summary`. Method prints `async add(slug: string, quantity = 1): Promise<string>`. `load` resolves, `request` is marked ambiguous, and the returned `message` has no scoped reference. `ApiService` resolves at its import but has no DI reference at line 25. `angular-final/summary` · `angular-final/add` · `angular-final/add-calls` · `angular-final/return-expr` · `angular-final/di` |
| Final `src/app/app.routes.ts:3–5,13–20`, `src/app/core/cart.service.ts:44–46`, `src/app/shared/header.component.ts:14` and `src/app/shared/header.component.html:17,26–27` | `find_symbol routes`; depth-one `get_dependency_graph` on routes and header; `find_references /cart`, `routerLink`, `menuOpen` | Direct routes graph links guards and catalog. Lazy cart edge absent. No `/cart` ref. Header links its HTML via `templateUrl`. The two binding queries return zero. `angular-final/route-graph` · `angular-final/cart-url` · `angular-final/header` · `angular-final/router-link` · `angular-final/binding` |
| Final `src/app/core/action.ts:14–25,81–93`, `src/app/pages/cart.component.ts:39–49`, `src/app/pages/checkout.component.ts:134–137` | `list_symbols action.ts`; `find_symbol change`; scoped `find_references load` | Fields `pending` and `singleFlight` and function `reload` indexed. `change` is a field. Checkout's load call at line 136 has two receiver candidates. `angular-final/action` · `angular-final/cart-change` · `angular-final/checkout-load` |
| Final `src/app/pages/cart.component.html:90`, `admin.component.html:139,146`, `catalog.component.html:125`, `order-detail.component.html:68` | `init --no-obsidian`; template-scoped `list_symbols` | Cart and admin HTML have module and element rows, including coupon and restock inputs. Catalog and order-detail raise syntax errors and give zero symbols. Their deeper template links are unverified. `angular-final/cart-template` · `angular-final/admin-template` · `angular-final/init` |

#### Astro

| Source | Command | Observed output |
|---|---|---|
| `src/lib/money.ts:1–2` and, in the review routes fixture, `src/pages/api/reviews/[id].json.ts:6` | `details … formatPrice`; `find_symbol GET`; `details … GET` | `formatPrice` has syntax types, default `"EUR"` and return `string`. The `satisfies APIRoute` handler prints `const GET` with unknown parameters and a null return. `astro/default.metadata` · `astro-reviews/satisfies.signature` · `astro-reviews/satisfies.metadata` |
| `src/pages/index.astro:4,38` → `src/components/ProductCard.astro:1` | `find_references ProductCard` | Frontmatter import and template render resolve. `astro/render.ref` |

#### Express

| Source | Command | Observed output |
|---|---|---|
| Nested routers fixture `src/http/routes/products.js:27` → `src/http/routes/reviews.js:4` | `find_path productsRouter → reviewsRouter` | One resolved hop to the nested router. `express-nested-routers/router.path` |
| `src/controllers/products.js:34,48` and `views/products/index.ejs:66,83` | `find_calls indexProducts`; `find_files views/products`; `list_symbols` for index EJS | `render` unresolved. Catalogue lists unregistered `.ejs` and the template yields no symbols. `express/controller.calls` · `express/ejs.files` · `express/ejs.symbols` |

#### Next.js

| Source | Command | Observed output |
|---|---|---|
| `app/page.tsx:46,48,64` and `app/products/page.tsx` | `find_references ProductCard`; `find_path HomePage → ProductsPage` | ProductCard render resolves to `components/ProductCard.tsx:6`. No path to `ProductsPage` within six hops. `nextjs/render.ref` · `nextjs/route.path` |
| Grouped routes fixture `app/api/products/[slug]/route.ts:3–6` | `details … GET`; `find_calls GET` | Structured destructured parameter type present, name and return null. The endpoint call to `findProduct` resolves. `nextjs-grouped-routes/handler.metadata` · `nextjs-grouped-routes/endpoint.calls` |

#### Nuxt

| Source | Command | Observed output |
|---|---|---|
| `app/pages/index.vue:2–4` → `server/api/products.get.ts:1` | `find_references /api/products`; `find_path index → products.get` | No URL reference or confirmed or possible six-hop path. `nuxt/endpoint.url.ref` · `nuxt/endpoint.path` |
| Product API fixture `app/pages/index.vue:8` and `server/api/products/index.get.ts:1` | `find_references ProductCard`; `find_references listProducts` | Auto-component render unresolved. Endpoint call resolves by name to `server/utils/db.ts:7`. `nuxt-product-api/render.ref` · `nuxt-product-api/endpoint.service.ref` |

#### React

| Source | Command | Observed output |
|---|---|---|
| `server/db.ts:219–220` | `find_symbol openDatabase`; `details … server/db.ts 219 openDatabase` | Signature contains the default. Metadata has `path`, default `":memory:"`, null parameter type and return `Database` from syntax. `react/default.signature` · `react/default.metadata` |
| `src/App.jsx:30–31` → `src/pages/ProductDetail.tsx:11` | `find_path App → ProductDetail`; `find_references products/:slug` | One resolved reference hop to the rendered component. Zero references for the route string. `react/route.path` · `react/route.url.ref` |

#### Svelte

| Source | Command | Observed output |
|---|---|---|
| `src/lib/server/db.js:250–252` | `details … src/lib/server/db.js 252 transaction` | `db: Database`, `work: () => T` and return `T` all have `doc` provenance. `svelte/doc.metadata` |
| `src/routes/+page.svelte:3,13,91,106` and `src/routes/+page.server.js:17` | `find_files src/routes/+page.svelte`; `list_symbols` on that SFC; `find_calls load` | SFC catalogued as `unregistered extension .svelte` with no symbols. Server-side call resolves to `src/lib/server/products.js:11`. `svelte/sfc.file` · `svelte/symbols.src_routes_+page.svelte` · `svelte/page.load.calls` |

#### Vue

| Source | Command | Observed output |
|---|---|---|
| Cart composable fixture `src/state/cart.ts:11,21` | `find_symbol add`; `details … src/state/cart.ts 11 add` | `add` is a function row. Metadata has `product: Product` and `quantity` default `1`. The composable has an explicit `Cart` return. `vue-cart-composable/cart.add.signature` · `vue-cart-composable/cart.add.metadata` · `vue-cart-composable/composable.metadata` |
| Cart composable fixture `src/views/ProductView.vue:3,20` → `src/components/QuantityInput.vue:1` | `find_references QuantityInput` | Import and render both resolve to the SFC. `vue-cart-composable/render.ref` |

### JavaScript/TypeScript export checks

The documentation pass added export probes in fresh copies of the frozen fixtures. All inputs are real storefront source. A barrel's module dependency and the resolution of symbols imported through it are separate observations.

| Fixture and source | Probe | Observed result |
|---|---|---|
| Astro `src/lib/store.ts:35`, `src/lib/money.ts:1`, `src/pages/orders/index.astro:3` | `get_dependency_graph src/lib/store.ts`, `find_references formatPrice` | Module hop and named re-export definition resolve. Consumer import through the barrel is unresolved. |
| Express `src/domain/services.js:5,11`, `src/domain/errors.js:2`, `src/controllers/checkout.js:2–3,42–43` | `get_dependency_graph src/domain/services.js`, `find_references AppError`, `find_references placeOrder` | The named re-export binding and separate direct import and call resolve to `AppError` at line 2. Wildcard module edge to `checkout.js` resolves, while the consumer's `placeOrder` import and call are unresolved. A consumer through the named re-export is unverified. |
| React `server/db.ts:219`, `server/main.ts:3,11`, `server/services.ts:2`, `server/seed.ts:9,311` | `find_references openDatabase` scoped by definition | Direct named import and call and the named barrel binding resolve to `server/db.ts:219`. The consumer's import and call through the barrel are unresolved. |
| React `src/App.jsx:19`, `src/main.jsx:5,8` | `find_references App` | The default import yields a resolved module row and an ambiguous symbol row. Render resolves to `src/App.jsx:19`. |
| React `server/services.ts:7`, `server/seed.ts:10,294` | `get_dependency_graph server/services.ts`, `find_references placeOrder` | Wildcard module dependency to `server/orders.ts` resolves. Consumer import and call are unresolved. |

For the wildcard row, `-` is fixture-level for Astro, Next.js and Nuxt. Their audited sources contain named re-exports but lack a wildcard re-export in the frozen fixture trees. The source checks matched ESM re-export statements in both fixture trees. Angular's `server/services.js:2–11` contains both forms at the final snapshot. Vue, Next.js, Nuxt and Angular named-barrel behavior and Vue and Angular wildcard behavior remain unverified. The [Svelte follow-up](#svelte-follow-up) verifies both Svelte barrel forms. Next.js and Nuxt rely on their detailed sections for source routes rather than export resolution.

### JavaScript/TypeScript TOON output

`add-calls`

```text
2 call(s) made by this function:
relations[2]{path,line,column,language,from,kind,to,depth,resolution,evidence,candidates,targets}:
  src/app/core/cart.service.ts,44,40,javascript_typescript,add,calls,request,1,ambiguous,receiver,1,src/app/core/api.service.ts:62 in ApiService
  src/app/core/cart.service.ts,48,16,javascript_typescript,add,calls,load,1,resolved,declared,1,L34 in CartService
```

`header`

```text
dependency graph of `src/app/shared/header.component.ts`
nodes[4]{path,depth}:
  src/app/shared/header.component.ts,0
  src/app/core/cart.service.ts,1
  src/app/core/session.service.ts,1
  src/app/shared/header.component.html,1
…
```

`astro-reviews.satisfies.metadata`

```text
parameters_known: false
return_type: null
return_source: null
parameters[0]{name,type,type_source,default,kind}:
```

`express-nested-routers.router.path`

```text
Confirmed path from `productsRouter` to `reviewsRouter`: 1 hop(s).
path[1]{hop,from,path,line,to,target,resolution,candidates}:
  1,productsRouter,src/http/routes/products.js,27,reviewsRouter,src/http/routes/reviews.js:4,resolved,1
```

`nextjs-grouped-routes.endpoint.calls`

```text
3 call(s) made by this function:
relations[3]{path,line,column,language,from,kind,to,depth,resolution,evidence,candidates,targets}:
  app/api/products/[slug]/route.ts,4,25,javascript_typescript,GET,calls,findProduct,1,resolved,declared,1,lib/db.ts:16
  app/api/products/[slug]/route.ts,5,33,javascript_typescript,GET,calls,json,1,unresolved,,0,
  app/api/products/[slug]/route.ts,6,19,javascript_typescript,GET,calls,json,1,unresolved,,0,
```

`nuxt-product-api.render.ref`

```text
1 reference(s):
relations[1]{path,line,column,language,from,kind,to,depth,resolution,evidence,candidates,targets}:
  app/pages/index.vue,8,6,javascript_typescript,index,renders,ProductCard,1,unresolved,,0,
```

`react.default.metadata`

```text
parameters_known: true
return_type: "Database"
return_source: "syntax"
parameters[1]{name,type,type_source,default,kind}:
  "path",null,null,"\":memory:\"",positional
```

`svelte.sfc.file`

```text
filters: path=src/routes/+page.svelte
total: 1
offset: 0
returned: 1
next_offset: none
files[1]{path,category,format,bytes,note}:
…
```

`vue-cart-composable.cart.add.metadata`

```text
parameters_known: true
return_type: null
return_source: null
parameters[2]{name,type,type_source,default,kind}:
  "product","Product","syntax",null,positional
  "quantity",null,null,"1",positional
```

### JavaScript/TypeScript framework detail

<details>
<summary>JS/TS source and query inventory</summary>

| Framework | Module variables, locals and fields | Functions, parameters and returns |
|---|---|---|
| Astro | **Indexed.** `src/lib/payments.ts:40` `gateway` is a module constant, `:19,26` `digits` and `charge` are method locals, and `:15` `charges` is a field. `src/pages/index.astro:8–10` yields its frontmatter constants. Evidence `astro/symbols.src_lib_payments.ts`, `template.symbols`. | **Indexed.** `src/lib/money.ts:1` `formatPrice(cents: number, currency: string = "EUR"): string` stores explicit types, default and `syntax` return separately from body at `:2`. `src/lib/payments.ts:18` `charge` stores three typed names and `Charge`; `:32` returns local `charge`. **Partial.** `src/pages/api/favorites.ts:8` `POST` is a function symbol with printed binding annotation `APIRoute`; structured destructured parameter name/type and return are null. In the review routes fixture, `src/pages/products/[id].astro:8` `getStaticPaths` is a function whose returned map at `:10` has no inferred return metadata or separately listed arrow. In the review routes fixture, `src/pages/api/reviews/[id].json.ts:6` `GET` uses an arrow wrapped in `satisfies APIRoute`; signature is only `const GET`, parameters unknown and return null. Evidence `astro/default.*`, `method.*`, `handler.*`, `astro-reviews/frontmatter.*`, `symbols.src_pages_products_[id].astro`, `satisfies.*`. |
| Express | **Indexed.** `src/web/http.js:2,7` module constants `COOKIE_OPTIONS` and `DAY_MS`, and `:52` local `status`. In the nested routers fixture, `src/domain/products/repository.js:2–3,14` private fields `#rows` and `#nextId` and local `row`. Evidence `express/symbols.src_web_http.js`, `express-nested-routers/scope.field`, `symbols.src_domain_products_repository.js`. | **Indexed.** `src/web/http.js:24` `safeNext(value, fallback = "/")` stores the names/default and null type/return; `:25–30` returns a ternary. In the nested routers fixture, `src/domain/products/repository.js:13` `insert(fields)` stores the name and null return despite returning `row` at `:16`. **Not indexed.** In the nested routers fixture, the nested named function `validate` at `src/http/middleware/validate.js:5` only matches the file module at `:1` and gives null detail; inline router callbacks `src/http/routes/products.js:9,16,19,23` have calls under `productsRouter` and no standalone symbols. **Not applicable to the fixture** for these selected JS declarations' explicit type and return annotations. Evidence `express/default.*`, `express-nested-routers/method.*`, `nested.*`, `router.calls`, `callback.symbols`. |
| Next.js | **Indexed.** `lib/money.ts:1,4` distinguishes module `locale` from the same-name parameter; `lib/pricing.ts:42` `coupon` is a field and `:48–49` are method locals; `app/layout.tsx:23` has local `items`. Evidence `nextjs/scope.shadow`, `symbols.lib_pricing.ts`, `symbols.app_layout.tsx`. | **Indexed.** `lib/money.ts:4` stores typed parameter names, default `"en-IE"` and return `string`; body returns formatter result at `:5`. `lib/pricing.ts:47` `rejection` stores both typed parameter names and return `string \| null`, with real returns beginning `:50`. **Partial.** `app/layout.tsx:17` `RootLayout` and the grouped routes fixture's `app/api/products/[slug]/route.ts:3` `GET` have printed destructuring and stored parameter types with null structured destructured names. Both handlers' unannotated returned responses yield null return metadata; the storefront's `app/api/products/route.ts:4–5` includes the response and inline map callback whose calls are attributed to `GET`. Evidence `nextjs/default.*`, `method.*`, `layout.*`, `handler.*`, `endpoint.calls`, `nextjs-grouped-routes/handler.*`. |
| Nuxt | **Indexed.** `server/lib/pricing.ts:8` `SHIPPING_CENTS` is a module constant, `:94` `db` a field of `CouponValidator` distinguished from same-name parameter records, and `:101` `coupon` a local. Evidence `nuxt/symbols.server_lib_pricing.ts`, `scope.field`. | **Indexed.** `server/lib/pricing.ts:100` `find(code: string): Coupon` and `server/utils/http.ts:31` `idParam(event: H3Event, name = "id"): number` store explicit type/return and default; defaulted `name` has a null type. Named binding `text` at `shared/validation.ts:16` is a function from an assigned arrow with structured `value: unknown` and `string` return. SFC `app/pages/index.vue:12` `search` is a named function, with zero parameters and no return annotation. **Partial.** `server/utils/http.ts:6` `storeHandler<T>` stores the callback parameter type but return null despite returning `defineEventHandler`; the storefront's `server/api/products.get.ts:1` and the product API fixture's `server/api/products/index.get.ts:1` contain anonymous route callbacks with module-level calls and no standalone function. Evidence `nuxt/method.*`, `default.*`, `assigned_arrow.*`, `sfc.*`, `inferred.*`, `symbols.server_api_products.get.ts`, `nuxt-product-api/symbols.server_api_products_index.get.ts`, `handler.ref`. |
| React | **Indexed.** `server/db.ts:16` `MIGRATIONS` is a module constant, `:220` `db` a variable with parent `openDatabase`, and `server/payments.ts:9` `charges` a field of `SimulatedGateway`. Evidence `react/scope.global`, `scope.local`, `scope.field`. | **Indexed.** Printed and structured `server/db.ts:219` `openDatabase(path = ":memory:"): Database` agree on default and return annotation; structured type for `path` is null. `server/payments.ts:11` `charge` has three named typed parameters and returns annotated `string`. `src/hooks/useApi.ts:16` keeps `<T>` in the signature and the structured union parameter and `Resource<T>` return. **Partial.** `src/Counter.tsx:4` prints the typed destructuring pattern, with its object type stored and structured name and return null; JSX returned at `:13`. Inline callbacks at `:20,30` have their `onChange` calls attributed to `Counter` and unresolved, with no separate declaration in the file inventory. Evidence `react/default.*`, `method.*`, `generic.*`, `inferred.*`, `symbols.src_Counter.tsx`, `callback.ref`. |
| Svelte | **Indexed in JavaScript.** `src/lib/server/db.js:7` `DEFAULT_DB_PATH` is a constant; `:206,211` the two `db` variable rows distinguish the global from `openDatabase` by parent. In the store and endpoints fixture, `src/lib/cart.svelte.js:3,7,8` has constant `KEY` and rune-backed `items` / `total` class fields. Evidence `svelte/symbols.src_lib_server_db.js`, `scope.shadow`, `svelte-store-and-endpoints/symbols.src_lib_cart.svelte.js`. | **Indexed in JavaScript.** `src/lib/server/db.js:209` stores parameter `path` and default `DEFAULT_DB_PATH`; `:250–252` JSDoc on `transaction(db, work)` stores `Database`, `() => T` and return `T` with source `doc`. `src/lib/server/payments.js:9` base `charge` stores the documented return `{ reference: string }` although its body throws; `:18` override stores names and default empty string, return null despite object at `:25`. **Not indexed in the SFC.** `src/routes/+page.svelte:13` `pageHref` with return expression at `:16` and inline template callbacks have no declaration rows; `sfc.metadata` is null. Evidence `svelte/default.*`, `doc.*`, `doc_payment.*`, `method.*`, `sfc.*`, `symbols.src_routes_+page.svelte`. |
| Vue | **Indexed.** `shared/money.js:2,4` distinguishes module constant `currency` from the same-name parameter under `formatMoney`; the cart composable fixture's `src/state/cart.ts:6` lists local `lines`. **Not indexed.** The storefront constructor assignment `this.status = status` at `server/errors.js:6` has no field declaration in MCT; the parameter at `:3` is indexed. **Not applicable to the fixture.** That class uses constructor assignments and has no class-field declaration syntax. Evidence `vue/scope.shadow`, `symbols.server_errors.js`, `vue-cart-composable/cart.symbols`. | **Indexed.** `shared/money.js:4` `formatMoney(cents, currency = "EUR")` stores both names and the default; return null despite `:5` returning the result of `format`. `server/errors.js:3` `constructor` stores defaults `400` and `undefined`. In the cart composable fixture, `src/state/cart.ts:11` object method `add(product: Product, quantity = 1)` is indexed as `function`; structured type `Product` and default `1`. `:21` `useCart(): Cart` retains return `Cart` with syntax provenance. **Partial.** In the same fixture, `createCart` at `:5` returns an object at `:7` with no structured return type, and the `computed` and `reduce` arrows at `:9–10` have no standalone declaration. Evidence `vue/default.*`, `method.*`, `money.calls`, `vue-cart-composable/cart.add.*`, `cart.create.*`, `cart.symbols`, `composable.*`. |

#### Routes, imports, references and graph resolution

| Framework | Conventions exercised in source | Observed queries and links |
|---|---|---|
| Astro | Storefront `src/pages/index.astro:4,22,37–38` combines frontmatter import, literal href, and template component. File routes include `src/pages/products.astro`, `src/pages/products/[slug].astro` and `src/pages/api/favorites.ts:8` POST. The review routes fixture adds static path generation, content render and a deferred component at `src/pages/products/[id].astro:8,15,23–24` and a dynamic JSON endpoint at `src/pages/api/reviews/[id].json.ts:6`. | **Indexed.** `astro/pages.files` and `astro-reviews/pages.files` expose source files; `astro/template.imports` links store and component modules. `astro/render.ref` links the :38 render to `src/components/ProductCard.astro:1`, and `astro-reviews/reviews.render` links :24 to `src/components/Reviews.astro:1`. **Partial.** `astro-reviews/frontmatter.ref` records unresolved `astro:content` import and :15 call, and `content.render` records unresolved `<Content />` at :23. **Not indexed.** `astro/page.url.ref` and `endpoint.url.ref` give no URL edge for the tested strings. |
| Express | Storefront `src/app.js:21,37–41` EJS engine and router mounts, `src/routes/products.js:11,14–15` register `/products` and `/products/:slug`, `src/controllers/products.js:34,48` render `products/index` and `products/show`. `views/products/index.ejs:66,83` links to the product route and includes the product-card partial. In the nested routers fixture, `src/http/routes/products.js:9,15–23,27` registers param middleware, fluent handlers and a nested reviews router. | **Indexed.** `express/router.imports` resolves controller module dependency. `express-nested-routers/router.path` confirms `productsRouter` :27 to `reviewsRouter` at `src/http/routes/reviews.js:4`; `router.ref` supports the call. **Partial.** `express/get.ref` and `mount.ref` capture unresolved GET/mount calls; `controller.ref` has the import of `indexProducts` at :5 and no separate route binding at :14. `controller.calls` and `show.calls` capture unresolved `render` calls. In the nested routers fixture, `injected.ref` finds unresolved :11 `forProduct`. **Not indexed.** `ejs.files` and `partial.file` catalogue unregistered `.ejs` files; `ejs.symbols` and `ejs.show.symbols` have no symbols. `include.ref`, both view-name `*.ref` probes, and `view.path` yield no template edge; `route.url.ref` gives no route binding for `/products`. |
| Next.js | Storefront `app/layout.tsx:17`, `app/page.tsx:48,64`, `app/products/page.tsx`, `app/products/[id]/page.tsx`, `app/api/products/route.ts:3`. The grouped routes fixture includes `app/layout.tsx`, route groups `app/(shop)/` and `app/(admin)/` and a dynamic handler in `app/api/products/[slug]/route.ts:3–6`. **Not applicable to the fixture.** Both roots lack `pages/` and `src/pages/`; the sampled handler convention is App Router. | **Indexed.** `app.files` in both roots exposes the layouts, pages and handlers. `nextjs/page.imports` and `render.ref` resolve ProductCard imports and the :64 render to `components/ProductCard.tsx:6`. `nextjs-grouped-routes/endpoint.calls` resolves `findProduct` to `lib/db.ts:16`; `Response.json` calls mark `json` unresolved. **Partial.** `nextjs/link.component.ref` records the external Link import and :46 render with the :48 href as unresolved. **Not indexed.** `page.url.ref` returns no `/products` reference and `route.path` returns no route link from `HomePage` to the indexed `ProductsPage`. File convention is visible independently of these connections. |
| Nuxt | Storefront `app/app.vue:2–3` layout and page outlet, `app/pages/index.vue:2–4` `useRoute` and `useFetch("/api/products", …)`, `server/api/products.get.ts:1` handler. The product API fixture has an API fetch and auto-component in `app/pages/index.vue:2,8`, the component in `app/components/Product/Card.vue`, and handlers in `server/api/products/{index.get.ts,[id].get.ts,index.post.ts}`. | **Indexed.** `nuxt/pages.files`, `api.file` and `nuxt-product-api/api.files` expose page and API files. `nuxt-product-api/endpoint.service.ref` resolves the :1 `listProducts` call by name to `server/utils/db.ts:7`, without a source import in that handler. **Partial.** `nuxt/page.shell.ref`, `fetch.ref` and `nuxt-product-api/handler.ref` record framework renders and calls without resolved targets. `nuxt-product-api/render.ref` records unresolved `ProductCard` at :8 despite `auto.component.file` confirming the file. **Not indexed.** `endpoint.url.ref` returns no `/api/products` reference in either root and `nuxt/endpoint.path` returns no link from the index page to the server module. |
| React | Storefront `src/App.jsx:22,30–31` JSX `BrowserRouter`, route `products/:slug` and `ProductDetail` TSX element. The data router fixture uses `createBrowserRouter`, child routes, a loader and action, and a lazy admin import in `src/router.tsx:7,13–15`. | **Indexed.** `react/route.component` gives a resolved file import at :16, an ambiguous symbol import on the same line, and a resolved render at :31 to `src/pages/ProductDetail.tsx:11`; `route.path` confirms one hop. `render.path` also confirms `src/Counter.tsx:24` to `src/CounterLabel.tsx:1`. **Partial.** `react-data-router/router.imports` links the lazy admin module; `route.component` and `loader.ref` resolve imports to `src/routes/products.tsx:11` and `src/routes/product.tsx:10`, but do not show route-object-to-handler edges at :13–14. `router.ref` records calls to external router API without a local target. **Not indexed.** `route.url.ref` in both roots finds no route string reference. |
| Svelte | SvelteKit storefront `src/routes/+page.svelte:3,13,91,106,122` imports and renders `ProductCard`, calls `pageHref`, and links to `/`. Route files include the home and dynamic product pages plus companion `+page.server.js` files. In the store and endpoints fixture, `src/routes/api/products/+server.js:4–5` exports GET, which wraps an imported service in `json`. | **Indexed.** `svelte/routes.files` and `svelte-store-and-endpoints/routes.files` catalogue route files. `svelte/page.load.calls` resolves the storefront call from `src/routes/+page.server.js:17` to `src/lib/server/products.js:11`; `svelte-store-and-endpoints/endpoint.imports` and `endpoint.calls` resolve :5 `listProducts` to `src/lib/server/db.js:7`, with `json` unresolved. **Not indexed.** `svelte/sfc.file` identifies unregistered `.svelte`; `sfc.imports` reports no indexed module and `render.ref`, `sfc.calls` and `template.call.ref` do not capture the component or helper. The catalogue path alone supplies no file-route edge. The :106 template call and :122 route link are present in source. |
| Vue | Storefront `src/router/index.js:8,10,82,89` path `/products/:slug`, lazy `ProductView.vue`, `createRouter`, `beforeEach`. The cart composable fixture uses a route array, lazy `/products/:id` and an admin guard in `src/router.ts:4–13`, plus typed script setup and a template in `src/views/ProductView.vue:6,13,20,23`. | **Indexed.** `vue/router.imports` and `route.component` resolve lazy ProductView file; `router.ref` and `guard.ref` record framework calls with no local target. `vue-cart-composable/router.imports` identifies lazy view modules. `render.ref` links the template's `QuantityInput` to `src/components/QuantityInput.vue:1`; `composable.ref` links import :6 and call :13 to `src/state/cart.ts:21`. **Partial.** `lazy.render.ref` records a resolved lazy import :10 to `src/components/ReviewList.vue:1`, while the render at :23 has two candidates. **Not indexed.** Both `route.url.ref` probes yield no path string binding. |

</details>

### Angular follow-up and remaining coverage

- The final follow-up reports **25 functional tests passed**, **10 MCT indexing tests passed** on a fresh copy and a **passing production build** with four pre-existing Bootstrap selector warnings. The first indexing test attempt used a nonexistent binary path and failed before indexing. Browser checks were not repeated.
- The fixes keep simultaneous cart quantity changes, restrict single-flight to restock, guard against stale async loads, show removal errors and navigate after an order even when cart refresh fails. The final replay covers changed action, cart, admin and checkout evidence and repeats the route, header, DI and template probes listed above. Provisional-only items include global/local and utility signatures, the separate `slug` row, and the global count of `ApiService` references. Angular's dedicated structured parameter/return metadata and anonymous symbol extraction were not probed.
- Only the Svelte storefront reported `src/app.css:84` as a syntax error among the 14 JS/TS fixture indexes. The original audits document tested route conventions and the limits of each query.

### JS/TS index totals

| Framework | Storefront files / symbols | Feature fixture | Files / symbols |
|---|---:|---|---:|
| Astro | 75 / 875 | Review routes | 18 / 64 |
| Express | 65 / 995 | Nested routers | 16 / 87 |
| Next.js | 69 / 907 | Grouped routes | 18 / 80 |
| Nuxt | 107 / 1017 | Product API | 21 / 54 |
| React | 67 / 1017 | Data router | 22 / 117 |
| Svelte | 71 / 761 | Store and endpoints | 14 / 57 |
| Vue | 79 / 1024 | Cart composable | 21 / 79 |

### JavaScript/TypeScript diagnostics

- The first live JS/TS scoped status and known-symbol query returned `database coordination error: database coordination timeout: another process holds writer access`. The rest of the JS/TS audit ran in temporary roots. The Svelte storefront had a CSS syntax error at `src/app.css:84`. The `.svelte` and `.ejs` unregistered-extension results are independent of that error.
- Early argument mistakes included `get_tool_schema` needing `name`, `find_files` needing `output_format`, and query `format` accepting `text` or `toon`. Compiling the helper with Rust 1.100.1 produced `E0514` against the existing library. Rust 1.96.0 built it successfully.

## Python

| Feature | [Django](#django) | [Flask](#flask) |
| --- | --- | --- |
| Module globals and constants | ✅ | ✅ |
| Function locals | ✅ | ✅ |
| Named user functions | ✅ | ✅ |
| Classes | ✅ | ✅ |
| Methods | ✅ | ✅ |
| Class and model fields | ✅ | ✅ |
| Lambda and arrow symbols | ❌ | ❌ |
| Inline callback attribution | 🟡 | 🟡 |
| Parameter names in signatures | ✅ | ✅ |
| Structured parameter names | ⚪ | ⚪ |
| Parameter types in signatures | ✅ | ✅ |
| Structured parameter types | ⚪ | ⚪ |
| Parameter defaults | ✅ | ✅ |
| Annotated returns in signatures | ✅ | ✅ |
| Structured annotated returns | ⚪ | ⚪ |
| Inferred return types | ❌ | ❌ |
| User calls resolved to definitions | ✅ | ✅ |
| Library calls resolved to definitions | ❌ | ❌ |
| Internal static imports | ✅ | ✅ |
| External import references | ✅ | ✅ |
| Lazy import targets | ⚪ | ⚪ |
| Python `__all__` export surface | 🟡 | 🟡 |
| Decorator-driven relations | ⚪ | ❌ |
| Route declarations and handlers | 🟡 | 🟡 |
| Literal URL or endpoint resolution | ❌ | ❌ |
| Nested router or URLconf resolution | ❌ | ❌ |
| Template or component discovery | ✅ | ✅ |
| Template or component symbols | 🟡 | 🟡 |
| Server render to template file | ❌ | ❌ |
| Template expression bindings | ⚪ | ⚪ |
| Template include links | ❌ | ❌ |
| Template inheritance links | ❌ | ❌ |
| File conventions and discovery | 🟡 | 🟡 |
| Django URLconf include edge | ❌ | - |
| Flask blueprint endpoint edge | - | ❌ |
| Jinja macro import edge | - | ❌ |
| Convention-based entry-point hints | ⚪ | ⚪ |

### Python fixtures

| Framework | Storefront roots |
|---|---|
| Django | [Storefront](python/django/) |
| Flask | [Storefront](python/flask/) |

### Python evidence

#### Django

| Source | Command | Observed output |
|---|---|---|
| `products/inventory.py:34,37` | `find_symbol restock`; `find_symbol quantity` scoped to file | Printed `quantity: int`, `reference: str = "manual"` and `-> StockMovement`. The child parameter variable row has no typed metadata. Source returns `_move(...)`. `drestock` · `dquantity` |
| `products/urls.py:12,15`, `products/models.py:53`, `products/views.py:26,30–32` | `find_references product_detail`; `find_path get_absolute_url → product_detail`; `find_calls product_list`; `list_symbols` for list HTML | View argument ref resolves. Namespace reverse path missing. Service call resolves, render is unresolved, and list HTML has a module row. `dviewdr` · `droutepath` · `dviewc` · `dlist` |

#### Flask

| Source | Command | Observed output |
|---|---|---|
| `store/services/shipping.py:36,60,82` | `find_symbol advance_shipment`; `find_symbol cancel_order` | `advance_shipment` prints typed names, defaults and `-> None`. `cancel_order` prints `-> int` and the source returns `amount`. `fdefault` · `fexplicit` |
| `store/views/catalog.py:13–19`, `store/views/membership.py:23`, `store/templates/membership/plans.html:1` | `find_path home → product_list`; `find_calls plans_page`; `list_symbols` for plans HTML | No endpoint path within six hops. Render call unresolved. Plans template has a module and two element rows. `froutepath` · `fmember` · `fplans` |

### Python export checks

The documentation pass added export probes in fresh copies of the frozen fixtures. All inputs are real storefront source. The probes distinguish a package import from the visibility declaration in `__all__`.

| Fixture and source | Probe | Observed result |
|---|---|---|
| Django `orders/workflows.py:8,31`, `orders/signals.py:4,10`, `orders/cart.py:92` | `list_symbols orders/workflows.py`, `find_references merge_session_cart` | `__all__` is a variable row. The barrel import resolves to the definition. Its consumer import and call are unresolved. No export-specific record appears in the probed view. |
| Flask `store/services/__init__.py:7,12`, `app.py:6,28`, `store/services/pricing.py:11` | `list_symbols store/services/__init__.py`, `find_references format_money` | `__all__` is a variable row. The package import and app reference resolve to the definition. No export-specific record appears in the probed view. |

### Python TOON output

`drestock`

```text
1 definition(s) of `restock`:
symbols[1]{path,line,column,language,kind,name,parent,level,signature}:
  products/inventory.py,34,1,python,function,restock,,,"def restock(product: Product, quantity: int, reference: str = \"manual\") -> StockMovement"
```

`fmember`

```text
7 call(s) made by this function:
relations[7]{path,line,column,language,from,kind,to,depth,resolution,evidence,candidates,targets}:
  store/views/membership.py,17,10,python,plans_page,calls,get_db,1,resolved,declared,1,store/db.py:18
  store/views/membership.py,18,16,python,plans_page,calls,execute,1,unresolved,,0,
  store/views/membership.py,18,85,python,plans_page,calls,fetchall,1,unresolved,,0,
  store/views/membership.py,19,12,python,plans_page,calls,current_user,1,resolved,declared,1,store/web.py:13
…
```

### Python framework detail

<details>
<summary>Django and Flask source and query inventory</summary>

**Command key.** `S` = `find_symbol` with `name`, `L` = `list_symbols` with `path`, `R` = `find_references` with `symbol`, `C` = `find_calls` with `function`, `G` = `get_dependency_graph` with `module`, `X` = `find_path` with `from` and `to`. These used `call --tool <tool> --args '<args>'` with `format: toon`, and `C`, `R`, `G` used `depth: 1`. The two JSON evidence files use `call --json` with the same TOON payload inside the CLI envelope. `X` checks call reachability, optionally including references, while `G` checks file import dependency edges.

| Probe and surface | Source | Command / evidence ID | Result |
|---|---|---|---|
| Module constant, function local, class field and model class (symbols) | `products/models.py:5,28,34,61` | `S FALLBACK_IMAGE, images, stock` and `L products/models.py` / dglobals, dlocal, dfield, dmodels | **Indexed.** Constant is a top-level `variable` without parent. `images` is a `variable` under `gallery`. `stock` is a `field` under `Product`, itself a `class`. |
| Named function and method (symbols) | `products/views.py:23,43`, `products/models.py:52` | `L products/views.py`, `S get_absolute_url` / dview, dexplicit | **Indexed.** `product_list` and `product_detail` are functions, and `Product.get_absolute_url` is a method with parent `Product`. |
| Anonymous callback (symbol and call) | `orders/checkout.py:78,151` | `L orders/checkout.py`, `C place_order` / dlambda, dlambdac | **Not indexed** as a lambda symbol in the full 39-row file list. **Found** as the callback body's resolved `_send_confirmation` call at line 78, attributed to `place_order`. `on_commit` is an unresolved call. |
| Param names, type annotations, default and explicit return (signature text) | `products/inventory.py:34,37`, `products/models.py:52–53` | `S restock, get_absolute_url` / drestock, dexplicit | **Indexed.** `def restock(product: Product, quantity: int, reference: str = "manual") -> StockMovement` and `def get_absolute_url(self) -> str` preserve the annotations as text. Source returns `_move(...)` and `reverse(...)` respectively. |
| Parameter names (structured symbol rows) | `products/inventory.py:34` | `L products/inventory.py`, file-scoped `S quantity, reference` / dinventory, dquantity, dreference | **Partial.** Parameter names exist as child `variable` rows, with `quantity` at col 31 and `reference` under `restock`. The rows have no parameter-specific kind. |
| Explicit types/default/return (typed metadata) | `products/inventory.py:34` | file-scoped `S quantity, reference`, `S restock` with `call --json` / dquantity, dreference, djson | **Not indexed** as separate fields in these outputs. The variable rows have empty signatures. The function row has one `signature` string and the JSON envelope only wraps text. |
| Unannotated return (inference) | `products/views.py:43,48–50` | `S product_detail` / dinferred | **Not indexed** inferred return metadata. Source returns `render(...)` and the signature ends at `(request, slug: str)`. A declared return annotation is **absent from this fixture function**. |
| Python view import and local call (references and graph) | `products/urls.py:6–7,12,15`, `products/views.py:26`, `products/services.py:18` | `R product_list, product_detail`, `G products/urls.py`, `C product_list`, `X product_list → search_products` / dviewr, dviewdr, durlg, dviewc, dpositivepath | **Indexed.** Two imports and view-argument references resolve to the view definitions. URL module imports the view file, and `search_products` resolves in one call hop. |
| `path` and `include` (symbols, call refs and route graph) | `store/urls.py:11–19`, `products/urls.py:10–15` | `L store/urls.py, products/urls.py`, `R path, include, products.urls`, `G store/urls.py` / droot, durls, dpath, dinclude, dincludetarget, drootg | **Partial.** `urlpatterns` and `app_name` are symbols. The call at line 17 to `include` and `path` calls are unresolved. The literal `products.urls` has no ref, and the root URL module graph has zero edges. |
| Namespace, reverse, redirect and template URL tag (references and graph) | `products/urls.py:10–15`, `products/models.py:53`, `store/urls.py:12`, `products/templates/products/_favorite.html:3` | `C get_absolute_url`, `R products:detail, products:list, products:favorite-toggle`, `X get_absolute_url → product_detail` with references / drcall, dnspace, dnamelist, dtemplatetag, droutepath | **Partial.** The `reverse` call exists and is unresolved. The three qualified URL names have zero refs, and the call/reference path to `product_detail` is absent. |
| Settings and template search paths (symbols and graph) | `store/settings.py:6,11,14,36–40` | `L store/settings.py`, `G store/settings.py`, `R store.urls` / dsettings, dsettingsg, durlconf | **Partial.** `BASE_DIR`, `ROOT_URLCONF`, `INSTALLED_APPS` and `TEMPLATES` are variables. Graph has zero edges. The URLconf string has no reference, and `DIRS` / `APP_DIRS` are source literals in the dict. |
| `render` → parsed template (call, reference and graph) | `products/views.py:30,32` → `products/templates/products/list.html:1` | `C product_list`, `L products/templates/products/list.html`, `R products/list.html`, `G products/views.py` / dviewc, dlist, dtempl, dviewg | **Partial.** `render` is an unresolved call and list.html is a module symbol. No literal ref or import edge joins them. |
| Template extends/include (references and graph) | `products/templates/products/list.html:1,44` → `templates/base.html:1`, `products/templates/products/_favorite.html:1` | `L` both target files, `R base.html, products/_favorite.html`, `G products/templates/products/list.html` / dbasefile, dpartialfile, dbase, dpart, dlistg | **Not indexed** as refs or edges even though source and targets have module symbols. |
| Detail template indexing (symbol) | `products/views.py:48–50`, `products/templates/products/detail.html:15` | `init --no-obsidian`, `L products/templates/products/detail.html` / django.init, ddetail | **Unverified** for links involving the failed target. Init reports a syntax error and the symbol query returns zero. |

#### Flask probe detail

| Probe and surface | Source | Command / evidence ID | Result |
|---|---|---|---|
| Module constant, local, model fields (symbols and signature text) | `store/models.py:4,9,13`, `store/services/shipping.py:71` | `S ROLES, stock, amount`, `L store/models.py` / fglobals, ffield, flocal, fmodels | **Found** as scoped symbols. `ROLES` is a top-level variable, `amount` is a variable under `cancel_order`, and `stock` is a field under `Product`. **Partial** as field signature text, which prints `stock: int` without the source default `0`. |
| Named functions/methods, including a property (symbols) | `app.py:11,22`, `store/services/cart.py:9,26,45`, `store/models.py:18–20` | `L app.py`, `S quantities, price` / fapp, fplainmethod, fmethod | **Indexed.** `create_app` and nested `inject` are functions. `quantities` is a method under each Cart class. `Product.price` is indexed as a field with `def price(self) -> Decimal` signature text. |
| Anonymous key function (symbol and call) | `store/services/shipping.py:69` | `L store/services/shipping.py`, `C cancel_order` / flambda, flambdac | **Not indexed** as a lambda symbol. **Found** as its enclosing `sorted` call, marked external. |
| Param names, type annotations, defaults and explicit return (signature text) | `store/services/shipping.py:36,60,82` | `S advance_shipment, cancel_order` / fdefault, fexplicit | **Indexed.** `def advance_shipment(db, order_id: int, status: str, note: str = "", at=None) -> None` prints annotated/unannotated params and defaults. `cancel_order` prints `-> int` while the source expression is `return amount`. |
| Param names (structured symbol rows) | `store/services/shipping.py:36` | file-scoped `S order_id, note` / forderid, fnote | **Partial.** `order_id` and `note` are children of `advance_shipment` as `variable` rows, without a parameter-specific kind. |
| Explicit types/default/return (typed metadata) | `store/services/shipping.py:36` | file-scoped `S order_id, note`, `S advance_shipment` with `call --json` / forderid, fnote, fjson | **Not indexed** as separate fields in these outputs. The child rows have empty signatures, the function only has a `signature` string, and the JSON envelope only wraps text. |
| Unannotated return (inference) | `store/services/shipping.py:85,91` | `S delivered_at` / finferred | **Not indexed** inferred return metadata. Source returns `clock.parse(...) if row else None` and the printed signature ends at `(db, order_id: int)`. A declared return annotation is **absent from this fixture function**. |
| Python imports and local calls (references and graph) | `app.py:7`, `store/views/__init__.py:4,8`, `store/views/catalog.py:5,10,22`, `store/services/products.py:22` | `R products`, `G app.py, store/views/__init__.py, store/views/catalog.py`, `X product_list → search_products` / fbluepr, fappg, fviews, fviewg, fpositivepath | **Indexed.** Import graph resolves app → views initializer → catalog one step at a time. Both import and list-use refs resolve to the catalog blueprint variable. `search_products` resolves in one call hop. |
| Blueprint declaration, decorator and registration (symbols, refs and route graph) | `store/views/catalog.py:10,13,18–19,42–43`, `app.py:17–18`, `store/views/__init__.py:8` | `S products`, `L store/views/catalog.py`, `R get, /products, register_blueprint`, `C create_app` / fblue, fview, fdecor, froute, fregister, fappc | **Partial.** Blueprint variable and view functions are present. Decorators yield unresolved `get` refs and registration an unresolved call. No literal `/products` reference establishes a route-to-view link. |
| Python and Jinja `url_for` (references and graph) | `store/views/catalog.py:15,18–19`, `store/templates/products/favorites.html:7`, `store/templates/membership/plans.html:15`, `store/views/membership.py:31–33` | `C home`, `R products.product_list, membership.join, product_list`, `X home → product_list` with references / fhome, fendpoint, fmemberendpoint, fviewr, froutepath | **Partial.** The Python call is unresolved. Both qualified endpoint refs and the call/reference path from `home` to `product_list` are absent. The generic `product_list` ref found is a test call. |
| Template folder and `render_template` → parsed template (call, reference and graph) | `app.py:12`, `store/views/catalog.py:10,32–33`, `store/views/membership.py:23` → `store/templates/membership/plans.html:1` | `C product_list, plans_page`, `R membership/plans.html`, `L store/templates/membership/plans.html`, `G store/views/catalog.py` / fviewc, fmember, fmemberrender, fplans, fviewg | **Partial.** The folder literals appear in source, and the catalog and membership render calls are unresolved. Plans has a module symbol but its path gives zero refs. Catalog has ordinary import edges and no template edge. The parsed plans example confirms the missing literal ref independently of the failed catalog template parse. |
| Jinja extends/include (references and graph) | `store/templates/products/favorites.html:1,17` → `store/templates/base.html:1`, `store/templates/products/_favorite.html:1` | `L` source and targets, `R base.html, products/_favorite.html`, `G store/templates/products/favorites.html` / ffavorites, fbasefile, fpartialfile, fbase, fpart, ffavoritesg | **Not indexed** as literal refs and graph edges. All three files have module symbols. |
| Jinja macro import (reference and graph) | `store/templates/membership/plans.html:2` and `store/templates/products/favorites.html:2` → `store/templates/_forms.html:1` | `R _forms.html`, `G store/templates/membership/plans.html, store/templates/products/favorites.html`, `init --no-obsidian` / fimport, fplansg, ffavoritesg, flask.init | **Not indexed** as an outgoing literal ref or dependency edge from either parsed template. **Unverified** for resolution with a successfully indexed macro target because `_forms.html` failed indexing. |
| Catalog template indexing (symbol and link) | `store/views/catalog.py:32–33,60` → `store/templates/products/list.html:16`, `store/templates/products/detail.html:27` | `init --no-obsidian`, `R products/list.html`, `L store/templates/products/detail.html` / flask.init, ftempl, fdetail | **Unverified** for links involving the failed template targets. Init flags both files, the list literal has zero references, and the detail symbol query returns zero. |

</details>

### Python diagnostics

The Python reports verify public symbol output and its JSON envelope. The separate structured metadata API remains unverified for Python. Django's failed template is `products/templates/products/detail.html:15`. Flask's six parse failures are listed under [Python diagnostics](#python-diagnostics).

- Django init reported 110 parsed files and 1,273 symbols. It reported `products/templates/products/detail.html [SyntaxError]: line 15: syntax error`.
- Flask init reported 73 parsed files and 1,170 symbols. It reported `[SyntaxError]: line N: syntax error` for `store/templates/products/list.html:16`, `store/templates/products/detail.html:27`, `store/templates/_forms.html:1`, `store/templates/admin/dashboard.html:1`, `store/templates/orders/return_form.html:19`, and `store/templates/orders/checkout.html:18`. These are indexer diagnostics for real fixture files.

## PHP

Laravel 13.48 on PHP 8.4, indexed from commit `2be1d151` (tree of `examples/php/laravel`). The init reported 113 parsed files and 1,151 symbols (84 PHP files and 1,055 PHP symbols; the rest are CSS, JS, Markdown, XML and image assets). The audit ran the indexer and its query API only; the PHPUnit suite (18 tests, 113 assertions) is the separate functional check.

| Feature | [Laravel](#laravel) |
| --- | --- |
| Module globals and constants | ✅ |
| Function locals | ✅ |
| Named user functions | ✅ |
| Classes | ✅ |
| Methods | ✅ |
| Class and model fields | 🟡 |
| Lambda and arrow symbols | ⚪ |
| Inline callback attribution | ⚪ |
| Parameter names in signatures | ✅ |
| Parameter types in signatures | ✅ |
| Parameter defaults | ✅ |
| Annotated returns in signatures | ✅ |
| Structured parameter names, types and returns | ⚪ |
| Inferred return types | ⚪ |
| User calls resolved to definitions | 🟡 |
| Library calls resolved to definitions | ❌ |
| Internal static imports (`use`) | ✅ |
| External import references | ⚪ |
| Route declarations and handlers | 🟡 |
| Route name to Blade `route()` link | ✅ |
| Literal URL or endpoint resolution | ⚪ |
| Controller, middleware and class references | ✅ |
| Eloquent relations and model hierarchy | ❌ |
| Template or component discovery | ✅ |
| Template or component symbols | 🟡 |
| Server render to template file | ⚪ |
| Template inheritance links (`@extends`) | ✅ |
| Template include and component links (`<x-field>`) | ❌ |
| Convention-based entry-point hints (policies) | ❌ |
| Test discovery | ✅ |

### Laravel

Source: [`php/laravel`](php/laravel/). Paths below are relative to that root; `R` is a fresh archive copy.

| Feature | Expected from source | Actual MCT result | Status |
| --- | --- | --- | --- |
| Constants | `DatabaseSeeder::CATALOG`, `EPOCH`, `FAR_FUTURE`; `Money::CURRENCY_SYMBOL` | `list_symbols` shows `constant` rows with line ranges. PHP has no module-level globals here, so class constants stand in. | ✅ |
| Locals | `$quantity` in `CartController::store`, `$lines` in `show` | `variable` rows at lines 28 and 21; parameters appear as `variable` too, so a local and a parameter are not told apart by kind | ✅ |
| Functions, classes, methods | 21 symbols in `CheckoutService.php` | `module`, `class`, `method` rows with exact lines (class 16 to 79, `placeOrder` 28 to 78) | ✅ |
| Fields | Constructor-promoted `$cart` and `$pricing`; `Product` model | `field` rows for promoted properties. A class-level `#[Fillable]` attribute and the `casts()` array yield no field rows, and model columns exist only in the migration. | 🟡 |
| Signatures | `placeOrder(User $user, Address $address, string $card, string $idempotencyKey, ?string $couponCode = null): Order`; `adjust(..., ?string $reference = null): void`; `quote(...): array` | `find_symbol` prints `adjust` with its types, nullable default and return type. The replay truncates the longer `placeOrder` signature before its default and return type; the replay does not query `quote`. | 🟡 |
| Calls | `placeOrder` calls `adjust`, `quote`, `lines`, `Order::create`, `ReturnPolicy::active` | 34 calls. `new StoreException` and `ReturnPolicy::active` resolve. Injected-property calls (`$this->pricing->quote`, `->lines`, `->adjust`) are `ambiguous` with one receiver candidate. Query-builder and collection calls (`where`, `first`, `transaction`, `map`, `lockForUpdate`) are `unresolved`. `$order->update` resolves to `CartController::update`, a wrong ambiguous candidate. | 🟡 |
| Callers | `adjust` is called from five services plus the test | `find_callers` lists six callers, all `ambiguous` except the controller `restock` | 🟡 |
| Call path | `placeOrder` to `adjust` | `find_path` reports "no confirmed path", with one possible ambiguous hop at line 63. `CheckoutController` to `InventoryService` finds none because the controller only calls the checkout service. | 🟡 |
| Imports | `CheckoutService` imports models, mail and `StoreException` | `get_dependency_graph` returns nine edges to the matching files | ✅ |
| Class references | `EnsureRole` in `bootstrap/app.php`; `OrderController` in routes | Import and use rows resolve to the class declarations (2 and 5 references) | ✅ |
| Routes | named routes in `routes/web.php` | `list_symbols` gives `constant` rows named by route name (`orders.show`, line 50). `find_calls web` resolves a unique-name method such as `index` to `CatalogController:15`; array handlers `[OrderController::class, 'show']` yield class references only. `get_file_skeleton` finds no top-level symbol. | 🟡 |
| Route to view | `route('orders.show', ...)` in two Blade files | `find_references orders.show` returns both views, resolved to `routes/web.php:50` | ✅ |
| Blade files | 20 `*.blade.php` | Catalogued and parsed; each yields one `module` symbol (`show.blade`) and no skeleton | 🟡 |
| Blade inheritance | `@extends('layouts.app')` | `get_dependency_graph` for `orders/show.blade.php` has an edge to `layouts/app.blade.php`. `find_references layouts.app` is empty. | ✅ |
| Blade components | `<x-field>`, `<x-summary>`, `<x-thumb>` | `find_references x-field` and `field` return nothing | ❌ |
| Eloquent relations | `hasMany`, `belongsTo`, `belongsToMany` in models | 11 `hasMany` calls, all `unresolved` (framework code is not indexed). `type_hierarchy Order` shows `extends Model`, `unresolved`. | ❌ |
| Policy convention | `OrderPolicy` auto-discovered for `Order`, used by `authorize('view', ...)` | `find_dead_code` reports `OrderPolicy` as the single candidate | ❌ |
| Tests | 18 test methods plus helpers | `find_tests` path `tests` returns 22 entries, including `setUp` and the helpers `user`, `product` | ✅ |

Gaps for the maintainers: Blade component tags, convention-based policy and middleware alias hooks, and Eloquent relation methods. Not probed: lambdas and arrow functions, structured metadata, inferred returns, `view()` render calls, literal URLs and external imports.

### PHP tool coverage

Cells show the ordinary result first and the framework result second where two scopes exist, as in [MCT tool coverage](#mct-tool-coverage).

| Native tool and scope | Laravel |
| --- | --- |
| `get_file_skeleton` · PHP class / routes or Blade file | ✅ / ❌ |
| `find_files` · source and companion catalogue rows | ✅ |
| `get_file_tree` · view directory entries | ✅ |
| `find_symbol` · named declaration | ✅ |
| `list_symbols` · PHP file / route file or Blade view | ✅ / 🟡 |
| `search_symbols_like` · route name | ✅ |
| `find_calls` · ordinary outgoing call / route file | 🟡 / 🟡 |
| `find_callers` · ordinary incoming call | 🟡 |
| `find_references` · class / route name from Blade | ✅ / ✅ |
| `get_dependency_graph` · source module / Blade view | ✅ / ✅ |
| `find_path` · ordinary call / controller to service | 🟡 / ❌ |
| `build_context_pack` · declaration, source and related symbols | ⚪ |
| `get_project_overview` · scoped module digest | ✅ |
| `impact_analysis` · caller and reference summary | 🟡 |
| `find_tests` · test discovery by path | ❌ / ✅ |
| `get_indexing_status` · totals | ✅ |

`impact_analysis InventoryService` reports 0 direct callers, 8 references and one affected test, because call sites through injected properties are ambiguous. `find_tests` with the production path `app/Services/CheckoutService.php` found no test (the first cell), while the path `tests` found 22. The audit did not run `build_context_pack`.

## Java

Spring Boot 4.2.1 on Java 21 (built and tested on JDK 25), indexed from commit `d4a0f933` (tree of `examples/java/spring-boot`) with `mct-cli 0.4.0` on a fresh archive copy. The init reported 114 parsed files and 1,251 symbols (68 Java files and 1,138 Java symbols; the rest are HTML, CSS, JS, Markdown, XML and image assets). An earlier copy of commit `ec3ac985` reported three Thymeleaf error pages as syntax errors; the pages were malformed by a shell quoting slip and are fixed in `d4a0f933`. The audit ran the indexer and its query API only; the 25 functional tests are the separate behavior check.

| Feature | [Spring Boot](#spring-boot) |
| --- | --- |
| Module globals and constants | ⚪ |
| Function locals | 🟡 |
| Named user functions (methods) | ✅ |
| Classes and records | ✅ |
| Methods | ✅ |
| Class and entity fields | ✅ |
| Lambda and arrow symbols | ⚪ |
| Inline callback attribution | ⚪ |
| Parameter names in signatures | ✅ |
| Parameter types in signatures | ✅ |
| Parameter defaults | - |
| Annotated returns in signatures | ✅ |
| Structured parameter names, types and returns | ⚪ |
| Inferred return types | ⚪ |
| User calls resolved to definitions | 🟡 |
| Library calls resolved to definitions | ❌ |
| Internal static imports | 🟡 |
| External import references | 🟡 |
| Framework annotations on declarations | ✅ |
| Annotation references to definitions | 🟡 |
| Route declarations and handlers | 🟡 |
| Literal URL or endpoint resolution | ❌ |
| Dependency injection through constructor fields | ✅ |
| Repository and entity hierarchy | 🟡 |
| Template or component discovery | ✅ |
| Template or component symbols | 🟡 |
| Server render to template file | ❌ |
| Template fragment and layout links | ❌ |
| Template expression bindings | ⚪ |
| Convention-based entry-point hints | 🟡 |
| Test discovery | ✅ |

### Spring Boot

Source: [`java/spring-boot`](java/spring-boot/). Paths below are relative to that root; every query ran against a fresh archive copy.

| Feature | Expected from source | Actual MCT result | Status |
| --- | --- | --- | --- |
| Constants | `Money.CURRENCY_SYMBOL`, `SeedService.EPOCH` | Not queried | ⚪ |
| Locals | `model`, `lines` in `CartController.show`; parameters of `add` | `variable` rows at lines 22 and 23, and parameters such as `productId` and `request` appear as `variable` too, so a local and a parameter are not told apart by kind | 🟡 |
| Classes, methods | `CheckoutService` and its nested `OrderPlaced` record | `list_symbols` gives `class` rows (`CheckoutService` 13 to 103, `OrderPlaced` 17), record components as `method` rows, and `method` rows with exact lines (`placeOrder` 36 to 94) | ✅ |
| Fields | Constructor-injected `cart`, `pricing`, `inventory` | `field` rows at lines 19 to 29. Entity fields come from Lombok and have no generated getters in the index. | ✅ |
| Signatures | `public StoreOrder placeOrder(User user, Long addressId, String card, String idempotencyKey, String couponCode)` | `find_symbol` prints the full signature with parameter types and the return type, and `lockAll` keeps its `@Param("ids")` annotation. Java has no parameter defaults. | ✅ |
| Calls | `placeOrder` calls `adjust`, `lines`, `lockAll`, `findByIdempotencyKey` | 107 calls (50 shown). `adjust`, `lines`, `lockAll` and `findByIdempotencyKey` resolve with `declared` evidence to the injected types. Stream, `Optional` and entity getter calls are `unresolved` or `external`. `get` resolves ambiguously to `CurrentUser.get`, a wrong candidate. | 🟡 |
| Callers | `adjust` is called from four services, one controller and the tests | `find_callers` lists eight callers (five production, three tests), all `resolved` with `declared` evidence | ✅ |
| Call path | `placeOrder` to `adjust`; `CheckoutController` to `InventoryService` | `find_path` confirms the first in one hop. The second reports no path within six hops, although the controller calls `CheckoutService.placeOrder`; the endpoint is the controller's `place` method, which the query does not follow into the service. | 🟡 |
| Imports | `CheckoutService` imports models, repositories, `StoreException` | `get_dependency_graph` returns one edge (to `StoreException`) and lists `domain` and `repository` among eight external names, because wildcard imports are not resolved to files. `CartController` returns 14 nodes through explicit imports. | 🟡 |
| Annotations | `@Service`, `@Controller`, `@GetMapping` | `get_file_skeleton` keeps class annotations (`@Controller`, `@RequiredArgsConstructor`). `find_references Service` and `GetMapping` return 33 rows each, all `unresolved` because the framework is not indexed. | 🟡 |
| Dependency injection | Lombok constructor injection of `InventoryService` and `CartService` | `find_references InventoryService` returns eight rows, five of them `references` from injected fields, `resolved` by name; `CartService` returns 15, each import row both `resolved` and `ambiguous` | ✅ |
| Routes | `@GetMapping("/cart")`, `@PostMapping("/cart/add")` | Not symbols. `find_dead_code` prints `possible entry point: http GET /admin` and `http POST /admin/orders/{}/advance` for annotated methods, with their lines. | 🟡 |
| Endpoint literal | `/cart/add` in `cart` and catalog templates | `find_references /cart/add` returns nothing | ❌ |
| Repository hierarchy | `ProductRepository extends JpaRepository<Product, Long>` | `type_hierarchy` returns one parent, `JpaRepository`, `unresolved`; `SecurityConfig` has none | 🟡 |
| Templates | 17 HTML files under `templates/` | `get_file_tree` lists them; `list_symbols catalog/index.html` gives a `module` row and four `element` rows for form controls (`q`, `category`, `sort`, `inStock`), not the Thymeleaf attributes. `get_file_skeleton layout.html` returns a single partial `<div class="collapse navbar-collapse">` line. | 🟡 |
| Controller to template | `return "catalog/index"` and `th:replace="~{layout :: layout}"` | `find_references catalog/index` and `fragments` are empty, and the template graph for `catalog/index.html` has no edge | ❌ |
| Convention entry points | Controllers and `SecurityConfig` are used by the container | `find_dead_code` reports 14 candidates, among them the nine controller classes, `SecurityConfig`, `SeedRunner` and `OrderMailer`, although the method-level entry points above are listed | 🟡 |
| Tests | 25 test methods plus helpers in `StorefrontTest` | `find_tests` path `src/test` returns 38 entries, including the helpers `freshData`, `account`, `product`, `buy`, `race`. The production path `CheckoutService.java` finds none. | ✅ |

Gaps for the maintainers: Spring route annotations as symbols with their URL, controller return values and `th:` fragment links to template files, wildcard Java imports, framework annotation targets, and `find_path` through controller endpoints. Not probed: constants, lambdas and stream callbacks, structured metadata, inferred (`var`) types, Bean Validation constraints and JPA relation annotations.

### Java tool coverage

Cells show the ordinary result first and the framework result second where two scopes exist, as in [MCT tool coverage](#mct-tool-coverage).

| Native tool and scope | Spring Boot |
| --- | --- |
| `get_file_skeleton` · Java class / Thymeleaf layout | ✅ / 🟡 |
| `find_files` · source and companion catalogue rows | ✅ |
| `get_file_tree` · template directory entries | ✅ |
| `find_symbol` · named declaration | ✅ |
| `list_symbols` · Java file / Thymeleaf page | ✅ / 🟡 |
| `search_symbols_like` · scoped ranked name match | ✅ |
| `find_calls` · ordinary outgoing call | 🟡 |
| `find_callers` · ordinary incoming call | ✅ |
| `find_references` · injected class / endpoint literal or template | ✅ / ❌ |
| `get_dependency_graph` · Java controller / Thymeleaf page | ✅ / ❌ |
| `find_path` · ordinary call / controller to service | ✅ / ❌ |
| `type_hierarchy` · repository interface | 🟡 |
| `build_context_pack` · declaration, source and related symbols | ✅ |
| `get_project_overview` · scoped module digest | ✅ |
| `impact_analysis` · caller and reference summary | 🟡 |
| `find_tests` · test discovery by path | ✅ / ❌ |
| `find_dead_code` · entry-point hints | 🟡 |
| `get_indexing_status` · totals | ✅ |

`build_context_pack placeOrder` returned the definition with source, 33 related symbols, 6 uncertain, 3 external and 44 unresolved names. `impact_analysis InventoryService` reports 0 direct callers, 8 references and one likely affected test: the method calls are reported by `find_callers`, not by the class-level summary. `find_tests` with the production path found no test (the second cell), while `src/test` found 38.

## C#

ASP.NET Core 9 MVC on SDK 9.0.308 with EF Core SQLite 9.0.23, indexed from commit `f057b675` (tree of `examples/csharp/aspnet-core`) with `mct-cli 0.4.0` on a fresh `git archive` copy in a temporary directory. `init` reported 50 files and 1,049 symbols (25 C# files and 969 C# symbols; the rest are CSS, one JS file, Markdown and 21 images). The `.cshtml` views, `.csproj` and the SQL migration are catalogued as files but give no symbols. The audit used the indexer and its query API only; the 40 functional tests and the Obscura run in the app README are the behavior checks. No MCT or MCP command touched a live checkout index. An earlier snapshot (`cde667a2`) omitted `src/Storefront/Data/` because a broad `data/` ignore rule excluded it; later snapshots track it, builds from a clean archive and passes the tests, and `examples/library-indexing/check.py` prints `PASS aspnet-core` (the import-edge assertion is skipped on purpose).

| Feature | [ASP.NET Core](#aspnet-core) |
| --- | --- |
| Module globals and constants | ⚪ |
| Function locals | 🟡 |
| Named user functions (methods) | ✅ |
| Classes, records and primary constructors | ✅ |
| Methods | ✅ |
| Class and entity properties | ⚪ |
| Lambda and arrow symbols | ⚪ |
| Parameter names in signatures | ✅ |
| Parameter types in signatures | ✅ |
| Parameter defaults | ⚪ |
| Annotated returns in signatures | ✅ |
| Inferred return types | ⚪ |
| User calls resolved to definitions | 🟡 |
| Library calls resolved to definitions | ❌ |
| Internal imports (`using`) | 🟡 |
| External import references | ✅ |
| Framework attributes on declarations | 🟡 |
| Route declarations and handlers | ✅ |
| Literal URL or endpoint resolution | ❌ |
| Dependency injection through constructor parameters | 🟡 |
| Controller and entity hierarchy | ✅ |
| Razor view discovery | ✅ |
| Razor view symbols | ❌ |
| Controller render to view file | ❌ |
| Partial and layout links | ❌ |
| Convention-based entry-point hints | 🟡 |
| Test discovery | 🟡 |

### ASP.NET Core

Source: [`csharp/aspnet-core`](csharp/aspnet-core/). Paths are relative to that root; every query ran against the archive copy.

| Feature | Expected from source | Actual MCT result | Status |
| --- | --- | --- | --- |
| Constants | `Money.CurrencySymbol`, `Seed.Epoch` | Not queried | ⚪ |
| Locals | `placed`, `order` in `Checkout.PlaceOrder` | `list_symbols` gives `variable` rows at their lines (`placed` 16) and the parameters (`userId`, `card`) as `variable` too, so a local and a parameter are not told apart by kind | 🟡 |
| Classes, methods | `Checkout` and `PlaceOrder` | `class Checkout` 7 to 54 and `method PlaceOrder` 13 to 53 plus a `module` row for the file and one for the namespace | ✅ |
| Signatures | `public Order PlaceOrder(int userId, int addressId, string card, string idempotencyKey, string? couponCode)` | `find_symbol` prints that signature exactly, including `string?`. The primary-constructor parameters appear in the `get_file_skeleton` class header. | ✅ |
| Properties | `Order.TotalCents`, `Product.Stock` | Not queried | ⚪ |
| Calls | `PlaceOrder` calls `Adjust`, `Lines`, `Quote`, `Charge` | 29 calls. `Lines`, `Quote` and `Adjust` resolve with `declared` evidence to the injected types; `StoreException` resolves by name; `Run` is `ambiguous` between the two `WriteGate.Run` overloads; LINQ and EF calls (`Include`, `First`, `FirstOrDefault`) are `unresolved` | 🟡 |
| Callers | `Adjust` is called from `Restock`, `PlaceOrder`, `Cancel`, `Approve` and the seed | `find_callers` lists exactly those five, all `resolved` with `declared` evidence | ✅ |
| Call path | `OrdersController`-side `Place` to `Adjust` | `find_path` returns two resolved hops, `Place` to `PlaceOrder` to `Adjust`, because the controller action is an ordinary method | ✅ |
| Imports | `using Storefront.Services;` in controllers | `get_dependency_graph` on `CartController.cs` returns one node, no edges, and two external names (`Microsoft.AspNetCore.Mvc`, `Mvc`); namespace `using` lines do not resolve to files | 🟡 |
| Attributes | `[Authorize(Roles = "Manager")]`, `[HttpPost("/cart/add")]` | Not symbols; `find_references Authorize` returns nothing | 🟡 |
| Routes | `[HttpGet("/admin/orders")]` on `ListOrders` | `find_dead_code` prints `possible entry point: http GET /admin/orders` and the same for each literal route with its line, for example `http POST /profile/addresses/{}/default` | ✅ |
| Endpoint literal | `/cart/add` in the `_AddToCart` partial | `find_references /cart/add` returns nothing, and Razor forms are not parsed | ❌ |
| Dependency injection | `AddScoped<Cart>()` in `Program.cs`; `Cart` as constructor parameter | `find_references Cart` returns six rows, all from primary-constructor parameter lists, each `ambiguous` between the class (line 9) and its module row (line 1). The `AddScoped<Cart>` registration is not a reference. | 🟡 |
| Hierarchy | `AccountController : StoreController : Controller` | `type_hierarchy StoreController` returns eight resolved children and one parent, `Controller`, `unresolved` | ✅ |
| Razor views | 26 `.cshtml` files under `Views/` | `find_files` lists them as files (the catalogue shows 82 files in total). | ✅ |
| View symbols | `@model`, `@await Html.PartialAsync(...)` | `list_symbols Views/Cart/Index.cshtml` returns no symbols | ❌ |
| Controller to view | `return View("Orders", ...)` | No edge to `Views/Admin/Orders.cshtml`; Razor is not a known language | ❌ |
| Convention entry points | Controllers, filters and `Program` are used by the host | `find_dead_code` reports 13 candidates, the eight controllers, `Program`, `Seed`, `FieldModel`, `LayoutDataFilter` and `PrincipalExtensions`, although the route-level entry points are listed. `Seed` is run from `Program` by a configuration flag. | 🟡 |
| Tests | 40 xunit facts in `StorefrontTests` | `find_tests tests` returns 65 entries (50 shown), including the fixture helpers `With`, `Customer`, `Buy`. `find_references ListOrders` also returns two test methods that never call it by name, so test-to-action references are unreliable. | 🟡 |

Gaps for the maintainers: Razor (`.cshtml`) symbols, `@model` and partial links, controller `View()` calls to view files, `using` namespace resolution to files, `AddScoped<T>` registrations as references, attribute targets, and the `Include` and LINQ extension calls. Not probed: constants, properties, lambdas, `var` inference, nullable annotations, and minimal-API `MapGet` (the example uses controllers). The `[controller]` token is avoided on purpose: the parser gives no link for it.

### C# tool coverage

| Native tool and scope | ASP.NET Core |
| --- | --- |
| `get_file_skeleton` · C# class / Razor view | ✅ / ❌ |
| `find_files` · source and view catalogue rows | ✅ |
| `find_symbol` · named declaration | ✅ |
| `list_symbols` · C# file / Razor view | ✅ / ❌ |
| `find_calls` · ordinary outgoing call | 🟡 |
| `find_callers` · ordinary incoming call | ✅ |
| `find_references` · injected class / endpoint literal | 🟡 / ❌ |
| `get_dependency_graph` · C# controller | 🟡 |
| `find_path` · controller action to service | ✅ |
| `type_hierarchy` · controller base class | ✅ |
| `find_tests` · test discovery by path | 🟡 |
| `find_dead_code` · route entry-point hints | ✅ |
| `get_indexing_status` · totals | ✅ |

Not run for this framework: `build_context_pack`, `impact_analysis`, `get_project_overview`, `search_symbols_like` and `batch` (⚪).

## Kotlin

Ktor 3.6.3 on Kotlin 2.5.0 and Gradle 9.9.4 with FreeMarker templates and SQLite, indexed from commit `c078d85b` (tree of `examples/kotlin/ktor`, after the structured 422 rejection pages; earlier snapshots had the same single parse failure: `271ed149` (47 files, 981 symbols, 72 catalogued files), `f6f6461f` (48 files, 1,012 symbols) and `76b0fd69` (48 files, 1,020 symbols), kept here as history) with `mct-cli 0.4.0` on a fresh `git archive` copy in a temporary directory with its own index. `init --no-obsidian --force` reported 48 files, 1,063 symbols and one parse failure: `service/Catalog.kt` ("line 1: syntax error", cause not isolated), so that file has no symbols. Kotlin gave 23 files and 982 symbols; the FreeMarker templates, Gradle scripts and the SQL migration are catalogued as files without symbols (74 files in total, 21 of category `other`, 2 of category `database`). A clean archive of `76b0fd69` built with the pinned wrapper and passed the 26 functional tests under Microsoft OpenJDK 21.0.9 (`./gradlew --no-daemon clean test`, Gradle launcher JVM 21.0.9), and `examples/library-indexing/check.py` run on a fresh archive of the final commit printed 72 `PASS` lines, including `PASS ktor`, `PASS aspnet-core`, `PASS spring-boot` and `PASS laravel`, and no `FAIL` (archive of `785d6ed1`, whose Kotlin tree equals `c078d85b`). The audit used the indexer and its query API only; the functional tests and the Obscura run in the app README are the behavior checks. No MCT or MCP command touched a live checkout index.

| Feature | [Ktor](#ktor) |
| --- | --- |
| Module globals and constants | ⚪ |
| Function locals | 🟡 |
| Named user functions | ✅ |
| Classes, data classes and objects | ✅ |
| Methods | ✅ |
| Class and constructor properties | ✅ |
| Lambda symbols (route handlers) | ❌ |
| Parameter names in signatures | ✅ |
| Parameter types in signatures | ✅ |
| Parameter defaults | ✅ |
| Annotated returns in signatures | ✅ |
| Inferred return types | ⚪ |
| User calls resolved to definitions | 🟡 |
| Library calls resolved to definitions | ❌ |
| Internal imports (file edges) | ✅ |
| Re-exports | - |
| Extension functions (`fun Route.cartRoutes()`) | 🟡 |
| Route declarations (`get("/cart") { }`) | ❌ |
| Literal URL resolution (`/cart/add`) | ❌ |
| Dependency injection through constructor parameters | 🟡 |
| Class hierarchy | 🟡 |
| Template file discovery (`.ftl`) | 🟡 |
| Template symbols and render links | ❌ |
| Convention entry-point hints | ❌ |
| Test discovery | 🟡 |

### Ktor

Source: [`kotlin/ktor`](kotlin/ktor/). Paths are relative to that root; every query ran against the archive copy.

| Feature | Expected from source | Actual MCT result | Status |
| --- | --- | --- | --- |
| Constants | `Money.CURRENCY_SYMBOL`, `Seed.EPOCH` | Not queried | ⚪ |
| Locals | `quote`, `memberDiscount` in `Pricing.quote` | `list_symbols` gives `variable` rows at their lines and the parameters (`user`, `lines`, `couponCode`) as `variable` too, so a local and a parameter are not told apart by kind | 🟡 |
| Classes, methods | `Checkout` and `placeOrder` | `class Checkout` 9 to 57 and `method placeOrder` 17 to 52 plus a `module` row for the file and one for the package | ✅ |
| Signatures | `fun placeOrder(userId: Int, addressId: Int, card: String, idempotencyKey: String, couponCode: String?): Order` | `find_symbol` prints that signature exactly, including `String?` and the return type; `get_file_skeleton` of `CartRoutes.kt` keeps the defaults of `checkoutPage` (`errors: Map<String, String> = emptyMap()`) | ✅ |
| Properties | Constructor properties of `Checkout`; `Quote.discountCents` | `field` rows for each constructor property (`db`, `accounts`, ...) and for each computed property of `Quote` | ✅ |
| Lambdas | Handlers in `get("/cart") { ... }` | The skeleton of `CartRoutes.kt` lists only the two private functions (`cartPage`, `checkoutPage`) and no lambda or handler row | ❌ |
| Extension functions | `fun Route.cartRoutes()` | Indexed as a method owned by `Route` (`CartRoutes.kt:13 in Route`), resolved by `find_references`, but absent from `get_file_skeleton`, which shows only those two private functions | 🟡 |
| Calls | `placeOrder` calls `adjust`, `quote`, `charge`, `insert`, `tx` | 31 calls. `adjust`, `charge`, `insert`, `update`, `tx` and `StoreException` resolve (`name` or `declared`); `find`, `lines` and `quote` are `ambiguous` between several classes; Kotlin and JDK calls (`getInt`, `let`, `firstOrNull`, `sortedBy`) are `unresolved` | 🟡 |
| Callers | `adjust` is called from `placeOrder`, `restock`, `cancel`, `approve` and the seed | `find_callers` lists exactly those five, all `resolved` | ✅ |
| Call path | `placeOrder` to `adjust` | `find_path` returns one resolved hop | ✅ |
| Imports | `Main.kt` imports every route group | `get_dependency_graph` of `Main.kt` lists the five route files and `Support.kt` at depth 1 and `Services.kt`, `Db.kt` and `Models.kt` deeper; the checker asserts the edge `Main.kt` to `web/CartRoutes.kt` | ✅ |
| Re-exports | - | Kotlin has no re-export module in this example | - |
| Route groups | `cartRoutes()` called from `storefront` | `find_references cartRoutes` returns the import and the call in `Main.kt`, both `resolved` | ✅ |
| Route declarations | `get("/cart")`, `post("/cart/add")` | `find_dead_code` prints no `possible entry point` hint for any Ktor route (it prints them for Spring and ASP.NET) | ❌ |
| Endpoint literal | `/cart/add` in `layout.ftl` and `CartRoutes.kt` | `find_references /cart/add` returns nothing | ❌ |
| Dependency injection | `Cart(db, catalog)` in `Services`; `Cart` as a constructor parameter | `find_references Cart` returns five rows: the import (once `resolved`, once `ambiguous` between the module row at line 1 and the class at line 17), the `Cart(...)` call and the constructor parameters of `Checkout` and `Seed` | 🟡 |
| Hierarchy | `StoreException : RuntimeException` | `type_hierarchy` returns one parent, `RuntimeException`, `unresolved`; the project has no other subclass | 🟡 |
| Templates | 17 `.ftl` files; `render("cart.ftl", ...)` | `list_symbols src/main/resources/templates/cart.ftl` returns no symbols and `find_references checkout.ftl` returns nothing; `find_files` reported 72 catalogued files at the first snapshot (`271ed149`; 74 from `f6f6461f` on, as in the introduction) and its rows were not read for the templates | ❌ / 🟡 |
| Convention entry points | `main`, route functions and the module are used by the host | `find_dead_code` reports 3 candidates: `Category` and `ReturnPolicy` (data classes with no use in the example's queries) and `Passwords`, which `Accounts`, `Seed` and `Rules` use through `Passwords.hash(...)`; object member access is not counted as a reference, so `Passwords` is a false positive | 🟡 |
| Tests | 29 `@Test` functions in `StorefrontTest` | `find_tests src/test` returns 44 entries, including the helpers `withApp`, `browser`, `token`, `send`, `login` and `signedIn` | 🟡 |
| Parse failure | `Catalog.kt` is valid Kotlin (it compiles and its tests pass) | `init` reports `SyntaxError: line 1` for it, so its class and methods are not indexed | ❌ |

Gaps for the maintainers: the parse error on `Catalog.kt` (the file contains a string with an `ESCAPE '\\'` SQL clause, an escaped-backslash `replace`, and a `companion object`; which construct triggers it was not isolated), route DSL calls (`get`, `post`) as entry points and as literal endpoints, lambda symbols for handlers, receiver-extension functions in the skeleton, `Passwords.x` object member access as a reference, FreeMarker template symbols and the `render("x.ftl")` string link, and the Kotlin standard library and JDK calls. Not probed: constants, inferred returns, `typealias`, `companion object` members, and `find_references` on the handler names.

### Kotlin tool coverage

| Native tool and scope | Ktor |
| --- | --- |
| `get_file_skeleton` · Kotlin file | 🟡 |
| `find_files` · source and template catalogue rows | 🟡 |
| `find_symbol` · named declaration | ✅ |
| `list_symbols` · Kotlin file / FreeMarker template | ✅ / ❌ |
| `find_calls` · ordinary outgoing call | 🟡 |
| `find_callers` · ordinary incoming call | ✅ |
| `find_references` · route group function / endpoint literal / template name | ✅ / ❌ / ❌ |
| `get_dependency_graph` · Kotlin entry file | ✅ |
| `find_path` · service call chain | ✅ |
| `type_hierarchy` · exception base class | 🟡 |
| `find_tests` · test discovery by path | 🟡 |
| `find_dead_code` · route entry-point hints | ❌ |
| `get_indexing_status` · totals and parse failures | ✅ |

Not run for this framework: `build_context_pack`, `impact_analysis`, `get_project_overview`, `search_symbols_like` and `batch` (⚪).

## Rust

Axum 0.8.9 on Tokio 1.52.3 with MiniJinja templates and SQLite (`rusqlite` 0.44.0), Rust 1.100.1, indexed from commit `46ae7838` (tree of `examples/rust/axum` after the durable confirmation recovery and its directory-sync retry fix: retry record committed with the purchase, atomic publication, a matching file re-synced on every retry, startup recovery) with `mct-cli 0.4.0` on a fresh `git archive` copy in a temporary directory with its own index. `init --no-obsidian --force` reported 61 files, 2,061 symbols and six parse failures, all HTML templates that use Jinja syntax: `templates/admin-promotions.html` (line 16), `catalog.html` (9), `macros.html` (36), `checkout.html` (16), `admin-orders.html` (9) and `membership.html` (18), each "SyntaxError". Rust gave 23 files and 1,933 symbols; 12 HTML files gave 21 symbols (the `layout.html` rows are `module` and `element nav`), the stylesheet gave 44, and 21 photos and the two SQL migrations are catalogued without symbols. `get_indexing_status` counts 73 catalogued files: source 46 (23 Rust, 18 templates, 2 Markdown, one CSS, one JavaScript, which is why `mct-cli files --category source` prints a total of 46), image 21, database 2, other 2, data 1 and vector 1. A clean archive of `46ae7838` passed `cargo test --locked` (33 functional tests and the isolated indexing test, run with `MCT_CLI` set), `cargo clippy --locked --all-targets` printed no warning and `cargo fmt --all --check` passed. `examples/library-indexing/check.py` run with the explicit CLI argument (`python3 -I examples/library-indexing/check.py "$(command -v mct-cli)"`) on a fresh archive of the same commit printed 73 `PASS` lines, including `PASS axum`, and no `FAIL`. The audit used the indexer and its query API only; the functional tests and the Obscura CDP runs in the app README (the 80-measurement sweep on earlier snapshots, 16 page states at each of 360, 768, 1024, 1440 and 1920 px, and the confirmation-recovery run on this one) are the behavior checks. No MCT or MCP command touched a live checkout index or an application database.

History kept, by snapshot. `2ecc4605` (coupon client rules and the first indexing test): 61 files, 2,060 symbols, Rust 23 files and 1,932 symbols, source category 46, `find_tests` 69, dead-code result 0, 73 `PASS`. `ab6a9f85` (directory-sync fix, before the coupon client rules and the indexing test): 59 files, 2,010 symbols, Rust 22 files and 1,895 symbols, source category 44, 33 tests, `find_tests` 60 entries, dead-code result 0, 73 `PASS`. `79274b81` (durable recovery, before the directory-sync retry fix): 59 files, 1,985 symbols, Rust 22 files and 1,870 symbols, 32 tests, `find_tests tests` 57 entries, dead-code result 0, 73 `PASS`; `bb85fa99` (the fix with a public `publish_with` next to a `publish` wrapper nothing called): 2,014 symbols and one dead-code candidate, the wrapper, removed in `ab6a9f85`. `a4fdde47` (review fixes, before the durable recovery): 58 files, 1,857 symbols, Rust 21 files and 1,742 symbols, source category 43, 24 tests, `find_tests tests` 45 entries, 73 `PASS`; its dead-code result was 0, and an unused helper added in the first version of the new code (`confirmation::is_pending`) was reported as the single dead-code candidate at `8f742fd1` (59 files, 1,988 symbols) and removed in `79274b81`. `8d3d4914`: 57 files, one unused helper (`is_customer`) as the only dead-code candidate, 17 tests. `cd9ef224`: 57 files, 1,540 symbols and five parse failures (the six above without `admin-promotions.html`, which did not exist), 17 tests. `415e6ba1` (password change, coupon and policy administration, price edits): 58 files, 1,761 symbols, Rust 21 files and 1,646 symbols, six parse failures, 20 tests, `find_tests tests` 41 entries, 73 `PASS`. The browser sweeps on `415e6ba1` and `a4fdde47` each produced 80 `SWEEP` lines; the "81" first printed for `415e6ba1` came from a `grep` that also matched one non-sweep line, and the `files --category source` figure of 41 given for the first snapshots was the status count of that time (43 from `415e6ba1`).

| Feature | [Axum](#axum) |
| --- | --- |
| Module constants | ✅ |
| Function locals | ⚪ |
| Named functions | ✅ |
| Structs and fields | ✅ |
| Methods in `impl` blocks | ✅ |
| Type aliases | ✅ |
| `mod` declarations | ✅ |
| Closures | ⚪ |
| Parameter names and types in signatures | ✅ |
| Parameter defaults | - |
| Annotated returns in signatures | ✅ |
| Inferred return types | - |
| User calls resolved to definitions | 🟡 |
| Library calls resolved to definitions | ❌ |
| Internal imports (file edges) | ✅ |
| Re-exports (`pub use`) | ⚪ |
| Trait implementations | 🟡 |
| Handler references in `.route(...)` | ✅ |
| Route path literals (`"/cart/add"`) | ❌ |
| Extractor-based dependency injection (`FromRequestParts`) | 🟡 |
| Template file discovery (`.html`) | 🟡 |
| Template symbols and render links | ❌ |
| Convention entry-point hints | ⚪ |
| Test discovery | 🟡 |
| Dead-code candidates | ✅ |

### Axum

Source: [`rust/axum`](rust/axum/). Paths are relative to that root; every query ran against the archive copy.

| Feature | Expected from source | Actual MCT result | Status |
| --- | --- | --- | --- |
| Constants | `DECLINED_CARD` in `checkout.rs` | `get_file_skeleton` of `src/checkout.rs` prints `pub const DECLINED_CARD: &str = "4000000000000002";` first | ✅ |
| Functions and signatures | `place_in(conn, user, address_id, card, key, coupon) -> Result<i64, StoreError>` | `find_symbol place_in` returns one `function` at `src/checkout.rs:29` with the full signature (long ones are cut with `…`); the skeleton keeps every parameter of `place_order` | ✅ |
| Structs, fields, aliases, modules | `AppState`, its fields, `type Fields`, `mod account;` | `list_symbols src/web/mod.rs` returns a `module` row for the file, `module` rows for `account`, `admin`, `orders` and `shop`, `type_alias Fields`, `struct AppState` and `field` rows (`db`, `templates`, `mail_dir`) | ✅ |
| Methods | `StoreError::new` and `StoreError::field` | `find_calls place_in` resolves `new` to `src/db.rs:13 in StoreError`; `field` is `ambiguous` between `src/db.rs:9` and `:20`, both in `StoreError` (the two are a struct field and an associated function with the same name) | ✅ / 🟡 |
| Calls | `place_in` calls `quote`, `lines`, `adjust`, `addresses`, `user_owner` | 32 calls. Project functions resolve (`declared`, or `name` for `one`); `Ok` and `Err` are `external`; `iter`, `any` and `is_empty` are `unresolved`; `get` resolves `ambiguous` to a test helper `Client::get` in `tests/storefront.rs` | 🟡 |
| Callers | `inventory::adjust` is called by `place_in`, `restock`, `cancel`, `approve` and the seed `catalog` | `find_callers adjust` lists exactly those five, all `resolved` | ✅ |
| Call path | `place_order` to `adjust` | `find_path` returns two resolved hops through `place_in` | ✅ |
| Imports | `lib.rs` declares every module | `get_dependency_graph src/lib.rs` returns 16 nodes at depth 1 or more; the checker asserts the edge `src/lib.rs` to `src/web/mod.rs` | ✅ |
| Re-exports | `pub use db::{Db, StoreError}` in `lib.rs` | Not queried: `find_references Money` resolves the imports of `models.rs` directly, not through `lib.rs` | ⚪ |
| Handler wiring | `.route("/cart/add", post(shop::cart_add))` | `find_references cart_add` returns one `references` row from `router` at `src/web/mod.rs:107`, `resolved` to `src/web/shop.rs:131`; `find_references create_coupon` returns the `router` reference `resolved` to the handler `src/web/admin.rs:147` and the handler's call `resolved` to `src/promotions.rs:77` (same name, two functions, told apart); `change_password` behaves the same; `find_references deliver_confirmation` returns the call from the `checkout` handler, `resolved`; `find_references deliver` returns the calls from `recover`, `deliver_confirmation` and the concurrency test, all `resolved` to `src/confirmation.rs`, and `find_references enqueue` returns the call from `place_in` (the record written in the purchase transaction) | ✅ |
| Route literals | `/cart/add` in `web/mod.rs`, `layout.html` and `macros.html` | `find_references /cart/add` returns nothing | ❌ |
| Trait implementations | `impl FromRequestParts<AppState> for Ctx`; `impl Display`, `Error`, `From<rusqlite::Error>` for `StoreError` | `type_hierarchy StoreError` lists `implements` rows for `Display`, `Error` and `From`, all `external`; `type_hierarchy Ctx` lists `FromRequestParts` as `unresolved`, and `find_references FromRequestParts` returns the import and the impl, both `unresolved` | 🟡 |
| Extractor injection | Handlers take `ctx: Ctx` as a parameter | The parameter type shows in signatures; no query connects a handler to its extractor impl | 🟡 |
| Templates | 18 `.html` templates, `get_template("cart.html")` through a name table | 12 are indexed with module and element rows, 6 fail with `SyntaxError` on `{% %}` constructs and have no rows; `find_references cart.html` returned nothing on the earlier snapshot (not repeated on the final one) | 🟡 / ❌ |
| Convention entry points | `main`, route handlers | Not read: the output of `find_dead_code` was inspected only for its candidates | ⚪ |
| Dead code | No unused function | The first snapshot reported one actionable candidate (`is_customer`, a true positive); the final tree reports `detected: 0`, including the new handlers, because `.route(...)` references them | ✅ |
| Tests | 33 `#[test]` and `#[tokio::test]` functions in `tests/storefront.rs` | `find_tests tests` returns 69 entries on `46ae7838` with the indexing test and its helpers (60 on `ab6a9f85`, 57 on `79274b81` with 32 tests, 45 on `a4fdde47` with 24 tests, 41 on `415e6ba1` with 20), including the helpers (`Fixture`, `Client` methods, `encode`, `mail_file`, `leftovers`) | 🟡 |
| Parse failures | Templates are Jinja, not plain HTML | `init` reports six HTML `SyntaxError`s (see above); Rust files all parsed | ❌ |

Tool gaps are kept apart from application defects. No indexing result above is an application defect. Application defects found while preparing the final candidate were fixed in the app, not listed as tool gaps: text links and a checkbox under 30 px in the browser sweep, and a coupon date such as `2030-02-31` accepted because SQLite `date()` normalizes it (now compared by round trip), both covered by the README and `managers_administer_coupons_and_policies`. The independent review of `c040fd14` then found four more application defects, fixed in `a4fdde47` and not tool gaps: a stale account-cart line kept when its stock fell to zero at login, a failed `COMMIT` that could leave a transaction open on the reused connection, database failures shown as empty pages or 404s, and a lost confirmation file after a committed order; each has a regression test. The final review of `7e20408e` found that confirmation recovery still was not durable (a retry record written after the commit, a torn file trusted by existence, a stale pending row never cleared), fixed in `79274b81` with eight more tests; this too is an application defect, not a tool gap. The review of `d0bb1d72` found a last gap (a file that already matched was trusted as durable, so a retry after a failed directory sync could clear the retry row); it is an application defect too, fixed in `ab6a9f85` with a regression test that injects the sync failure, and not a tool gap. The contract review of `21fc3134` found that the coupon form accepted a percent of 101, a usage limit of 0 and a date such as 2030-13-01 in the browser; the client rules now follow `promotions.rs` and `tests/client-rules.mjs` checks them. That review also required the per-example isolated indexing test (`tests/indexing.rs`), added in `2ecc4605`; both are application and test gaps, not tool gaps. The review of `b0d97226` found that the client rules did not trim the coupon code and date as the server does, and that the indexing test lacked a global shadowed by a parameter and a local; both are fixed in `46ae7838` (the shadowing rows come from a fixture written only into the temporary copy, because production Rust has no such pair). The tool reports a parameter and a local as the same kind `variable` and does not report a use of the global as a reference; the test asserts both as they behave today.

Gaps for the maintainers: Jinja and MiniJinja control tags make some `.html` files fail the HTML parser, router path literals and `post(handler)` wiring as endpoint entries, trait impls against traits from other crates (Axum's `FromRequestParts` is `unresolved`), and calls on std and crate types. Not probed: closures, locals, `pub use` re-exports, macros (`params!`, `json!`), generics bounds, and `find_references` on handler names beyond `cart_add`. Evidence limits: one fixture, `mct-cli 0.4.0`, indexer and query API only; the checker's `PASS axum` asserts only one `find_callers` row and one dependency edge.

### Rust tool coverage

| Native tool and scope | Axum |
| --- | --- |
| `get_file_skeleton` · Rust file | ✅ |
| `find_files` · source and template catalogue rows | 🟡 |
| `find_symbol` · named function | ✅ |
| `list_symbols` · Rust module file / HTML template | ✅ / 🟡 |
| `find_calls` · ordinary outgoing call | 🟡 |
| `find_callers` · ordinary incoming call | ✅ |
| `find_references` · handler / endpoint literal / template name | ✅ / ❌ / ❌ |
| `get_dependency_graph` · crate root | ✅ |
| `find_path` · service call chain | ✅ |
| `type_hierarchy` · trait impls | 🟡 |
| `find_tests` · test discovery by path | 🟡 |
| `find_dead_code` · whole project | ✅ |
| `get_indexing_status` · totals and parse failures | ✅ |

`find_files` was run only as `mct-cli files --category source` (total 46 on `46ae7838`: 23 Rust, 18 templates, 2 Markdown, one CSS, one JavaScript; 43 on `a4fdde47`); its template rows were not read. Not run for this framework: `build_context_pack`, `impact_analysis`, `get_project_overview`, `search_symbols_like` and `batch` (⚪).

## Go

### Gin

Source: [`go/gin`](go/gin/). Paths are relative to that root; every query ran against a temporary archive copy with its own `.mct-index`, never a live worktree. Fixture: Gin 1.12.0, `modernc.org/sqlite` 1.64.0, packages `models`, `store` (with `exports.go` as the re-export module) and `web` with 18 `html/template` files, plus `internal/store/scope_fixture.go` written only into the copy by `tests/indexing_test.go`. Snapshot of the corrected candidate on mct-cli 0.4.0: 64 files indexed, 1767 symbols (Go 1625, JavaScript 41, HTML 13 files with 26 symbols), 13 of the 18 templates parsed and 5 failing; the full checker passed 74 cases with no failure (earlier candidates: 1665 and 1709 symbols, same 64 files and 74 passes). One observed drift: after a closure was added to `New`, the call row to `errorPage` reports evidence `name` instead of `declared` (still `resolved`); the exact-row test asserts the current row.

Reproduce: extract `git archive <sha> examples` into an empty directory; from `examples/go/gin` run `MCT_CLI=<mct-cli> go test ./tests/` (the exact-row assertions below); from `examples/library-indexing` run `python3 -I check.py <mct-cli>` (all cases, `PASS gin` among them); for ad hoc queries use `mct-cli --root <copy>/examples/go/gin init` and `call --tool <tool> --args '<json>'`.

| Feature | Expected from source | Actual MCT result | Status |
| --- | --- | --- | --- |
| Files | Go files in three packages, 18 templates, assets | Go files, CSS, JS, markdown and images are indexed; `init` reports 5 issues, all templates | ✅ |
| Skeleton | `inventory.go` has `Adjust`, `Restock`, `SetPrice` | `get_file_skeleton` prints "3 top-level symbol(s)" with bodies collapsed | ✅ |
| Functions and signatures | `Adjust(q Querier, productID, delta int64, reason, reference string) error` | `find_symbol Adjust`: `internal/store/inventory.go,6,1,go,function,Adjust,store,,"func Adjust(...) error"` | ✅ |
| Methods and receivers | `(d *DB) Tx`, `(a *App) catalog` | `Tx` is a `method` of `DB` at `db.go:99`; `catalog` a `method` of `App` at `shop.go:50` | ✅ |
| Types and interfaces | `Querier`, `StoreError` | `find_references StoreError` returns resolved rows from `Reject`, `FieldError`, `internal`, `fieldOf`, `fail`; the `Exec` call on `Querier` resolves to `internal/store/db.go:23 in Querier` | ✅ |
| Type aliases | `type User = models.User` in `exports.go` | `find_symbol User` returns two rows: the `struct` in `models.go:44` and a `type_alias` in `exports.go:8`; the skeleton lists the aliases; no reference links the alias to its target | ✅ / 🟡 |
| Calls and callers | `Adjust` is called by `PlaceOrder`, `Restock`, `CancelOrder`, `DecideReturn`, `seedCatalogRows` | `find_callers Adjust` lists exactly those five, `resolved`, `declared`; `Sprintf` is `external` | ✅ |
| Method calls | `user.IsMember()` | `find_references IsMember` resolves to `internal/models/models.go:50 in User` | ✅ |
| Shadowing | global `scopeLimit`, a parameter, a local, a use of the global | `constant`, then `variable` rows with parents `paramShadows` and `localShadows`; `find_references scopeLimit` returns nothing for the use | 🟡 |
| Imports | `web` imports `store` and `gin` | `get_dependency_graph internal/web/server.go` lists only external imports and `edges[0]`; no edge to `internal/store` | ❌ |
| Test discovery | Go `Test*` functions and helpers in `_test.go` | `find_tests path=internal` lists the test functions and also helpers (`seeded`, `count`) with reason `path`; `find_tests symbol=Adjust` returns `TestReturnsRefundProRataMinusFeeAndRestock` at depth 2, `likely` | ✅ / 🟡 |
| Gin routes | `r.POST("/cart/add", a.csrf, a.cartAdd)` | `find_symbol /cart/add` finds nothing; `find_calls New` lists `GET`, `Use`, `Static`, `NoRoute` as `unresolved` calls (Gin types are external) | ❌ |
| Handlers and middleware | `a.cartAdd`, `a.csrf` passed as method values | `find_references` and `find_callers` for `cartAdd` and `csrf` return nothing, so they look unused | ❌ |
| Templates | 18 files; `{{template "card" ...}}` links | 13 parse as HTML: a `module` row and a few `element` rows (`order.html`: `module,order,1,23`, `element,{{$name}},18,18`; `layout.html`: `module,layout,1,46`, `element,nav,17,37`). The other 5 (`admin-promotions`, `catalog`, `parts`, `checkout`, `cart`) fail with `SyntaxError` and have no rows | 🟡 |
| Template links | `{{template "card"}}` and template names | `find_references order.html` and `find_references card` return nothing; no template edge exists | ❌ |

The earlier statement that Go templates "fail the HTML parser" categorically was wrong: 5 of 18 fail. Prior framework rows (Axum and the others) are unchanged.

| Tool \ scope | Go functions | Methods | Types and aliases | Calls | Routes | Middleware | Templates | Tests |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `find_symbol` | ✅ | ✅ | ✅ | - | ❌ | ❌ | ❌ | ✅ |
| `get_file_skeleton` | ✅ | ✅ | ✅ | - | - | - | - | - |
| `find_calls` / `find_callers` | ✅ | ✅ | - | ✅ | ❌ | ❌ | - | - |
| `find_references` | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ | - |
| `get_dependency_graph` | - | - | - | - | - | - | - | - |
| `list_symbols` | ✅ | ✅ | ✅ | - | - | - | 🟡 | ✅ |
| `find_tests` | - | - | - | - | - | - | - | ✅ / 🟡 |

The dependency graph row is `-` for every scope because it returned only external imports. The exact-row assertions are in [`go/gin/tests/indexing_test.go`](go/gin/tests/indexing_test.go), including the observed absences.

| Visual check (Obscura CDP) | Widths (CSS px) | Result |
| --- | --- | --- |
| Guest `/`, a product, `/cart`, `/login`, `/register`, `/membership` | 360, 768, 1024, 1440, 1920 | 30 of 30 without page-wide overflow |
| Membership decline, Favorites server rejection, client rejections and corrections on three pages | 360 | error, summary, `aria-invalid` and focus shown, then cleared on edit |
| Return form with blank and selected lines, restock 100 and 100001, a stale return decision (Obscura, fresh data) | 360 | client message, summary and focus as expected; server re-rendered the returns page with the summary |
| Signed-in checkout, other admin pages | - | not measured in a browser |

## MCT tool coverage

Each matrix row names one native tool. In rows with two scopes, cells show the ordinary result first and the framework result second. A check in an ordinary call row establishes that the tool found that particular call. Framework rows test different relationships. Every column uses the storefront linked in its language section. Angular uses the final integration snapshot and all other columns use the frozen storefront snapshot.

| Native tool and scope | Angular | Astro | Express | Next.js | Nuxt | React | Svelte | Vue | Django | Flask |
|---|---|---|---|---|---|---|---|---|---|---|
| `get_file_skeleton` · indexed source file / page, component or template | ✅ / 🟡 | ✅ / 🟡 | ✅ / ❌ | ✅ / ✅ | ✅ / 🟡 | ✅ / ✅ | ✅ / ❌ | ✅ / 🟡 | ✅ / ❌ | ✅ / ❌ |
| `find_files` · source and companion catalogue rows | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `get_file_tree` · companion directory entries | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `find_symbol` · named declaration | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `list_symbols` · source file and parent directory / page, component or template | ✅ / 🟡 | ✅ / 🟡 | ✅ / ❌ | ✅ / ✅ | ✅ / 🟡 | ✅ / ✅ | ✅ / ❌ | ✅ / 🟡 | ✅ / ❌ | ✅ / ❌ |
| `search_symbols_like` · scoped ranked name match | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `find_calls` · ordinary outgoing call / explicit server render or data fetch | ✅ / - | ✅ / - | ✅ / 🟡 | ✅ / - | ✅ / 🟡 | ✅ / - | ✅ / - | ✅ / - | ✅ / 🟡 | ✅ / 🟡 |
| `find_callers` · ordinary incoming call | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `find_symbol` and `find_references` · library plugin method and its call (jQuery `jQuery.fn`) | - | - | ✅ / 🟡 | - | - | - | - | - | - | - |
| `find_callers` and `find_references` · jQuery AJAX call joined to the route handler declared in the same file (`stockLevel`) | - | - | ✅ | - | - | - | - | - | - | - |
| `find_callers` and `find_references` · Axios call joined to the same handler (`stockLevel`, second caller) | - | - | ✅ | - | - | - | - | - | - | - |
| `find_callers` and `find_references` · `XMLHttpRequest` `xhr.open` call joined to the route handler declared in the same file (`health`) | - | - | ✅ | - | - | - | - | - | - | - |
| `find_callers` · jQuery `$.get`, `jQuery.get`, `$.getJSON` and `$.ajax` calls joined to five Express handlers (`list`, `create`, `show`, `update`, `remove`) in a synthetic fixture (Item 93) | - | - | ✅ | - | - | - | - | - | - | - |
| `find_callers` · valid jQuery calls not read: `$.ajax(url, settings)` and `$.get({ url })` give no caller (Item 93) | - | - | ❌ | - | - | - | - | - | - | - |
| `find_references` · library namespace call (Lodash `_.map`) classified `external` | - | - | ✅ | - | - | - | - | - | - | - |
| `find_callers` and `find_calls` · `lodash-es` namespace-object calls in a resolver fixture classified `external` (Item 95) | - | - | ✅ | - | - | - | - | - | - | - |
| `find_callers` · named and per-method `lodash-es` calls: `unresolved`, not `external` (Item 95, no project `lodash-es.js` indexed) | - | - | ❌ | - | - | - | - | - | - | - |
| `find_calls` · call on a project module named `lodash.js` or `lodash-es.js`: `external` (false positive, Item 95, target excluded; confirmed indexed, Item 99) | - | - | ❌ | - | - | - | - | - | - | - |
| `find_calls` · call on an indexed project module named `helpers.js`: `ambiguous` among four definitions, not linked to the imported file's `map` (Item 99) | - | - | ❌ | - | - | - | - | - | - | - |
| `find_calls` and `get_dependency_graph` · npm named `lodash-es` import linked to an indexed project `lodash-es.js` (false link, Item 99) | - | - | ❌ | - | - | - | - | - | - | - |
| `find_references` · library namespace call (Underscore `_.reduce`) classified `external` | ✅ | - | - | - | - | - | - | - | - | - |
| `find_calls` and `find_callers` · Underscore object aliases (`U.map`) in a resolver fixture classified `external` (Item 96) | ✅ | - | - | - | - | - | - | - | - | - |
| `find_calls` · TypeScript `import U = require()` alias: linked by name to a project method, not `external` (Item 96) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_calls` · aliased function import (`collect()`): `unresolved`, not `external` (Item 96) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_calls` and `find_callers` · call on an indexed project `helpers.js` with an arrow-property `map`: no `map` symbol, linked by name to `List.map` (false link, Item 103) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_calls` and `find_callers` · same call, method-shorthand `map`: `ambiguous` with `List.map`, not linked to the imported file (Item 103 control) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_references` · library namespace call (GSAP `gsap.from`) classified `external` | - | - | - | - | - | - | ✅ | - | - | - |
| `find_calls` and `find_references` · GSAP 2 alias member calls in a test control classified `external` (Item 94) | - | - | - | - | - | - | ✅ | - | - | - |
| `find_calls` · GSAP 2 alias constructors in a test control: `unresolved`, not `external` (Item 94) | - | - | - | - | - | - | ❌ | - | - | - |
| `find_calls`, `find_callers` and `find_references` · call on a project module named `gsap.js`: `external` (false positive, Item 97) | - | - | - | - | - | - | ❌ | - | - | - |
| `find_calls` · call on a project module named `helpers.js`, alone in the index: `resolved` by name (Item 97 control) | - | - | - | - | - | - | ✅ | - | - | - |
| `find_references` and `get_dependency_graph` · npm `gsap` import linked to a project `gsap.js` (false edge, Item 97) | - | - | - | - | - | - | ❌ | - | - | - |
| `find_calls`, `find_callers`, `find_references` and `get_dependency_graph` · npm `@angular/core` import linked to a project `core.js` (false link, Item 106) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_calls`, `find_callers`, `find_references` and `get_dependency_graph` · explicit `./core.js` import linked to it (Item 106 control) | ✅ | - | - | - | - | - | - | - | - | - |
| `find_calls` · `@angular/core` call with no project `core.js`: `unresolved`, not `external` (Item 106 control) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_calls`, `find_callers`, `find_references` and `get_dependency_graph` · npm `@angular/core/rxjs-interop` import linked to a project `rxjs-interop.js` (false link, Item 108) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_calls`, `find_callers`, `find_references` and `get_dependency_graph` · explicit `./rxjs-interop.js` import linked to it (Item 108 control) | ✅ | - | - | - | - | - | - | - | - | - |
| `find_calls` · `@angular/core/rxjs-interop` call with no project `rxjs-interop.js`: `unresolved`, not `external` (Item 108 control) | ❌ | - | - | - | - | - | - | - | - | - |
| `find_references` · Modernizr gate helper call from an `.astro` script / `Modernizr` feature read | - | ✅ / ❌ | - | - | - | - | - | - | - | - |
| `find_references` · Modernizr method call (`addTest`, `on`, `mq`, `prefixed`) in a test control classified `external` | - | ✅ | - | - | - | - | - | - | - | - |
| `find_calls`, `find_callers`, `find_references` and `get_dependency_graph` · npm named `build` import from `modernizr` linked to a project `modernizr.js` (false link, Item 110) | - | ❌ | - | - | - | - | - | - | - | - |
| `find_calls`, `find_callers`, `find_references` and `get_dependency_graph` · explicit `./lib/modernizr.js` named import linked to it (Item 110 control) | - | ✅ | - | - | - | - | - | - | - | - |
| `find_calls` · npm named `build` call with no project `modernizr.js`: `unresolved`, not `external` (Item 110 control) | - | ❌ | - | - | - | - | - | - | - | - |
| `find_calls` · `Modernizr.build` on the npm default import: `external` (Item 110) | - | ✅ | - | - | - | - | - | - | - | - |
| `find_calls` · `Modernizr.build` on a project `./lib/modernizr.js` default import: `external` (false positive, Item 110) | - | ❌ | - | - | - | - | - | - | - | - |
| `find_references` and `get_dependency_graph` · `import { build as compile } from "modernizr"` linked to a project `compile` in `modernizr.js` (false link, Item 111) | - | ❌ | - | - | - | - | - | - | - | - |
| `find_calls`, `find_callers` and `find_references` · the aliased npm call linked to a project `build` in `modernizr.js` (false link, Item 111) | - | ❌ | - | - | - | - | - | - | - | - |
| `find_references` and `get_dependency_graph` · npm import rows and file edge with the project file named `flags.js`: no link (Item 111 control) | - | ✅ | - | - | - | - | - | - | - | - |
| `find_references` · ordinary incoming call / URL, endpoint or component | ✅ / ❌ | ✅ / ✅ | ✅ / 🟡 | ✅ / 🟡 | ✅ / ❌ | ✅ / 🟡 | ✅ / 🟡 | ✅ / 🟡 | ✅ / 🟡 | ✅ / 🟡 |
| `get_dependency_graph` · source module / component, template or route module | ✅ / ✅ | ✅ / ✅ | ✅ / 🟡 | ✅ / 🟡 | ✅ / ❌ | ✅ / ✅ | ✅ / 🟡 | ✅ / 🟡 | ✅ / 🟡 | ✅ / 🟡 |
| `find_path` · ordinary call / route, render or page linkage | ✅ / ❌ | ✅ / ✅ | ✅ / ❌ | ✅ / 🟡 | ✅ / ❌ | ✅ / ✅ | ✅ / ❌ | ✅ / ❌ | ✅ / ❌ | ✅ / ❌ |
| `build_context_pack` · declaration, source and related symbols | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `get_project_overview` · scoped module digest | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `impact_analysis` · caller and reference summary | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `find_tests` · test discovery by path | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `get_indexing_status` · indexed file and symbol totals | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

The five status definitions at the start of this report also apply here. In the framework scope of `find_calls`, `-` means the fixture has none of the explicit EJS, Django, Jinja or Nuxt calls selected for this row. Astro and React component rendering is measured in the reference and path rows. That scope is 🟡 where the tool emits the call name with an unresolved target. The `find_tests` row verifies test discovery under the requested path. Its results can include helpers and do not establish which test covers a symbol.

The tool names came from `discover_tool_categories` and the input contracts from `get_tool_schema` on the fingerprinted MCT CLI 0.4.0. CLI invocation is `mct-cli --root "$root" call --tool TOOL --args ARGUMENTS`. The [tool replay](#mct-tool-replay) provides exact scoped inputs and the native output format for each case. The registry also advertises `hybrid_search_like`, `semantic_search`, `type_hierarchy`, `diff_impact`, `find_dead_code`, `find_duplicate_code`, `batch` and deprecated aliases `search_symbols` and `hybrid_search`. The [Svelte follow-up](#svelte-follow-up) exercises those optional queries on SvelteKit. Other frameworks did not get this optional replay. `reindex` is a maintenance operation. The audit exercises direct CLI queries rather than MCP transport or attention-mode discovery.

### Ordinary tool controls

Each row identifies the queried declaration and its call site and target. `find_symbol` and `search_symbols_like` returned the caller at the stated definition. `list_symbols` returned it for the file and returned a symbol page for the parent prefix. The 100-row directory limit can omit the selected declaration. For example, Express returned the first 100 of 474 symbols under `src/domain`, with `restock` available in the file-scoped result. `find_calls` returned the resolved call site, and `find_callers` and `find_references` returned the occurrence when scoped to the call-site file. `find_path` confirmed one resolved hop. `build_context_pack` returned the scoped definition and source with related symbols, `get_project_overview` returned a capped module digest, and `impact_analysis` reported callers and references for the target. `get_dependency_graph` returned a module node and depth-one dependencies. Use the framework evidence below to identify which edges reflect a framework convention.

| Storefront | Caller definition and call line | Resolved target | Skeleton declarations | Indexed files / symbols |
|---|---|---|---:|---:|
| Angular | `src/app/core/cart.service.ts:43` `add`, call at 48 | `load` in the same file at 34 | 3 | 97 / 1,328 |
| Astro | `src/pages/api/favorites.ts:8` `POST`, call at 19 | `src/lib/catalog.ts:174` `setFavorite` | 1 | 75 / 875 |
| Express | `src/domain/catalog.js:149` `restock`, call at 163 | `src/domain/inventory.js:8` `moveStock` | 10 | 64 / 981 |
| Next.js | `lib/catalog.ts:117` `listProducts`, call at 118 | `withImages` in the same file at 54 | 19 | 69 / 907 |
| Nuxt | `server/lib/pricing.ts:59` `joinPlan`, call at 78 | `server/lib/payments.ts:6` `chargeCard` | 12 | 107 / 1,017 |
| React | `server/catalog.ts:191` `restock`, call at 199 | `moveStock` in the same file at 151 | 14 | 67 / 1,017 |
| Svelte | `src/routes/+page.server.js:5` `load`, call at 17 | `src/lib/server/products.js:11` `listProducts` | 2 | 71 / 761 |
| Vue | `server/catalog.js:148` `restock`, call at 162 | `server/inventory.js:8` `moveStock` | 10 | 79 / 1,024 |
| Django | `products/inventory.py:34` `restock`, call at 37 | `_move` in the same file at 40 | 6 | 110 / 1,273 |
| Flask | `store/views/catalog.py:43` `product_detail`, call at 44 | `detail_page` in the same file at 47 | 7 | 73 / 1,170 |

For cross-file controls in Astro, Express, Nuxt, Svelte and Vue, supplying the destination file as `path` to `find_callers` and `find_references` yielded an empty result for the tested occurrence. Using the source file of the occurrence, or omitting the filter, recovered it. `find_path` scopes both endpoint definitions independently with `from_path` and `to_path`.

`get_file_skeleton` returned collapsed declarations from a single indexed file. It rejected the corresponding parent directory in every fixture and directed the caller to `list_symbols`. The latter returned a prefix-scoped list. Skeleton counts and symbol counts differ because lists can include the file module, nested declarations and other indexed symbols. `find_files` returned a metadata row for each requested source and companion. `get_file_tree` showed the companions in their directories without asserting parser coverage. Scoped `find_tests` reported 40, 12, 18, 6, 23, 16, 24 and 37 matches in the JS/TS column order, plus 12 in Django’s `products/tests.py` and 77 under Flask’s `tests`.

### Framework tool controls

The companion counts below are **top-level skeleton declarations / listed symbols**. The framework queries select the literal URL or component name, the importing module and a specific pair of path endpoints. A component, import or handler reference only supports the relationship identified by its returned kind.

| Storefront | Companion file and result | Framework query result |
|---|---|---|
| Angular | `src/app/shared/header.component.html:1` yielded 1 / 2, including the opening `<div` declaration. `src/app/pages/catalog.component.html` yielded no symbol rows and failed the skeleton precondition after its parse error. | `get_dependency_graph` showed the edge from `src/app/shared/header.component.ts:14` to its HTML companion. A scoped `find_references` lookup for `header.component.html` returned no rows. The `/cart` lookup returned no references for the link in `src/app/shared/header.component.html:92`. `find_path` found both endpoints but no edge chain from `routes` in `src/app/app.routes.ts:5,18–20` to `CartComponent`. |
| Astro | `src/components/ProductCard.astro:6` yielded 1 / 5. The skeleton printed the frontmatter `interface Props` and omitted template markup. | `find_references` returned a resolved `renders` row and `find_path` confirmed `index → ProductCard` from `src/pages/index.astro:38` to `src/components/ProductCard.astro:1`. The dependency graph also returned the import edge. |
| Express | `views/products/index.ejs:1` appeared as catalogue category `other` with an unregistered extension. There were no symbol rows and the skeleton precondition failed. | `src/routes/products.js:6` produced a resolved `imports` reference and a dependency edge to the controller module. The path from `productsRouter` to `showProduct` at the registration in `src/routes/products.js:15` was absent, and the route URL `/products/:slug` returned no references. `src/controllers/products.js:34` produced an unresolved `render` call for `products/index`. At line 44 the call through the export barrel appeared unresolved and there was no `showProduct → getProduct` call path. The direct `restock → moveStock` control resolved. |
| Next.js | `app/products/page.tsx:16` yielded 3 / 12, including the page function and metadata declaration. | `/products` from `app/page.tsx:48` had no reference rows or path to `ProductsPage`. The separate JSX control in `app/page.tsx:64` reached `ProductCard` in `components/ProductCard.tsx:6`. The scoped reference query also returned a resolved render row at line 64 and an ambiguous row for the named import. The module dependency graph showed the component import. |
| Nuxt | `app/pages/index.vue` yielded 3 / 4 from the script surface, including `const route = useRoute()`. | `find_calls` returned an unresolved `useFetch` at `app/pages/index.vue:3`. The `/api/products` lookup was empty. The page dependency graph contained its root node and no edges, and `find_path` found no path to the indexed endpoint module `server/api/products.get.ts`. |
| React | `src/pages/ProductDetail.tsx:11` yielded 2 / 15, with the function signature in the skeleton. | For `src/App.jsx:16,31`, references included resolved `imports` and `renders` rows and a named import row with two candidates. The dependency graph showed the module import. The reference-mode path confirmed the render edge to `ProductDetail:11`. The tested `find_calls` query for `App` did not return this render edge, which is an expected distinction between relation kinds. |
| Svelte | `src/routes/+page.svelte` appeared as catalogue category `other` with an unregistered extension. There were no symbol rows and the skeleton precondition failed. | `find_references` returned the imported helper and resolved call at `src/routes/+page.server.js:17`. The dependency graph also reached `src/lib/server/products.js`. The route-to-component path returned `No symbol named '+page'` because the SFC endpoint was unavailable. The [Svelte follow-up](#svelte-follow-up) found normal JS handler-to-service paths and no page or API convention edges in the tested scopes. |
| Vue | `src/views/ProductView.vue` yielded 4 / 5 from the script surface, including the `defineProps` declaration. | `src/router/index.js:10` produced a resolved import reference and a dependency edge to `ProductView.vue`. The lookup on `/products/:slug` returned no references. The `routes` declaration at line 5 had no path to the component. |
| Django | `products/templates/products/detail.html:1` was catalogued and had a parse diagnostic at line 15. There were no symbol rows and the skeleton precondition failed. | `products/urls.py:15` yielded a resolved reference to `products/views.py:43` and the URL module's dependency graph showed the view module. The reverse lookup from `products/models.py:53` produced no `products:detail` reference and no path from `get_absolute_url` to `product_detail`. `products/views.py:48` yielded an unresolved `render` call. |
| Flask | `store/templates/products/detail.html:1` was catalogued and had a parse diagnostic at line 27. There were no symbol rows and the skeleton precondition failed. | The scoped graph reported ordinary dependencies of `store/views/catalog.py`. The handler name had a resolved reference in a test. The `url_for` argument at `store/views/catalog.py:15` yielded no `products.product_list` reference and no `home → product_list` path. Line 60 yielded an unresolved `render_template` call. |

Representative output lines from the replay:

```text
# astro / framework-path
Confirmed path from `index` to `ProductCard`: 1 hop(s).
path[1]{hop,from,path,line,to,target,resolution,candidates}:
  1,index,src/pages/index.astro,38,ProductCard,src/components/ProductCard.astro:1,resolved,1

# nuxt / route-calls (selected row)
  app/pages/index.vue,3,39,javascript_typescript,index,calls,useFetch,1,unresolved,,0,

# svelte / companion-files (selected row)
  src/routes/+page.svelte,other,,3043,unknown: unregistered extension .svelte
```

A skeleton error of `source revision … is stale or not indexed` was returned for both unregistered files and HTML files with parse failures. The file catalogue, status diagnostics and scoped symbol list separate those cases in this run. Empty URL or route results with known endpoints indicate the sampled relationship was absent from the returned graph. An unavailable endpoint stops the reachability test earlier. The probes did not isolate a query implementation bug. They show specific extraction and resolution gaps, scope behavior and query preconditions.

### Svelte follow-up

The [replay](#svelte-follow-up-replay) runs 55 named CLI queries on two frozen SvelteKit fixtures and a separate temporary Git copy for the diff control. Output IDs use `store` for the storefront and `endpoints` for the endpoint fixture. Each output file starts with the native tool, its scoped arguments and the exit code.

| Source control | Native query and output ID | Expected artifact and observed output |
|---|---|---|
| Storefront `src/lib/server/index.js:14,21` → `src/routes/+page.server.js:1,16,18` | `find_references listCategories` and `favoriteIds` scoped to the home loader, `find_path` from `load` to each definition, `get_dependency_graph src/lib/server/index.js`. `store.{named-reexport,wildcard-reexport,named-path,wildcard-path,barrel-imports}` | Both bindings produce resolved import and call rows, to `src/lib/server/products.js:96` and `src/lib/server/favorites.js:29`. Both calls are one-hop paths and the barrel has dependency edges to both modules. |
| `vite.config.js:6` (storefront) and `:5` (endpoint fixture), inline `export default defineConfig(…)` | `list_symbols` for the file, `find_symbol default`, `find_references defineConfig` in the same file. `{store,endpoints}.default-{symbols,name,call}` | The default export yielded no standalone binding for this inline form. Only the module symbol is listed. The external `defineConfig` import and call are recorded unresolved. No local default consumer is exercised. |
| `src/routes/products/[id]/+page.server.js:6` (storefront) and `:7` (endpoint fixture) | `find_path load → findProduct` with the loader and service files pinned. `{store,endpoints}.detail-call` | One resolved call hop in each, to `src/lib/server/products.js:75` or `src/lib/server/db.js:12`. |
| `src/routes/api/products/+server.js:6` (storefront) and `:5` (endpoint fixture) | `find_path GET → listProducts`, `find_callers listProducts` scoped to the endpoint, `get_dependency_graph` on the endpoint file. `{store,endpoints}.api-{call,callers,imports}` | One resolved call hop to `src/lib/server/products.js:11` or `src/lib/server/db.js:7`. The caller and dependency queries corroborate the ordinary JS call and import. |
| `src/routes/products/[id]/+page.svelte` and its adjacent server loader, both fixtures | `find_files` and `list_symbols` on the SFC, `find_path load → +page` scoped to the loader and SFC. `{store,endpoints}.{detail-page-file,detail-page-symbols,page-target}` | SFC file listed as `other` with `unregistered extension .svelte`. No symbol rows. Exit 0 with `No symbol named '+page'` leaves the SFC graph endpoint unavailable, as for the home page's SFC. |
| `src/routes/+page.server.js`, the detail loader above, `src/routes/api/products/+server.js`, and `src/hooks.server.js` with `src/routes/+layout.server.js` | `find_path` scoped from the home loader to the detail loader and to `GET`, and from hook `handle` to layout `load`. `{store,endpoints}.{page-companion,api-target,hook-layout}` | The JS endpoint symbols are located, but exit 0 reports no confirmed or possible path within six hops. SvelteKit dispatches these entry points independently. The pairs probe graph reachability for the convention without assuming a direct source call. |
| Storefront `src/routes/+page.svelte:122` and `src/lib/components/ProductCard.svelte:15,33`. Endpoint fixture `src/routes/+layout.svelte:10` and `src/routes/+page.svelte:12`. | `find_references` with the literal `/` or the displayed dynamic product URL and SFC path. Separate `/api/products` lookup is root-scoped. `{store,endpoints}.{home-url,detail-url,api-url}` | Zero references for the source-backed page links. The API URL is derived from the endpoint filename. There is no client request literal for this endpoint in either fixture, so the empty API lookup checks the convention only. |
| `src/routes` and `src/hooks.server.js` in both fixtures | `find_dead_code` on both scopes. `{store,endpoints}.{route-hints,hook-hints}` | 17 and 4 route candidates respectively, including `load` and `GET`. The storefront hook `handle` and the endpoint fixture hook `handleError` are also candidates. No entry-point qualifier appears. The tool reports a zero-indexed-reference heuristic. Framework dispatch can still reach these declarations. |

The lazy-import and decorator dashes are fixture-level. Neither tree uses a runtime `import(…)` expression or a decorator in its storefront source. The `import(…)` type references in `src/app.d.ts` and JSDoc do not exercise lazy loading.

| Optional SvelteKit query | Status | Source-backed control and output |
|---|---|---|
| `hybrid_search_like` | 🟡 | Scoped to `src/lib/server/products.js`, the name query returned `listProducts:11`. The quoted `"This product does not exist."` returned the literal at `src/routes/products/[id]/+page.server.js:7`. The build reports lexical fallback without embeddings. `store.hybrid-{name,literal}` |
| `search_symbols`, `hybrid_search` | ✅ | Deprecated aliases returned the same scoped `listProducts` match as `search_symbols_like` and the lexical hybrid query. This tests alias parity on the audited build. `store.{search_symbols,search_symbols_like,old-hybrid,hybrid-name}` |
| `semantic_search` | ⚪ | Scoped query `filter and paginate products` against `src/lib/server/products.js` exited 0 with `this build has no embedding model`. Semantic matching needs a model-enabled build. `store.semantic` |
| `type_hierarchy` | ✅ | Parent lookup scoped to `src/lib/server/payments.js` confirmed `SimulatedGateway:17` → `PaymentGateway:7`. `store.hierarchy` |
| `find_dead_code` | ✅ | Returns scoped candidates for the route handlers and hooks described above. The separate entry-point-hint feature is absent from that output. `{store,endpoints}.{route-hints,hook-hints}` |
| `find_duplicate_code` | 🟡 | Four candidate groups under storefront `src` with `min_lines:4,min_tokens:20`, including similar query wrappers in `src/lib/server/cart.js` and `src/lib/server/favorites.js`. Scoped `src/routes` returned `no_groups` at both thresholds. The storefront reports `coverage_complete:false` with one whole-index CSS error. Endpoint fixture `+server.js` returned `no_groups` with complete coverage. `store.duplicate{,-short,-src}`, `endpoints.duplicate` |
| `diff_impact` | ✅ | Against `HEAD` in a temporary Git repository, changing one expression at `src/lib/server/products.js:18` identifies one changed file and one definition, `listProducts:11`, with 12 caller and reference rows including the home loader and API handler. The archive with no Git metadata exits 1 with `could not find repository`, an expected precondition failure. `diff.impact`, `store.diff-no-git` |
| `batch` | ✅ | Both source-known `find_symbol` subqueries return definitions from the home loader and API file. A URL deliberately passed as a symbol target yields `No symbol named '/'`. Intentionally omitting the required `name` yields a subquery argument error. The batch exits 0 and still returns subsequent results. `store.batch` |

The route rows separate missing graph edges between available JS symbols from missing SFC graph endpoints. No applicable Svelte cell in the two coverage matrices remains unverified. Semantic search is the remaining applicable blocker in the optional checks. See [coverage boundaries](#coverage-boundaries) for contracts outside the fixture probes.

## jQuery plugin in the Express storefront

Library-specific support in `mct-lang-js-ts` was inventoried from `crates/mct-lang-js-ts/src/libraries/` and its tests: jQuery plugins (`jQuery.fn`), the global-object libraries Lodash, Underscore, GSAP and Modernizr, and the Angular, Vue, React, Astro and Next.js extractors. The storefronts already cover the framework extractors. Lodash, Underscore, GSAP, Modernizr and jQuery were verified only in the standalone `library-indexing` fixtures, in no storefront. jQuery was the first one added to a storefront (Lodash is the second and Underscore the third, see the next two sections): `public/js/quantity-field.js` defines `$.fn.quantityField` (minus and plus buttons around quantity inputs, capped by the stock in `data-max`), loaded from the locally served `jquery` 3.7.1 on every page. Generic package imports were not counted as dedicated support, and no parser scope was changed.

| Probe | Command | Observed output (commit of this change, fresh `git archive` copy, own index) | Status |
|---|---|---|---|
| Plugin definition | `find_symbol quantityField` | `public/js/quantity-field.js,14,24,javascript_typescript,method,quantityField,jQuery.fn` | ✅ |
| Plugin call | `find_references quantityField` | `public/js/quantity-field.js,34,33,...,quantity-field,calls,quantityField,1,ambiguous,receiver,1,L14 in jQuery.fn`: one candidate, never `resolved`, because the receiver is a jQuery object | 🟡 |
| Helper call inside the plugin | `find_calls step` | `clamp` is `resolved,declared` (`L4`); `val`, `data` and `trigger` are `unresolved` | ✅ |
| `$(...)` and jQuery methods resolved to jQuery | `find_calls step` | Not linked: library calls stay `unresolved` (same limit as the matrix row "Library calls resolved to definitions") | ❌ |
| `$.ajax`/`$.post` endpoint join with an Express route (earlier state, kept) | not used | At the time of the plugin change the storefront had no jQuery HTTP call and its routers passed handlers as values, so the join was not exercised; superseded by the Item 89 rows below | ⚪ (historical) |

Reproduce: extract `git archive <sha> examples` into an empty directory; from `examples/javascript-typescript/express` run `npm ci`, `npm test` (22 tests, includes the served plugin and the `data-max` cap) and `MCT_CLI=<mct-cli> npm run test:index` (9 tests, exact rows above); from `examples/library-indexing` run `python3 -I check.py <mct-cli>` (75 `PASS`, including `PASS express-jquery`, no `FAIL`). For the browser flow run the seeded server as in the app README and `node tests/obscura-smoke.mjs <url> <digits>`: the smoke run ends with `quantity-field plugin steps, floors at 1 and caps at stock` and `all responsive and forms checks passed`. `init --force` on the archive copy without `node_modules` reported 65 files and 995 symbols (947 JavaScript/TypeScript in 41 files); the previous Express snapshot had 64 and 981. The earlier Express line references in this audit (for example `src/app.js:37–41`) belong to that earlier snapshot; the `static` mount for jQuery moved later lines in `src/app.js` by four. CLI provenance, historical binaries: the numbers and rows above were first taken with the installed `mct-cli 0.4.0` (SHA-256 `ed1aac8d14189f7519c84b42c58c1dfc929d84ae234d922965ec4753f922fe1b`, file dated 2026-12-10), a binary **without source attribution**, and replayed with a local dev build (SHA-256 `70360d2c748983dc0d7ec3d28e483bc3a73a1d65ebf6567c9433a1c306438294`) of an unpublished follow-up commit that differs from `9f8382e3` only in this audit file. Both fingerprints are kept as history, with the 22 `npm test`, 9 `test:index` and 75 `check.py` results and the 65 files / 995 symbols they produced. Neither binary is a reproducible control: the first has no source identity, and the second hash is specific to that machine, build path and unpublished commit. Reproducible control: the published source commit `e22242f20255ac9c6e932f9894ed5ae97630a8e3` (it contains the jQuery example) built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) gives `mct-cli 0.4.0`. An independent replay by the reviewer from that commit passed both checker cases (`express-jquery` among them), 22 app tests and the indexing tests. Replay with the Lodash change: the Express `test:index` jQuery test and `PASS express-jquery` in `check.py` still pass on a binary built from that archive (SHA-256 `2ccc7152b2616a4d3658f60e7b377c5a6e3e5efe478cd97c1e456a4537fc746a`, again path-specific and not a portable identity). The reviewer's binary fingerprint was not available from build artifacts, so none is cited. No authenticated build provenance exists for any of these binaries.

Limits: the pinned contract is the official [jQuery plugin guide](https://learn.jquery.com/plugins/basic-plugin-creation/), because Context7 was unavailable in this session; plugins added through `$.fn.extend({...})` or another alias of `jQuery` are not read; no MCT or MCP command touched a live checkout index.


Coordinates after the Item 89 follow-up (`capOf` added to the plugin, so lines moved; same rows otherwise): definition `public/js/quantity-field.js,23,24`, call `43,33` with `L23 in jQuery.fn`, and in `find_calls step` `clamp` is `resolved,declared` (`L12`, call at `20,16`) next to a new resolved `capOf` (`L6`, call at `19,17`); `val` and `trigger` stay `unresolved`. The first-measurement coordinates above are kept as history.

### jQuery AJAX call joined to an Express route (Item 89)

Registration inspected in `crates/mct-lang-js-ts/src/walker/http.rs` and the test `jquery_and_xmlhttprequest_use_an_endpoint` in `crates/mct-mcp-server/tests/http_join.rs`: a call on the object `$` or `jQuery` (`ajax` with a literal `url` and `method`/`type`, `get`, `getJSON`, `post`) is an HTTP *use* with a literal path (a template literal may end in one `${..}` segment, written `{}`); an Express-style `x.get("/path", ..., handler)` is a *route* only when its last argument is a plain name and the handler is exactly one top-level function declared in the same file. Everything else stays a plain call.

Storefront change: the product page gets an optional "Check stock now" button (`public/js/stock-check.js`, loaded after the quantity plugin). It calls the existing locked jQuery 3.7.1 with `$.getJSON(`/stock/${encodeURIComponent(slug)}`)` and the new read-only route `productsRouter.get("/stock/:slug", stockLevel)`, whose handler reuses `getProduct` (the same data the page renders). The handler is declared in `src/routes/products.js` rather than in the controller only because the join needs a same-file handler; no indexer code was touched. The server-rendered stock badge, the native POST `/cart/add` form (still validated server-side), the quantity-field plugin and keyboard use are unchanged; the button and a `role="status"` message are added by script, so without JavaScript nothing changes. On success the message and the plugin's `data-max` cap follow the live stock; on failure the message says the count above is the last one shown (page load or the last successful check; later changed by the Item 89 follow-ups below).

| Probe | Command | Observed output (fresh `git archive`, own index) | Status |
|---|---|---|---|
| Call joined to the route handler | `find_callers stockLevel` | `1 caller(s)`: `public/js/stock-check.js,5,12,javascript_typescript,checkStock,calls,stockLevel,1,resolved,declared,1,src/routes/products.js:16` | ✅ |
| Handler as a value, and the call | `find_references stockLevel` | the same `calls` row plus `src/routes/products.js,24,36,...,products,references,stockLevel,1,resolved,declared,1,L16` | ✅ |
| `$.getJSON` itself | `find_calls checkStock` | `getJSON` stays `unresolved`, `encodeURIComponent` is `external` | 🟡 (the join is the only resolved edge; the jQuery method has no definition) |
| Control: handler imported from a controller | `find_callers showProduct` after a `$.get(`/products/${s}`)` | `No caller(s)` (same-file limit) | ❌ |
| Controls, fresh archive plus a scratch `public/js/controls.js` | `find_callers stockLevel` | Only `$.ajax({ url: `/stock/${s}`, method: "GET" })` joins (`viaAjaxOptions,...,resolved`). Not joined: variable URL, `"/stock/" + s`, a hole that is not the last segment, `$.post` against the GET route, `$.ajax({ url, ...extra })`, `$.ajax("/stock/..")` with a string argument, an alias `jq.getJSON`, and the literal `"/stock/enamel-mug"` (a literal segment does not match the `{}` route) | ❌ for each unsupported form |

Behavior and reproduction. Fresh archive of `ec7be5ea78813a18f973d1c87f2001007ee6d206` `examples`; from `examples/javascript-typescript/express`: `npm ci` (0 vulnerabilities), `npm test` 24 of 24 (the new test reads `/stock/enamel-mug`, expects 404 for an unknown slug and for a POST, and checks the served script), `MCT_CLI=<mct-cli> npm run test:index` 11 of 11, `npx prettier --check .` clean. Obscura against a seeded disposable database (`npm run seed`, `PORT=4391 npm start`, `node tests/obscura-smoke.mjs http://127.0.0.1:4391 04681357`): the click showed `N in stock right now` equal to the badge, the cart form stayed `post`, a forced 404 (via `$.ajaxPrefilter`, a simulation of a failing request) showed `Could not check stock.`, and all responsive checks passed at 360 to 1920 px (an earlier `btn-sm` version failed the 32 px control check and was removed). A real JavaScript-disabled browser was not run; without JavaScript the button is simply absent. `python3 -I check.py <mct-cli>` from `examples/library-indexing`: 79 `PASS`, no `FAIL`. The full checker `scripts/unix/check.sh` (`RUSTUP_TOOLCHAIN=1.96.0`) ran in its own archive of the same commit: fmt ok, 3633 tests passed (36 ignored), clippy ok, eval no regressions (accuracy 1.000), `all checks passed`. Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from a `git archive` of `1fe174246ba71cc3969aa6da9656dd7c6f9341de` (indexer crates unchanged by this change), SHA-256 `ad497d19b73ad17806e0b64bb752316ca360e1d0b36f215a45224ddcd6a2e34c` (machine and path specific; no authenticated build provenance). The installed `mct-cli 0.4.0` (`ed1aac8d14189f7519c84b42c58c1dfc929d84ae234d922965ec4753f922fe1b`, no source attribution) gave the same rows and is kept only as history. Indexes lived only in extracted archive copies; no live checkout index or existing app database was used.

Follow-up after review (stock result handling). Two defects were fixed: `data-max="0"` was read by the plugin as "no cap", and the Add to cart button and badge kept their page-load state. Now `quantity-field.js` treats a missing or unreadable `data-max` as uncapped (unchanged for existing callers) and a cap of 0 as sold out (the stepper holds the value at 1), and each successful `/stock/:slug` result in `stock-check.js` sets the cap, disables or enables the native Add button, switches the `data-stock-badge` text and colour, lowers a too-large quantity to the new stock (`Only N in stock right now. Quantity set to N.`), and says `Out of stock right now.` at zero; text the user typed that is not a number is left for the server to validate, and a failed request still changes nothing. `tests/obscura-smoke.mjs` covers reduced cap (5 to 3), sold out (0), restock (0 to 4) and a field with no cap; the results are mocked at `$.getJSON` in the page, because the demo data cannot change stock during the run (the real `/stock` response is covered by `npm test`). Replay on a fresh archive: `npm test` 24 of 24, `npm run test:index` 11 of 11 with the moved plugin coordinates above, `check.py` 79 `PASS`, Obscura all checks passed, and `check.sh` in its own archive. Identity for this replay: `mct-cli 0.4.0` built the same way from a `git archive` of `1fe174246ba71cc3969aa6da9656dd7c6f9341de`, SHA-256 `e11c215c57cace9c851868d14cfc6e5247d8f69901b0d7b1c58662a2a6dad071` (the earlier `ad497d19...` binary was a different build of the same source; both are machine specific).

Second follow-up (failure message and concurrency). The failure text claimed the count came from page load, which was wrong after a successful refresh changed the badge; it now reads `Could not check stock. The count above is the last one shown.` and the badge, cap, Add button and quantity stay as the last successful result left them. `stock-check.js` also allows one request at a time: while it is pending, further clicks are ignored, the button carries `aria-disabled="true"` (it stays focusable) and the status says `Checking stock…`; `.always` clears both on success and failure, so a slower older answer cannot overwrite a newer one. The call shape is unchanged (`$.getJSON(`/stock/${encodeURIComponent(slug)}`)` in `checkStock`, still `find_callers stockLevel` to `public/js/stock-check.js,5,12`); the file's earlier lines did not move, so no MCT coordinate changed. New Obscura cases (mocked at `$.getJSON`): failure after a changed success keeps `4 in stock`, cap 4, enabled Add and the typed quantity; three rapid clicks send one request and the answer shown is that request's, then a later click sends a second one. The first-failure, live-success, reduced, sold-out, restock and no-cap cases remain.

Replay of the second follow-up (fresh archive of `33d654d6b35c521bba4320faddf0d407123e0d3f`): `npm test` 24 of 24, `npm run test:index` 11 of 11 with no coordinate change, `check.py` 79 `PASS`, Prettier clean, Obscura all checks passed, and `check.sh` passed in its own archive (3633 tests, clippy, eval accuracy 1.000). Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` from a `git archive` of `1fe174246ba71cc3969aa6da9656dd7c6f9341de`, SHA-256 `9b72a14db311947858eedd0887f15e3b882b9b613173fbf11d3bcdcfb4f99417` (machine and path specific). Indexes lived only in archive copies; the browser used a disposable seeded database.

Library-specific support still without a storefront. Inventory of `crates/mct-lang-js-ts/src/libraries/` and `walker/http.rs`: jQuery plugins (Express), Lodash (Express), Underscore (Angular), GSAP (Svelte), Modernizr (Astro) and the Angular, Vue, React, Astro and Next.js extractors all have a storefront probe now. Not represented by any storefront: the other jQuery HTTP forms (`$.get`, `$.post`, `$.ajax` with `type`), `XMLHttpRequest.open` and `axios.<method>` uses (the latter covered later by Item 90, next section), which the same HTTP walker joins and only the standalone fixtures or `http_join.rs` exercise (the storefronts use `fetch` or none); and the Modernizr methods `addTest`, `on`, `mq` and `prefixed` (named in the Modernizr section). Every other registered library has a storefront.

Limits: pinned contracts were read through the `ctx7` CLI (`/websites/api_jquery` for `jQuery.getJSON`, `/expressjs/express` v5.3.0 for `app.get`/`req.params`/`res.json`; the Context7 MCP tools were not available); the join covers one handler per file and one literal-or-trailing-hole path; `$.getJSON` itself is never linked to jQuery; the Obscura failure path is simulated.

## Axios call in the Express storefront (Item 90)

Registration inspected in `crates/mct-lang-js-ts/src/walker/http.rs` (`use_of`) and the test `axios_uses_its_method_name_and_fetch_its_options` in `crates/mct-mcp-server/tests/http_join.rs`: a call whose receiver is the plain identifier `axios` and whose property is an HTTP method name (`get`, `post`, ...) is an HTTP *use*, with the first argument as a literal path (a template literal may end in one `${..}` segment, written `{}`); further arguments such as a config object are ignored. The receiver is classified by name only: nothing resolves `axios` to the package, and the method `get` has no definition, so it stays an `unresolved` call. Route side and limits are the same as for jQuery (Item 89). `import axios from "axios"` is not read by the walker; the storefront uses the browser bundle's global `axios`. Other forms (`axios(...)`, `axios.request`, instances from `axios.create()`) are not HTTP uses.

Storefront change (Express): the cart page gets an optional "Check stock now" button (`public/js/cart-stock.js`, loaded only on a cart with lines, after the locally served `axios` 1.22.0 bundle at `/vendor/axios/axios.min.js`; exact pin and lockfile, `npm audit` reported 0 vulnerabilities). For each line it calls `axios.get(`/stock/${encodeURIComponent(slug)}`)` (function `readStock`, with `{ timeout: 5000 }`), the same read-only same-origin route the product page already uses, so no route, authorization or indexer code was added or changed. It reports lines that ask for more than the stock (`Not enough stock for: Enamel Mug (0 in stock, 1 in cart).`), or `Everything in your cart is in stock.`, in a `role="status"` region; on any failure it says `Could not check stock. Your cart is unchanged.` It never edits the cart: the native update, remove, empty and checkout forms are untouched and checkout still validates stock on the server, so without JavaScript nothing is lost. One check runs at a time (`aria-disabled`, still focusable). `tr[data-slug]` was added to the cart rows.

| Probe | Command | Observed output (fresh `git archive`, own index) | Status |
|---|---|---|---|
| Axios call joined to the route handler | `find_callers stockLevel` | `2 caller(s)`: `public/js/cart-stock.js,8,12,javascript_typescript,readStock,calls,stockLevel,1,resolved,declared,1,src/routes/products.js:16` and the jQuery row `public/js/stock-check.js,5,12,...,checkStock,...` | ✅ |
| Handler as a value, and both calls | `find_references stockLevel` | the two `calls` rows plus `src/routes/products.js,24,36,...,products,references,stockLevel,1,resolved,declared,1,L16` (3 references) | ✅ |
| `axios.get` itself | `find_calls readStock` | `get` at `public/js/cart-stock.js,8,18` stays `unresolved`; `encodeURIComponent` is `external` | ❌ (the join is the only resolved edge; the Axios method is never linked to the package) |
| Caller of the wrapper | `find_callers readStock` | `public/js/cart-stock.js,37,27,...,cart-stock,calls,readStock,1,resolved,declared,1,L7` | ✅ |
| Controls, fresh archive plus a scratch `public/js/controls.js` | `find_callers stockLevel` | Only ``axios.get(`/stock/${s}`, { timeout: 2000 })`` also joined (config argument ignored). Not joined (all stay `unresolved` calls): an instance `client.get` from `axios.create()`, `axios({ url, method })`, `axios.request({ url })`, a variable URL, `"/stock/" + s`, `axios.post` against the GET route, a hole that is not the last segment, an absolute `https://` URL, and the literal `"/stock/enamel-mug"` | ❌ for each unsupported form |

Behavior and reproduction. Fresh archives of the published base `2df4b464917351f364aa03833baf14ef4f6ab79f` (CLI build) and of the Item 90 commit `f778659e10f97bc7d5ab0b4ee7cfd696c22e4a76` (everything else), each in its own empty temporary directory; no live checkout index or existing database was used. From `examples/javascript-typescript/express`: `npm ci` (0 vulnerabilities), `npm test` 25 of 25 (the new test checks that an empty cart loads no Axios, that a cart with lines loads the bundle `Axios v1.22.0` and `cart-stock.js`, that the native forms stay, and the served call shape), `MCT_CLI=<mct-cli> npm run test:index` 12 of 12 (the jQuery test now expects two callers; one new Axios test; the `src/app.js` health row moved from line 39 to 40 because of the new static mount), `npx prettier --check .` clean. `python3 -I check.py <mct-cli>` from `examples/library-indexing`: 79 `PASS`, no `FAIL`. Obscura against a seeded disposable database (`npm run seed -- --password 04681357`, `PORT=4397 npm start`, `node tests/obscura-smoke.mjs http://127.0.0.1:4397 04681357`): all responsive and form checks passed at 360 to 1920 px including the cart with the new button. Real browser state: the click read the real `/stock/enamel-mug` and showed `Everything in your cart is in stock.` with the quantity and forms unchanged. Simulated states: the shortage (`axios.get` replaced in the page to return stock 0) and the failure (replaced to reject) are mocks, because the demo data cannot change stock during the run; a real network failure and a JavaScript-disabled browser were not run (without JavaScript the button is absent). Obscura's `input.defaultValue` returned an empty value, which made the first shortage check report nothing; the script now reads the `value` attribute (same result in a standard browser). Full checker `scripts/unix/check.sh` (`RUSTUP_TOOLCHAIN=1.96.0`, own archive of `f778659e`): fmt ok, 3633 tests passed (36 ignored), clippy ok, eval no regressions (accuracy 1.000), `all checks passed`; the later commit only changes this audit file. Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from the `git archive` of `2df4b464917351f364aa03833baf14ef4f6ab79f` (indexer crates identical to `1fe174246ba71cc3969aa6da9656dd7c6f9341de`), SHA-256 `e9ab9ce9367c4784d4f4219de4eb2adadfb15ddfcedada407b0ed37e955a250a` (machine and path specific; no authenticated build provenance). Index of the Express archive after the change: 67 files, 1030 symbols (`init --force`).

Limits: the pinned contract was read through the `ctx7` CLI (`/axios/axios` v1.22.0; the Context7 MCP tools were not available); the join covers one handler per file and one literal-or-trailing-hole path; `axios.get` is never linked to Axios and the receiver is matched by the name `axios`, so an alias or import binding under another name would not join; the shortage and failure paths in Obscura are simulated; no other storefront has a same-origin Express backend, so Axios is not exercised in any other column (inapplicable there, not missing).

Follow-up after review (stalled request). The first version used Axios' default, an unlimited timeout, so a request that never answered left `Checking stock…` on screen and the pending guard blocked every retry. `readStock` now passes `{ timeout: TIMEOUT_MS }` (5000 ms); on rejection the existing fallback `Could not check stock. Your cart is unchanged.` is shown in the `role="status"` region, `aria-disabled` is removed and the next click sends a new request. URL shape, the read-only route and the cart forms are unchanged. MCT effect: only coordinates moved (the added lines are above the call), now `readStock` call to `stockLevel` at `public/js/cart-stock.js,8,12` (`get` at `8,18`, `encodeURIComponent` at `8,32`) and the wrapper call at `37,27` with `L7`; the join is unchanged and `find_callers stockLevel` still lists both callers. The config argument does not affect the join (the earlier control with `{ timeout: 2000 }` joined too). `npm test` now has 26 tests (a real Axios 1.22.0 request against a local server that accepts and never answers rejects with `ECONNABORTED` at its timeout, and the served script passes `timeout: TIMEOUT_MS = 5000`), `test:index` 12 of 12 with the moved rows, `check.py` 79 `PASS`, Prettier clean. Obscura limits: its `XMLHttpRequest` ignores `timeout` (a probe with `xhr.timeout = 1000` never fired `ontimeout`), so the stall in `tests/obscura-smoke.mjs` is a **simulation**: `axios.get` is replaced by a promise that never answers and rejects after the `timeout` the script passed (the check asserts it is `5000`); it then shows the fallback status, a released button and an unchanged quantity, restores the real `axios.get` and a retry reads the real `/stock` (`Everything in your cart is in stock.`). The end-to-end stall in a real browser was not run: the Playwright MCP browser (Firefox) is not installed here and no browser was downloaded. Replay: fresh archive of `64e6d20fc39435527b0c36f77e3e6ae3e98957c1`, CLI `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` from an archive of `7de4421754cce071d6c3995cd30150b530a71143` (indexer crates unchanged), SHA-256 `f8c38e9306f2fd71906a11974a456201f75e648a05b4b0050a5768d7a5345b4b` (machine and path specific; the earlier `e9ab9ce9...` was another build of the same source). `check.sh` was not rerun: no Rust or checker input changed since the passing run on `f778659e`.

## XMLHttpRequest call in the Express storefront (Item 91)

Registration inspected in `crates/mct-lang-js-ts/src/walker/http.rs` (`legacy_request`) and the test `jquery_and_xmlhttprequest_use_an_endpoint` in `crates/mct-mcp-server/tests/http_join.rs`: a call `<any receiver>.open(<literal method>, <literal path>)` is an HTTP *use*. The method must be a literal HTTP method name (case-insensitive, so `window.open("/x")` is never read), the second argument a literal path (a template literal may end in one `${..}` segment, written `{}`; a query string is dropped). The receiver is not checked: nothing proves it is an `XMLHttpRequest`, so the match is by the property name `open`. Route side and limits are those of Item 89: the Express-style route needs a plain-name handler that is exactly one top-level function of the same file. `fetch` and Axios are other forms; `xhr.open` is the only `XMLHttpRequest` call the walker reads (`send`, `new XMLHttpRequest()` and the handlers are plain calls).

Storefront change (Express): the checkout page gets an optional "Check connection" button (`public/js/connection-check.js`, loaded only with the order form, after the form). It sends one same-origin read-only `GET /health` with `XMLHttpRequest` (function `checkConnection`, `xhr.timeout = TIMEOUT_MS`, 5000 ms) and reports `The store is reachable.` or `Could not reach the store. Your order has not been placed.` in a `role="status"` region (errors, timeouts, aborts and any status other than 200 count as unreachable). The existing public `app.get("/health", health)` route (`src/app.js`) is unchanged, so no route, authorization (checkout stays behind `requireLogin`) or indexer code was added or changed. The control is distinct from the stock checks: those read `/stock/:slug` through jQuery (product page) and Axios (cart); this one reads reachability before paying, on a page that has neither library. It never touches the form: address, card, idempotency key and the native POST `/checkout` are unchanged, so without JavaScript nothing is lost. One check runs at a time (`aria-disabled`, still focusable); a later click sends a new request. No dependency, lockfile or server code changed.

| Item | Query | Observed | Status |
|---|---|---|---|
| `xhr.open("GET", "/health")` joined to the route handler | `find_callers health` | `1 caller(s)`: `public/js/connection-check.js,9,5,javascript_typescript,checkConnection,calls,health,1,resolved,declared,1,src/app.js:14` | ✅ |
| Same, through the handler's references | `find_references health` | `2 reference(s)`: the call above and `src/app.js,40,22,...,createApp,references,health,1,resolved,declared,1,L14` | ✅ |
| `open`, `send` and `new XMLHttpRequest()` themselves | `find_calls checkConnection` | `open` (9,9), `send` (13,9) and `XMLHttpRequest` (8,21) stay `unresolved`; the two `onResult` calls are `unresolved` local-parameter calls | ❌ (the join is the only resolved edge; the browser API has no definition in the project) |
| Controls, fresh archive plus a scratch `public/js/controls.js` | `find_callers health`, `find_callers stockLevel` | Also joined: `x.open("get", "/health")` (lower-case method), `"/health?verbose=1"` (query dropped), `open("GET", "/health", false)` and `open("GET", "/health", true, "u", "p")` (extra arguments ignored), and ``x.open("GET", `/stock/${"a"}`)`` joined to `stockLevel` (third caller). Not joined (plain `open` calls): a variable URL, a variable method, `POST /health` (no such route), `window.open("/health")`, an absolute `https://` URL and the literal `"/stock/enamel-mug"` (route side is `{}`) | ❌ for each unsupported form |

Behavior and reproduction. Fresh `git archive` copies, each in its own temporary directory (no live checkout index, no existing database): the published base `405ff3304305c785099be272bb02bd508e447156` for the CLI, the feature commit `5089a65a6f50098a7ac58fa4984dbce2c9e41d70` plus the later test commits for the app. From `examples/javascript-typescript/express`: `npm ci` (0 vulnerabilities), `npm test` 28 of 28 (two new: the checkout wiring, and a run of the served script in `node:vm` against a fake DOM and a fake `XMLHttpRequest` that covers success, `ontimeout`, `onerror`, a 503, the single-flight guard and a retry that sends a new request), `MCT_CLI=<mct-cli> npm run test:index` 13 of 13 (one new test; the earlier 12 are unchanged, including the `src/app.js` health row at line 40), `npx prettier --check .` clean; `python3 -I check.py <mct-cli>` from `examples/library-indexing`: 79 `PASS`, no `FAIL`. Obscura against a seeded disposable database (`npm run seed -- --password 04681357`, `PORT=4397 npm start`, `node tests/obscura-smoke.mjs http://127.0.0.1:4397 04681357`): `all responsive and forms checks passed`, including three new checks. Real browser state: Obscura's own `XMLHttpRequest` sent the real `GET /health` and the page showed `The store is reachable.` with the idempotency key and the `post` form unchanged; after the simulated stall a click read the real `/health` again. Simulated states: the error and the stall replace `XMLHttpRequest` in the page (the server cannot be stopped during the run), and because Obscura's `XMLHttpRequest` ignores `timeout` (see Item 90) the fake fires `ontimeout` after the `timeout` the script set; the check asserts it was `5000` both times. The real `timeout` event of a browser, a real network failure and a JavaScript-disabled browser were not run (without JavaScript the button is absent). Full checker `scripts/unix/check.sh` with `RUSTUP_TOOLCHAIN=1.96.0` on an archive of the feature commit (Rust and checker inputs identical to the base): fmt ok, 3633 tests passed (36 ignored), clippy ok, eval no regressions (accuracy 1.000), `all checks passed`. Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from the archive of `405ff3304305c785099be272bb02bd508e447156` (indexer crates unchanged), SHA-256 `18d407b8f223f4e682115397c6f03ae39713953ce5911c6a0b9c24d555c255ef` (machine and path specific; no authenticated build provenance). Index of the Express archive after the change (`init --force`, scratch `controls.js` included): 68 files, 1056 symbols; the earlier Item 90 count (67 files, 1030 symbols) did not include this change's new files and was measured at another commit, so the two are not compared.

Pinned contract: [XMLHttpRequest Standard](https://xhr.spec.whatwg.org/) (WHATWG, read on 2026-12-22): `open(method, url)`, the `timeout` attribute (setting it on a synchronous Window request throws `InvalidAccessError`, which the asynchronous call here avoids) and `ontimeout` on `XMLHttpRequestEventTarget`. Context7 has no library for the browser API (the `ctx7` search returned only third-party interceptor libraries), so the spec was read directly.

Limits: the join covers one handler per file and one literal-or-trailing-hole path; the receiver of `open` is never proven to be an `XMLHttpRequest`, so any `x.open("GET", "/literal")` joins; `open`/`send` are never linked to the browser API; only `open` is read, not `onload` handlers or `xhr.timeout`; `/health` is public and returns no data beyond `{"status":"ok"}`; the browser-API behavior was exercised in Obscura and a fake, not in Chrome, Firefox or Safari; no other storefront has a same-origin Express backend, so XMLHttpRequest is not exercised in any other column (inapplicable there, not missing). The earlier paragraph that lists XMLHttpRequest as not represented by any storefront is kept as history.

## Lodash namespace call in the Express storefront

`src/domain/catalog.js` imports `_` from `lodash` 4.18.1 and `listProducts` builds its items with `_.map(rows, (row) => decorate(db, row, user))`, the product transformation step. Behavior is identical to the native call, so there is no browser change and no Obscura check was needed (`npm test` covers `listProducts` through the product pages). The native `slugs.map(...)` in `listFavorites` stays as the ordinary control. No indexer code, no Underscore and no second library were touched.

| Item | Query | Observed | Status |
|---|---|---|---|
| Namespace call | `find_references map` | `src/domain/catalog.js,63,14,...,listProducts,calls,map,1,external,,0,` | ✅ (`external`, never a project target) |
| Same call through callers | `find_callers map` | The same row, among 18 callers | ✅ |
| Ordinary control | `find_references map` | `src/domain/catalog.js,136,16,...,listFavorites,calls,map,1,unresolved,,0,` (native array member call) | ✅ (unproven receiver stays `unresolved`) |
| Project definition of `map` | `find_symbol map` | `No symbol named map found in the index.` The project declares no `map`, so there is nothing for a definition or link to point at | `-` |
| Lodash function resolved to its library source | not used | `node_modules` is not indexed; the call carries no target | ⚪ |
| Other namespace calls (`_.chain`, mixins) | not used | The storefront uses only `_.map` | ⚪ |

Reproduce: extract `git archive <sha> examples` into an empty directory; from `examples/javascript-typescript/express` run `npm ci`, `npm test` (23 tests) and `MCT_CLI=<mct-cli> npm run test:index` (10 tests, includes the rows above); `mct-cli --root . init --force` reported 65 files and 995 symbols (the import adds no symbol); from `examples/library-indexing` run `python3 -I check.py <mct-cli>` (includes `PASS express-lodash`). Rows are from `mct-cli --root . call --tool find_references --args '{"symbol":"map"}'` and `find_callers`/`find_symbol` likewise. Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from `git archive e22242f20255ac9c6e932f9894ed5ae97630a8e3` (crates identical to the commit that adds the example, which changes only `examples/`), SHA-256 `2ccc7152b2616a4d3658f60e7b377c5a6e3e5efe478cd97c1e456a4537fc746a` (machine and path specific; no authenticated build provenance). The index lived in the extracted archive copy only.

Order and shape: `listProducts` returned byte-identical JSON before (`e22242f2`) and after the change for 12 calls (six option sets, anonymous and signed-in), checked with an in-memory seeded database in two separate archives; `tests/store.test.mjs` now pins the first page slug order and the product key order (`npm test` is 23 tests). Callers: `find_callers` with `{"function":"map"}` returns 18 rows, including `src/domain/catalog.js,63,14,...,listProducts,calls,map,1,external,,0,`; a first `mct-cli call` attempt without `--tool` ended in a CLI usage error (`unexpected argument`); that is an invalid invocation, not index behavior, and no row comes from it. Limits: Context7 was unavailable, so the contract comes from the official lodash.com docs (now 4.18.1), the GitHub release and the npm package; Lodash functions are not resolved to `node_modules`.

## Underscore namespace call in the Angular storefront

`server/promotions.js` imports `_` from `underscore` 1.13.8 and `priceLines` sums the cart subtotal with `_.reduce(lines, (sum, line) => sum + line.unit_price_cents * line.quantity, 0)`. It is a plain array reduction in the shared pricing path used by the cart summary and checkout, so the call is natural and the result is identical to the native `lines.reduce(...)` (`npm test` runs `priceLines` through `store.test.mjs`: 25 tests). There is no browser change, so no Obscura check was needed. Angular was chosen because it has no Lodash and its `server/` is plain JavaScript (no type stubs for Underscore). The native `.reduce` calls in `cart.service.ts` and `utils/catalog.ts` stay as the ordinary controls. Version 1.13.8 is the npm `stable` tag; 1.13.9 was published on the day of this change and was not used. No indexer code, no GSAP and no second library were touched.

How the indexer separates the two libraries: it does not. `crates/mct-lang-js-ts/src/libraries/namespaces.rs` gives the global `_` one entry whose packages are `lodash`, `lodash_es` and `underscore`, so `_.reduce` from either package is classified identically (`external`). The Underscore storefront section first said here: "A differently named alias (`import U from 'underscore'`) is not the library's object and is not classified; the storefront does not use one, so that case is not exercised here (the crate tests cover `import R from 'lodash'`)." Item 96 corrects it: `U.map` through that import, and through the other JavaScript alias forms probed, is classified `external`; only the TypeScript `import U = require('underscore')` probe was not (see [Underscore import aliases](#underscore-import-aliases-in-a-resolver-fixture-item-96)). The cited crate test imports `R` and never calls it (source inspection). A mixin defined in the same file stays the project's.

| Item | Query | Observed | Status |
|---|---|---|---|
| Namespace call | `find_references reduce` | `server/promotions.js,117,22,...,priceLines,calls,reduce,1,external,,0,` | ✅ (`external`, never a project target) |
| Same call through callers | `find_callers reduce` (`function`) | The same row, among 3 callers | ✅ |
| Same call through callees | `find_calls priceLines` | `reduce` external at 117; `activeMembership`, `percentOf` and `validateCoupon` stay `resolved` | ✅ |
| Ordinary controls | `find_references reduce` | `src/app/core/cart.service.ts,31,29,...,count,calls,reduce,1,unresolved,,0,` and `src/app/utils/catalog.ts,13,15,...,cartTotal,calls,reduce,1,unresolved,,0,` | ✅ (unproven receivers stay `unresolved`) |
| Callers of the edited function | `find_callers priceLines` | `cartSummary` (`server/cart.js:69`, `74`) and `placeOrder` (`server/checkout.js:49`) resolve to `server/promotions.js:116`; two `tests/store.test.mjs` calls are `unresolved` (`import * as store`) | ✅ / 🟡 (tests) |
| Import edge | `find_references _` | `server/promotions.js,1,8,...,promotions,imports,_,1,unresolved,,0,` | 🟡 (recorded, no target, `node_modules` is not indexed) |
| Project definition of `reduce` | `find_symbol reduce` | `No symbol named reduce found in the index.` | `-` |
| Lodash vs Underscore distinction | not probed | Same namespace entry for both packages (source inspection only) | ⚪ |
| Other Underscore calls (`_.chain`, mixins, aliases) | not used | Only `_.reduce` is used | ⚪ |

The row above is about the storefront. Item 96 later probed import aliases in a resolver fixture; `_.chain` and mixins on Underscore stay unprobed by this audit.

Reproduce: extract `git archive <sha> examples` into an empty directory; from `examples/javascript-typescript/angular` run `npm ci`, `npm test` (25 tests) and `MCT_CLI=<mct-cli> node --test indexing.test.mjs` (11 tests, includes the rows above); `mct-cli --root . init --force` reported 97 parsed and 1,329 symbols (the two known HTML parse errors remain); from `examples/library-indexing` run `python3 -I check.py <mct-cli>` (includes `PASS angular-underscore`). Rows come from `mct-cli --root . call --tool find_references --args '{"symbol":"reduce"}'`; `find_callers` takes `{"function":"reduce"}`, and `find_calls`, `find_symbol` and `find_references` likewise. Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from a `git archive` of the Underscore working tree on top of `516bc5b0f9ac68eb0779c045ea6143c6bec52325` (crates identical to that commit; only `examples/` differs), SHA-256 `2fa7430aa76732b90fe06887cfeaaa066c3a7924ebcdab0856ef1fc38f51692d` (machine and path specific; no authenticated build provenance). Indexes lived only in extracted archive copies; no live checkout index or existing app database was used.

Limits: Context7 was unavailable, so the contract comes from underscorejs.org and npm; Underscore functions are not resolved to `node_modules`; behavior equivalence rests on the existing `priceLines` store tests, not on a before/after byte comparison; the Angular tool-matrix column uses this change's tree, not the frozen final snapshot, for the new row only.

## GSAP toast animation in the Svelte storefront

The status toast in `src/routes/+layout.svelte` now uses the `popIn` Svelte action from `src/lib/motion.js` (`use:popIn`): `gsap.matchMedia()` runs `gsap.from(node, { y: 16, opacity: 0, duration: 0.25 })` only for `(prefers-reduced-motion: no-preference)`, and `mm.revert()` on destroy kills a running tween. GSAP 3.15.1 is a pinned `devDependency` (Vite bundles it, like the other packages) with a lockfile entry. The `role="status"` live region, the message text and the five-second timer are unchanged, so the toast is announced and works with no animation; with `reduce` it appears at once. A message replaced while the toast is visible is not re-animated.

Library support inspected in `crates/mct-lang-js-ts/src/libraries/namespaces.rs` and its tests: `gsap`, `TweenMax`, `TweenLite`, `TimelineMax` and `TimelineLite` are global objects, imported from the `gsap` package (default or named) or left unbound. A call on them is `external`; a call on a timeline or a `matchMedia` context (`tl.to`, `mm.add`) is a member call on an unproven receiver; `gsap.effects.*` is not linked; a `gsap` imported from another path is the project's.

| Item | Query | Observed | Status |
|---|---|---|---|
| Namespace call | `find_references from` | `src/lib/motion.js,12,10,...,popIn,calls,from,1,external,,0,` | ✅ (`external`, never a project target) |
| Namespace call | `find_references matchMedia` | `src/lib/motion.js,10,19,...,popIn,calls,matchMedia,1,external,,0,` | ✅ |
| Callees of the wrapper | `find_calls popIn` | `matchMedia` and `from` external; `add` (11) and `revert` (14) `unresolved` | ✅ / 🟡 (context methods) |
| Ordinary control | `find_references from` | `src/lib/server/accounts.js,19,12,...,verifyPassword,calls,from,1,unresolved,,0,` (`Buffer.from`) | ✅ (unproven receiver stays `unresolved`) |
| Import edge | `find_references gsap` | `src/lib/motion.js,1,8,...,motion,imports,gsap,1,unresolved,,0,` | 🟡 (recorded, no target) |
| Dependency graph | `get_dependency_graph` `{"module":"src/lib/motion.js"}` | one node, no edges, external imports: `gsap` | ✅ |
| Definition | `find_symbol popIn` | `src/lib/motion.js,9,8,...,function,popIn` | ✅ |
| Callers of `popIn` | `find_callers popIn` | Only the two `tests/motion.test.mjs` calls (22, 33), `resolved` to `src/lib/motion.js:9`; the `use:popIn` in `+layout.svelte` is absent | 🟡 (`.svelte` files are unregistered) |
| Project definition of the library call | `find_symbol from` | Two unrelated local variables (`products.js:28` in `listProducts`, `shipping.js:20` in `assertTransition`); the GSAP call does not link to them | `-` (no linked project definition) |
| Timeline methods, `gsap.effects`, ScrollTrigger | not used | Only `matchMedia` and `from` appear | ⚪ |

Behavior: `tests/motion.test.mjs` (in `npm test`, 21 tests) stubs `window.matchMedia` and tweens a plain object: with motion allowed one tween with `y: 16, opacity: 0` exists and `destroy()` removes it; with `reduce` no tween is created. Obscura check, partial: against the production build with a throwaway database, Obscura hydrated the page (client navigation kept page state), served the GSAP chunk (the entry modules imported cleanly) and reflected `Emulation.setEmulatedMedia` for `prefers-reduced-motion` in `matchMedia`. It did not surface the toast: a button click submitted the form natively (also on a build without `use:popIn`, so not caused by this change), a dispatched `submit` event produced no toast, and calling the built `notify` chunk directly also produced none. So the visible tween and the reduced-motion branch were **not** observed in a browser; the evidence is the stubbed unit tests only. A real browser check of the fade (and of the `reduce` case) remains open.

Reproduce: extract `git archive <sha> examples` into an empty directory; from `examples/javascript-typescript/svelte` run `npm ci`, `npm test` (21 tests) and `MCT_CLI=<mct-cli> node --test indexing.test.mjs` (7 tests, includes the rows above and the updated dependency count, 10 declared); `mct-cli --root . init --force` reported 73 parsed and 772 symbols (the known `src/app.css` parse error remains); from `examples/library-indexing` run `python3 -I check.py <mct-cli>` (includes `PASS svelte-gsap`). Rows come from `mct-cli --root . call --tool find_references --args '{"symbol":"from"}'`; `find_callers` and `find_calls` take `{"function":"popIn"}`. Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from a `git archive` of `c745c6ee1679785af8e0d4999b072603e61ba7ca` (crates identical to that commit; only `examples/` differs in the archive under test), SHA-256 `a190ebf12c1ee3aea8b3ff0388b12f5afa45eef2543a06232d003c5d97bb298b` (machine and path specific; no authenticated build provenance). Indexes lived only in extracted archive copies; no live checkout index or existing app database was used.

Limits: Context7 was unavailable, so the contract comes from gsap.com and the installed `gsap/types` (`matchMedia`, `from`); the GSAP package is not indexed from `node_modules`; the Svelte tool-matrix column uses this change's tree, not the frozen follow-up snapshot, for the new row only; Lodash vs GSAP-style effects, ScrollTrigger and timelines are not exercised.

### GSAP 2 alias control (Item 94)

`indexing.test.mjs` writes two files into its temporary copy only, so the storefront runtime is unchanged: `src/lib/gsap-legacy-control.js` (named imports of the four aliases from `gsap`) and `src/lib/gsap-legacy-decoy.js` (project functions `to` and `exportRoot`, so that a link to a project definition would be possible). The control is indexed, never executed.

Call forms were checked by loading the published `gsap@2.1.3` package: `TweenMax.to`, `TweenLite.to` and the static `TimelineLite.exportRoot` are functions; `TimelineMax` has **no** static functions (`TimelineMax.exportRoot` is `undefined`), so its control is `new TimelineMax()`. `gsap@3.15.1` still exports the four aliases (`TweenMax`/`TweenLite` are `Tween`, `TimelineMax`/`TimelineLite` are `Timeline`), but `TimelineLite.exportRoot` is a 2.x form that is not in its types.

Exact `find_calls` rows (`{"function":"<from>"}`; columns `path,line,column,language,from,kind,to,depth,resolution,evidence,candidates,targets`), with `P` = `src/lib/gsap-legacy-control.js,` and `js` = `javascript_typescript`:

| Call | Query `from` | Observed | Status | Link to a project definition |
|---|---|---|---|---|
| `TweenMax.to(node, {})` | `tweenMax` | `P2,43,js,tweenMax,calls,to,1,external,,0,` | ✅ | - |
| `TweenLite.to(node, {})` | `tweenLite` | `P3,45,js,tweenLite,calls,to,1,external,,0,` | ✅ | - |
| `TimelineLite.exportRoot()` | `timelineLite` | `P4,47,js,timelineLite,calls,exportRoot,1,external,,0,` | ✅ | - |
| `new TimelineMax()` | `newTimelineMax` | `P5,47,js,newTimelineMax,calls,TimelineMax,1,unresolved,,0,` | ❌ (not `external`) | - |
| `new TimelineLite()` | `newTimelineLite` | `P6,48,js,newTimelineLite,calls,TimelineLite,1,unresolved,,0,` | ❌ (not `external`) | - |

Classification is not a link. All five rows have `candidates` 0 and empty `targets`. `find_callers` matches by name, so `{"function":"to"}` returns the `tweenMax` and `tweenLite` rows above and `{"function":"exportRoot"}` returns the `timelineLite` row, all `external` and none `resolved`; `find_symbol` for `to` and `exportRoot` does list the decoy definitions (`src/lib/gsap-legacy-decoy.js`, lines 1 and 2). `find_symbol` for `TweenMax`, `TweenLite`, `TimelineMax` and `TimelineLite` returns `No symbol named ... found in the index.`: there is no project definition to link to. The imported names are recorded as `imports` rows, `unresolved`.

Positive controls from `motion.js`, same index: `find_references matchMedia` gives `src/lib/motion.js,10,19,js,popIn,calls,matchMedia,1,external,,0,` and `find_references from` gives `src/lib/motion.js,12,10,js,popIn,calls,from,1,external,,0,`. The rows above for `mm.add`, `mm.revert` (`unresolved`) and `popIn` used from `.svelte` (not indexed) are unchanged.

Reproduce: extract `git archive <sha> examples` into an empty directory; from `examples/javascript-typescript/svelte` run `MCT_CLI=<mct-cli> node --test indexing.test.mjs` (8 tests; no `npm ci` needed). For a manual query keep a copy with the two control files and run `mct-cli --root . init`, then `mct-cli --root . call --tool find_calls --args '{"function":"tweenMax"}'` (likewise `find_callers` with `{"function":"to"}`, `find_symbol` with `{"name":"TweenMax"}`, `find_references` with `{"symbol":"from"}`). The shared checker is `python3 -I check.py <mct-cli>` in `examples/library-indexing` (`PASS svelte-gsap`). Observed with `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from a `git archive` of `124d6e52988001052c1ce65f7cdb1d4ae4eabab4` (crates identical to `800d7fea30830a29ad5a6d8f1e6da1f206fffa3c`), SHA-256 `993d8f0caa1f4ba4731dfa8d9400d889af9037a7c125066b1feca435b36e9353` (machine and path specific). The 2.x forms were checked with `npm pack gsap@2.1.3`, extracting it into an empty directory and reading `typeof` of each member of `require("<dir>/package")`; the source of the static method is `TimelineLite.js` (`TimelineLite.exportRoot = function`). The 3.15.1 export list was read from its npm package (`index.js`, `types/gsap-core.d.ts`); Context7's `/greensock/gsap/3.15.0` README confirms the aliases are exported. Context7 lists only v3 for GSAP, so no 2.x documentation was read through it.

## Modernizr feature gate in the Astro storefront

The favorites toggle script in `src/components/FavoriteButton.astro` posts with `fetch` and updates the button in place. It now registers its `submit` listener only if `canToggleInPlace(window)` (`src/lib/favorites-client.ts`) sees `window.Modernizr.fetch === true`. Otherwise, or with no JavaScript, the form keeps its plain POST and redirect. Modernizr 3.13.1 (MIT, verified in the installed package) is a pinned `devDependency` with a lockfile entry; the browser bundle is a committed custom build with only the `network/fetch` detect (`src/vendor/modernizr-custom.js`, 1,236 bytes), regenerated by `npm run build:modernizr` (`scripts/build-modernizr.mjs`, which calls `modernizr.build`). The archive run regenerated it byte for byte. The page had no feature detection of its own, so nothing was duplicated, and no classes or other detects were added.

Library support inspected in `crates/mct-lang-js-ts/src/libraries/namespaces.rs` and its tests: `Modernizr` is a global (or the `modernizr` package); a call such as `Modernizr.addTest`, `on`, `mq` or `prefixed` is `external`, while a detected feature (`Modernizr.fetch`) is a property, not a call, and is not recorded. This change reads one feature and calls no Modernizr method, so the `external` call classification, `addTest`, `mq`, `on` and the generated `.no-*` classes are **not exercised** here (they remain covered only by the standalone `modernizr` and `modernizr-advanced` fixtures).

| Item | Query | Observed | Status |
|---|---|---|---|
| Gate helper definition | `find_symbol canToggleInPlace` | `src/lib/favorites-client.ts,3,8,...,function,canToggleInPlace,,,function canToggleInPlace(win: { Modernizr?: { fetch?: boolean }; }): boolean` | ✅ |
| Call from the `.astro` script | `find_references canToggleInPlace` | `src/components/FavoriteButton.astro,52,12,...,FavoriteButton,imports,...,resolved,declared,1,src/lib/favorites-client.ts:3` and the call at `56,7`, `resolved` | ✅ |
| Callers | `find_callers canToggleInPlace` | seven: the `.astro` call plus six in `tests/favorites-client.test.ts` | ✅ |
| Modernizr property read | `find_references Modernizr` | `No reference(s) found` (`win.Modernizr?.fetch` leaves no edge) | ❌ (property reads are unsupported by design) |
| Dependency graph | `get_dependency_graph` `{"module":"src/components/FavoriteButton.astro"}` | edge to `src/lib/favorites-client.ts`; external imports: `modernizr-custom` | 🟡 (the vendored bundle import is listed as external, not linked to `src/vendor/modernizr-custom.js`) |
| Build script | `get_dependency_graph` `{"module":"scripts/build-modernizr.mjs"}`; `find_references modernizr` | external imports include `modernizr`; `build-modernizr.mjs,4,8,...,imports,modernizr,1,unresolved,,0,` | 🟡 (import recorded, no target) |
| Existing `fetch` call | `find_references fetch` | `FavoriteButton.astro,65,30,...,calls,fetch,1,unresolved,,0,` unchanged; the test stub sets `fetch` with `Reflect.set` because an object method `fetch` made this call, and four more, `resolved` by name to the stub | ✅ (control; no regression) |
| Dependencies | `get_indexing_status` | `Dependencies: 1 manifests, 6 declared (6 unique external).` (5 before) | ✅ |
| `Modernizr.addTest`, `on`, `mq`, `prefixed` calls | not used | no call site | ⚪ |

Behavior: `tests/favorites-client.test.ts` (in `npm test`, 16 tests) checks that only `fetch === true` enables the toggle and runs the committed bundle in a `vm` sandbox with and without `fetch`. Obscura, against the production build with a throwaway database and the Alice demo user: with its own `fetch` the Save button changed to `♥ Saved` with a page marker intact (in-place update, user path); with `window.fetch` deleted through `Page.addScriptToEvaluateOnNewDocument` (a **simulation** of an old browser) `Modernizr.fetch` was `false`, the form posted, the page reloaded (marker lost) and the button showed the saved state. A real JavaScript-disabled browser and a real old browser were not run; the no-`fetch` path is the same plain form post.

Reproduce: extract `git archive ca722aa02c7f5aaab1048d7739a09a2bc639b07c examples` into an empty directory (the audit text is the only later difference); from `examples/javascript-typescript/astro` run `npm ci`, `npm test` (16 tests), `npm run build:modernizr` (output identical to the committed bundle) and `MCT_CLI=<mct-cli> node --test indexing.test.mjs` (8 tests); `mct-cli --root . init --force` reported 78 parsed and 887 symbols; from `examples/library-indexing` run `python3 -I check.py <mct-cli>` (exit 0, 79 `PASS` lines, including `astro-modernizr`). Identity: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from a `git archive` of `c745c6ee1679785af8e0d4999b072603e61ba7ca`; crates, `Cargo.toml` and `Cargo.lock` are identical in `ca722aa0` (empty `git diff`), SHA-256 `a190ebf12c1ee3aea8b3ff0388b12f5afa45eef2543a06232d003c5d97bb298b` (machine and path specific; no authenticated build provenance). Indexes lived only in extracted archive copies; no live checkout index or existing app database was used. The pre-change baseline (`find_references fetch` and the 75 files, 5 declared dependencies) came from a second archive of `2c6dc9dc`.

Limits: Context7 was unavailable, so the `fetch` detect, the `build` config and the license come from the installed package and modernizr.com; the visible enhancement ran in Obscura only (no real old browser); the Astro tool-matrix column uses this change's tree, not the frozen follow-up snapshot, for the new row only; `npm audit` reports advisories in `astro`, `@astrojs/node` and others that predate this change, and Modernizr's dev-only dependency tree adds lockfile entries (about 390 lines) that were not audited separately; the earlier paragraph saying Modernizr is verified in no storefront predates this section and was not edited.

### Modernizr build-chain advisories (follow-up to `538979da`)

An independent review found that `538979da` raised `npm audit` in the Astro project from 6 findings (1 moderate, 4 high, 1 critical; `@astrojs/node`, `astro`, `esbuild`, `sharp`, `zod`, `zod-to-ts`, all from the base `2c6dc9dc`) to 9. The three added packages were `markdown-it` 13.0.2 (advisories fixed by 14.3.3), `linkify-it` 4.0.1 (fixed in 5.0.2 and later) and `modernizr` itself, flagged only through them. Defensive assessment only; nothing was exploited or reproduced. They are `dev` lockfile entries: `modernizr` is a `devDependency`, `markdown-it` is used only by `modernizr/lib/metadata.js` to render feature-detect docs while `npm run build:modernizr` runs, and the generated `src/vendor/modernizr-custom.js` contains none of that code (1,236 bytes, no Markdown parser). Neither the Astro server nor the browser loads them, and no Markdown from users is processed with them. The upstream release `modernizr@3.13.1` is still the latest and pins `markdown-it` `^13.0.2`, so no newer official release fixes it.

Remediation, scoped to that chain: `package.json` gains `"overrides": { "modernizr": { "markdown-it": "14.3.4" } }`. The lockfile diff touches only `markdown-it` (13.0.2 to 14.3.4), `linkify-it` (4.0.1 to 5.0.4), their small helpers (`entities` 4.5.0, `mdurl` 2.1.0, `uc.micro` 2.1.0, `argparse` 2.0.1) and a new `punycode.js` 2.3.1, all `dev`; `markdown-it` is MIT and `entities` 4.5.0 is BSD-2-Clause. Nothing outside the Modernizr chain moved. `npm audit` is back to the base set of 6 (1 moderate, 4 high, 1 critical) and no `markdown-it`, `linkify-it` or `modernizr` entry remains. Regeneration with the override was byte-identical to the committed bundle, so the single-feature official artifact, its MIT header and deterministic regeneration are unchanged and the browser behavior evidence for `538979da` still applies to the same artifact. The remaining six advisories predate the Modernizr change, were not touched and are not hidden.

Verification of the fix (fresh `git archive` of `c26d76e36c188ef2e045e4c255c651f056110647` `examples`, each step from a new directory): `npm ci` clean; `npm audit` 6 vulnerabilities (1 moderate, 4 high, 1 critical), none in `markdown-it`, `linkify-it` or `modernizr`; `npm run build:modernizr` regenerated `src/vendor/modernizr-custom.js` with SHA-256 `f5f084c3df94a1cb5ab3aa9bc07464acc6b2faa0aa3c132d9e16642e18feb31a`, the same as in `538979da`; `npm run build` succeeded; `npm test` 16 of 16; `npm run test:server` 5 of 5 against a disposable seeded database; `MCT_CLI=<mct-cli> node --test indexing.test.mjs` 8 of 8 (the `canToggleInPlace` rows and the empty `Modernizr` reference); `python3 -I check.py <mct-cli>` exit 0 with 79 `PASS` lines including `astro-modernizr`. Because the browser artifact is byte-identical, the Obscura run recorded above for `538979da` was not repeated; it is attributed to that commit and to the same bundle. MCT identity for this replay: `mct-cli 0.4.0` built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) from a fresh `git archive` of the published base `2c6dc9dc9f18e839f7be8b3ecd481113d3e4bba8` (also on `origin/Zubiarka8/storefront-integration-audit`), SHA-256 `e9c508f1a5514e8baa65f7376e472537c8634dd2d3124c3598a5f81d66b3fd78` (machine and path specific; no authenticated build provenance). It replaces the earlier binary only for this follow-up; earlier evidence keeps its own identity. No live checkout index or existing app database was used.

### Modernizr method coverage (Item 92)

Scope: the four Modernizr methods named above (`addTest`, `on`, `mq`, `prefixed`) only. This section adds to the Modernizr section and does not edit it; its lines "not used" (`addTest`, `on`, `mq`, `prefixed` row), "**not exercised**" and the sentence in the library inventory about methods without a storefront describe the state before this change.

Registration inspected in `crates/mct-lang-js-ts/src/libraries/namespaces.rs` and its tests: `Modernizr` is a global (or the `modernizr` package) and `Modernizr.<method>(...)` is an `external` call. Context7 was not available in this run, so the 3.13.1 behavior comes from the installed package source (`node_modules/modernizr/src/`) and the generated bundles, not from the official docs site.

Decision per method. No method has a natural functional role in production: the favorites gate needs one boolean, `Modernizr.fetch`, already read through `canToggleInPlace`, and the production bundle is still the same fetch-only artifact (byte-identical after `npm run build:modernizr`). `Modernizr.on("fetch", ...)` would only replace that existing read, so it was not adopted. The production bundle keeps `on` but removes `addTest` at load, and does not contain `mq` or `prefixed` at all (a test pins this). The four calls are therefore a **test control**, not storefront behavior: `tests/controls/modernizr-methods.js` (never imported by a page) and `tests/modernizr-methods.test.ts`, which builds a separate in-memory Modernizr with the `addTest`, `mq` and `prefixed` options through `modernizr.build` and runs the control in a `vm` sandbox against a **mocked** browser (`matchMedia`, a `webkit`-prefixed `requestAnimationFrame`, `navigator.cookieEnabled`). No page, markup, form POST, accessible control or dependency changed, and `package.json` only adds the new test file to `npm test` (18 tests). The mocked conditions do not prove real browser detection.

| Item | Query | Observed | Status |
|---|---|---|---|
| `Modernizr.addTest` call | `find_references addTest` | `tests/controls/modernizr-methods.js,5,11,javascript_typescript,modernizr-methods,calls,addTest,1,external,,0,` | ✅ |
| `Modernizr.on` call | `find_references on` | `tests/controls/modernizr-methods.js,6,11,...,calls,on,1,external,,0,` (plus an older unrelated `unresolved` `on` in `tests/obscura-smoke.mjs`) | ✅ |
| `Modernizr.mq` call | `find_references mq` | `tests/controls/modernizr-methods.js,9,34,...,calls,mq,1,external,,0,` | ✅ |
| `Modernizr.prefixed` call | `find_references prefixed` | `tests/controls/modernizr-methods.js,10,31,...,calls,prefixed,1,external,,0,` | ✅ |
| Link to a project definition | `find_calls addTest` | `No call(s) made by this function found`; the methods have no project definition | ⚪ (not applicable) |
| `Modernizr` object reference | `find_references Modernizr` | `No reference(s) found` (unchanged: the receiver leaves no edge) | ❌ (as before) |
| Generated `.no-*` classes, `Modernizr.on` callback result, test names | not indexed | no edge | ❌ / ⚪ |

Behavior: `npm test` 18 of 18 (the gate tests, the new control run and the production-bundle check). Obscura was not run because no visible interaction changed: the favorites script, markup, POST fallback and bundle are untouched, and the earlier Obscura evidence for `538979da` still applies to the same artifact. `indexing.test.mjs` pins the four rows (9 of 9).

Fresh-archive replay. Each step ran from a new directory extracted with `git archive ca67b52f6891e1b8f8296646ed1fce78878de24b examples`; the CLI came from a separate archive of `4fe85428c584f974ec61423f91e7cecbb98b5c9e`, whose `crates`, `Cargo.toml` and `Cargo.lock` are identical to the published base `3b944c5a2db46f5010ba05f6b5065d0d8bdd3967`. Astro: `npm ci` clean, `npm test` 18 of 18, `npm run build` succeeded, `npm run build:modernizr` byte-identical to the committed bundle, `npm audit` 6 vulnerabilities (1 moderate, 4 high, 1 critical), the same set as the base and none in `modernizr`, `markdown-it` or `linkify-it` (the lockfile is unchanged, so no new dependency or advisory). `MCT_CLI=<mct-cli> node --test indexing.test.mjs` 9 of 9. `mct-cli --root . init --force` before the build reported 80 parsed and 897 symbols (the base had 78 parsed; the two new files are the control and its test); after `npm run build`, `.astro` and `dist` output was also indexed (146 parsed), so that count is not comparable. From `examples/library-indexing`, `python3 -I check.py <mct-cli>` exited 0 with 79 `PASS` lines and no `FAIL`. CLI identity: name `mct-cli`, version `0.4.0`, built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile), SHA-256 `c0eb6e9ee40e213931bad880e2a8b90059d46e3375f8e2ef3eb72d5d7895d62b` (machine and path specific; no authenticated build provenance). No live checkout index or existing app database was used.

Limits: the control proves only that the walker classifies the four calls as `external`; it does not show that a real browser reports the same `mq` or `prefixed` result, and the bundle with those options is built in memory by the test, never shipped. Context7 was unavailable. Not run: Obscura (no visible change), `npm run test:server`, and the Rust test suite (no indexer edit). Replacing the fetch gate with `Modernizr.on` and shipping `addTest`, `mq` or `prefixed` in production were not done because nothing in the storefront needs them.

### jQuery HTTP form coverage (Item 93)

Scope: the jQuery HTTP forms that Item 89 left without a probe, in regular same-origin calls, and the tool result for each. No storefront, production file, indexer code, dependency or authorization changed; this is one test-only change. Item 89 (`$.getJSON` in `public/js/stock-check.js`) is not duplicated.

Registration inspected in `crates/mct-lang-js-ts/src/walker/http.rs` (`legacy_request`, `ajax_request`, `literal_path`) and `crates/mct-core/src/join_point.rs` (`http_use_endpoint`). Official contract (3.7.1 API, read through the `ctx7` CLI, `/websites/api_jquery`, because the Context7 MCP tools were not available): `jQuery.get(url [, data] [, success])`, `jQuery.get([settings])` (added 1.12), `jQuery.post`, `jQuery.getJSON(url ...)`, `jQuery.ajax([settings])` and `jQuery.ajax(url [, settings])`; `method` (1.9) and `type` are aliases.

Test: `jquery_http_forms_link_only_the_shapes_the_walker_reads` in `crates/mct-mcp-server/tests/http_join.rs`. Synthetic paths only (`/api/items`); one Express file declares five same-file handlers.

| Case (in the fixture) | `find_callers` result | Status |
|---|---|---|
| `$.get('/api/items', cb)`, `jQuery.get('/api/items?page=2')` (query dropped), `$.get('http://localhost:3000/api/items')` (own host) | all three call `list` (`resolved,declared`) | ✅ test fixture |
| `$.getJSON(`/api/items/${id}`)` | `showOne` calls `show` | ✅ test fixture |
| `$.ajax({ url, method: 'POST' })`, `method: 'put'` (case-insensitive) with a template path, `type: 'DELETE'` | `make` calls `create`, `change` calls `update`, `drop` calls `remove` | ✅ test fixture |
| `$.ajax('/api/items/9', { method: 'DELETE' })` (url string first) | no caller | ❌ missing resolver behavior: valid jQuery 3.7.1, the first argument must be an object |
| `$.get({ url: '/api/items' })` (settings form) | no caller | ❌ missing resolver behavior: the first argument must be a string |
| `$.ajax({ url, method: verb })`, `$.get(url)`, `$.getJSON('/api/items/7')` (a fixed segment is not a `:id`), `$.get('https://example.com/...')` | no caller | ⚪ control: no guess when the value is not a literal or the host is foreign |
| `$('#row').get('/api/items')`, `jq.get(...)` after `const jq = $`, `$.put(...)` (not a jQuery method) | no caller | ⚪ control: only the objects `$` and `jQuery` are read |

Production usage: the storefront uses only `$.getJSON` (Item 89); none of the other forms appears in a production file, so this is test-fixture evidence only. Not covered: `$.ajaxSetup` defaults, `baseURL`-like prefixes, and the data argument (a plain object is ignored by design).

Fresh-archive replay. CLI: `git archive 33de50fecc41eeb6bda8c0366aee237c1453260e` extracted in an empty temporary directory and built with `RUSTUP_TOOLCHAIN=1.96.0 cargo build --locked -p mct-cli` (dev profile) gives `mct-cli 0.4.0`, SHA-256 `98480b8c2c4e3dcbe830b3c4ace6153f3603feceb4623e6d64aee3e3475e5325` (machine and path specific; no authenticated build provenance). The same fixture files written to a new empty Git directory and indexed with `init --force` (4 files, 42 symbols), then `mct-cli --root . call --tool find_callers --args '{"function":"list","format":"toon"}'`, gave exactly the rows above: `list` has `getAll` (`web/read.js,1,28`), `viaJQuery` (`2,31`) and `absolute` (`3,30`); `create` has `make` (`web/write.js,1,26`); `show` has `showOne` (`web/read.js,4,31`); `update` has `change` (`web/write.js,2,30`); `remove` has `drop` (`web/write.js,3,28`); each `resolved,declared,1` with the target in `server/app.js`. `find_calls` on each of the nine negative functions returned no joined edge. Full checker `scripts/unix/check.sh` in that archive: fmt ok, 3634 tests passed (36 ignored), clippy ok, eval no regressions (accuracy 1.000), `all checks passed`. No live checkout index was used.

Limits: the link is by literal path and method, never by proving the receiver is jQuery; the ❌ rows are accurate to this walker version and would change if `ajax_request` or `legacy_request` learned the other shapes.

## `lodash-es` resolver name in a resolver fixture (Item 95)

`lodash_es` is not a package or an alias a project is meant to write. It is the indexer's normalized spelling of the npm package `lodash-es`: `module_name` in `walker/globals.rs` keeps the last specifier segment, drops a script extension and writes `-` as `_`, and `libraries/namespaces.rs` compares that result with `lodash`, `lodash_es` and `underscore`. `npm view lodash_es` returns 404. The source spelling `from 'lodash_es'` is accepted too, as a side effect of the normalization. `lodash-es` 4.18.1 (MIT, ES modules) exports each method by name, a `default` wrapper (`export { default } from './lodash.default.js'`) and one module per method (`lodash-es/map.js`). The name has been in the resolver since `c47d17f6` (2026-11-28), and the Lodash section above did not probe it: the Express storefront imports `lodash`.

No storefront changed. The fixture is [`library-indexing/lodash-es-resolver`](library-indexing/lodash-es-resolver): `src/` holds one file per form below, with the three identical vendor modules in `src/vendor/`, a directory the indexer excludes by default, so the observations in this section were made without those three files in the index (see [indexed local copies](#indexed-local-copies-item-99)); `src/list.js` declares `class List { map(f) }` so that a wrong link has a target; `replay.sh` indexes a temporary copy and prints the rows; `expected-output.txt` is its exact output, absences included; `run.mjs` runs the forms. It is not part of `check.py`. On Node 24.12.0 with `lodash` and `lodash-es` 4.18.1, `run.mjs` printed `["1","2"]` for `control`, `namespace`, `default`, `alias`, `defalias`, `named`, `method` and `chain`, `"1"` for `mixin`, `function` for `project` (`List.map` returns its argument), `[1,2]` for `local`, `locales` and `localother`, and `parameter` for `shadow`, called with `{ map: () => "parameter" }`. `spelled.js` is only indexed.

| `src/` file | Import and call | Observed row (`find_calls`) | Result |
|---|---|---|---|
| `control` | Positive control: `import _ from 'lodash'`; `_.map` | `external`, no target | ✅ |
| `namespace` | `import * as _ from 'lodash-es'`; `_.map` | `external`, no target | ✅ |
| `default` | `import _ from 'lodash-es'`; `_.map` | `external`, no target | ✅ |
| `alias`, `defalias` | `import * as R from 'lodash-es'`; `R.map` and `import U from 'lodash-es'`; `U.map` | `external`, no target | ✅ |
| `chain` | `_.chain(rows).map(String).value()` | `chain` `external`; `map` `ambiguous` to `List.map`; `value` `unresolved` | 🟡 (wrapper calls are not modeled) |
| `shadow` | `function viaShadow(_, rows)`; `_.map` | `ambiguous` to `List.map` | ✅ (a parameter is not the library) |
| `mixin` | `_.mixin({ title })`; `_.title(1)` | `unresolved`, no target | ✅ (not `external`; the object-literal arrow is not a symbol) |
| `named` | `import { map } from 'lodash-es'`; `map()` | `unresolved`, no target | ❌ |
| `method` | `import map from 'lodash-es/map.js'`; `map()` | `unresolved`, no target (normalized module is `map`) | ❌ |
| `project` | Project control: `new List().map()` | `resolved` to `src/list.js:2` | ✅ |
| `spelled` | Non-npm spelling probe: `from 'lodash_es'` (not runnable) | `external`, no target | - (accepted, not a package) |
| `local` | Project file `./vendor/lodash.js`, default-exported object with `map`; `_.map` | `external`, no target | ❌ (false positive) |
| `locales` | Same, file named `./vendor/lodash-es.js` | `external`, no target | ❌ (false positive) |
| `localother` | Control: the same file named `./vendor/helpers.js` | `resolved` by name to `List.map` | ❌ (wrong target; the imported file was excluded from the index) |

No `external` row carries a definition link, neither into `node_modules` (not indexed) nor into the project. With `src/vendor/` excluded, `find_symbol map` lists only `List.map`; this says nothing about object-literal methods, which are symbols once their file is indexed. The import row (`find_references _`) is `unresolved`, and `get_dependency_graph` lists the binding `_` as an external import with no file edge, in `default.js` as in the `lodash` control. `get_indexing_status` with `{"dependency":"lodash-es"}` reports the manifest version `4.18.1`.

A finding for a later item, not fixed here: the false positive comes from comparing only the last specifier segment, so a relative import named like a library package is read as that package. The same code serves the other names in `NAMESPACES`, but only `lodash.js` and `lodash-es.js` were probed.

Reproduce from the repository root, with `HEAD` at a commit that holds this section. The CLI is built from `2b1e7e0940ddf8b277d211ea0555a2412e88b89b` and nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/run"
git archive 2b1e7e0940ddf8b277d211ea0555a2412e88b89b | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/lodash-es-resolver"
sh "$F/replay.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-output.txt"
cp -R "$F/package.json" "$F/src" "$F/run.mjs" "$W/run"
(cd "$W/run" && npm install && node run.mjs)
```

`diff` prints nothing when the rows match. The recorded run used `mct-cli` 0.4.0, a debug build with `rustc` 1.100.1, SHA-256 `4de74b57a96a7654a0ea8705de58438bed307e1bb5bc706b8d79c7ac49dbbeaf` (the hash depends on the build directory). Context7 (`/lodash/lodash/4.18.1`) names `lodash-es` but returned no import examples, so the export shapes come from the published 4.18.1 tarball.

### Indexed local copies (Item 99)

An independent review found that the vendor files above were never indexed, and that the earlier explanation (an object-literal `map` is not a symbol) was wrong. [`replay-indexed.sh`](library-indexing/lodash-es-resolver/replay-indexed.sh) indexes two temporary copies of the same fixture: `excluded`, as committed, and `indexed`, with `src/vendor/` moved to `src/localcopy/` and the imports in `local.js`, `locales.js` and `localother.js` rewritten to match. [`expected-indexed-output.txt`](library-indexing/lodash-es-resolver/expected-indexed-output.txt) is its exact output, including both file trees and symbol lists.

| Copy | Indexed | Local files in the tree | `find_symbol map` |
|---|---|---|---|
| `excluded` | 16 files, 48 symbols | none | `src/list.js:2` |
| `indexed` | 19 files, 60 symbols | `src/localcopy/{helpers,lodash-es,lodash}.js` | `src/list.js:2`, `src/localcopy/helpers.js:2`, `src/localcopy/lodash-es.js:2`, `src/localcopy/lodash.js:2` |

Each local file yields four symbols: the module, the constant `helpers`, the function `map` and its parameter `rows`.

| Call | `excluded` | `indexed` | Result when indexed |
|---|---|---|---|
| `_.map` in `local.js` (`lodash.js`) | `external`, no target | `external`, no target | ❌ (false positive) |
| `_.map` in `locales.js` (`lodash-es.js`) | `external`, no target | `external`, no target | ❌ (false positive) |
| `_.map` in `localother.js` (`helpers.js`) | `resolved` (`name`) to `src/list.js:2` | `ambiguous`, 4 candidates: `src/list.js:2`, `src/localcopy/helpers.js:2`, `src/localcopy/lodash-es.js:2`, `+1 more` | ❌ (not linked to the imported file) |
| `map()` in `named.js` (npm `lodash-es`) | `unresolved`, no target | `resolved` (`declared`) to `src/localcopy/lodash-es.js:2` | ❌ (false link) |

The fourth candidate is cut from the tool's output; by `find_symbol` it is `src/localcopy/lodash.js:2`. The other `find_calls` rows are the same in both copies.

`get_dependency_graph` gains a file edge for each moved import: `local.js` to `src/localcopy/lodash.js`, `locales.js` to `src/localcopy/lodash-es.js` and `localother.js` to `src/localcopy/helpers.js`. It also gains a false one, `named.js` to `src/localcopy/lodash-es.js`, and `named.js` no longer lists `lodash-es` as an external import. In `local.js` and `locales.js` the edge exists and the call is still `external`. On Node 24.12.0 with `lodash` and `lodash-es` 4.18.1, `run.mjs` prints the same output before and after the move.

The run used `mct-cli` 0.4.0 built from `git archive 45541ce3d6c78979c3744a7a7819874c668b6c99` with `rustc` 1.96.0 (debug, `--locked`), SHA-256 `795e54366854fd2f35ab11dc1ae9e586ebbfdea8fb0360c5b56bacfa540b4979`. `Cargo.toml`, `Cargo.lock` and `crates/` are identical at `2b1e7e09` and `45541ce3`. No parser or runtime code changed. With `HEAD` at a commit that holds this section:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo"
git archive 45541ce3d6c78979c3744a7a7819874c668b6c99 | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo +1.96.0 build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/lodash-es-resolver"
sh "$F/replay-indexed.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-indexed-output.txt"
```

## Underscore import aliases in a resolver fixture (Item 96)

This tests the alias sentence in the [Underscore storefront section](#underscore-namespace-call-in-the-angular-storefront). No storefront, resolver or runtime code changed. The fixture is [`library-indexing/underscore-import-aliases`](library-indexing/underscore-import-aliases): one file per form in `src/`, `src/list.js` declaring `class List { map(f) }` so that a wrong link has a target, `replay.sh` (indexes a temporary copy), `expected-output.txt` (its exact output, absences included) and `run.mjs`. It is not part of `check.py`. On Node 24.12.0 with `underscore` 1.13.8, `node --experimental-transform-types run.mjs` returned `["1","2"]` for every alias, control and other-module file, and `function` for `project.js`. `unbound.js` is only indexed.

| `src/` file | Import and call | Observed row (`find_calls`) | Result |
|---|---|---|---|
| `control.js` | Positive control: `import _ from "underscore"`; `_.map` | `external`, no target | ✅ |
| `default.js` | `import U from "underscore"`; `U.map` (the form named by the old sentence) | `external`, no target | ✅ |
| `namespace.js` | `import * as U from "underscore"`; `U.map` | `external`, no target | ✅ |
| `specifier.js` | `import { default as U } from "underscore"`; `U.map` | `external`, no target | ✅ |
| `dynamic.js` | `const U = await import("underscore")`; `U.map` | `external`, no target | ✅ |
| `required.cjs` | `const U = require("underscore")`; `U.map` | `external`, no target | ✅ |
| `equals.cts` | TypeScript `import U = require("underscore")`; `U.map` | `resolved` by name to `src/list.js:2` | ❌ (false link) |
| `function.js` | Function alias, not an object alias: `import { map as collect }`; `collect()` | `unresolved`, no target; recorded as `map` | ❌ (not `external`) |
| `unbound.js` | Absence control: `U.map` with no binding for `U` | `resolved` by name to `src/list.js:2` | - (not `external`; the name link is unproven) |
| `helpers.js` | Control: `import U from "./vendor/helpers.js"`; `U.map` | `resolved` by name to `src/list.js:2` | ❌ (not `external`, but the wrong target) |
| `project.js` | Project control: `new List().map()` | `resolved` to `src/list.js:2` | ✅ |

Project links: `find_callers map` lists 11 callers; no `external` row has a definition link. `find_symbol map` lists only `List.map`. Import rows exist for `_` and for `U` in `default.js`, `namespace.js`, `specifier.js` and `helpers.js`, all `unresolved`; `find_references U` has none for `dynamic.js`, `required.cjs` or `equals.cts`. `get_dependency_graph` lists no file edge; `required.cjs` lists `underscore` as an external import and `equals.cts` lists none. `get_indexing_status` reports the manifest version `1.13.8`.

By source inspection, `FileGlobals::is_library_call` in `walker/globals.rs` decides by the module bound to the object, not by the name `_`, and `import` binds default, namespace and specifier aliases to that module. A TypeScript `import x = require()` is documented there as a plain binding. Fixing that is a later item.

Pinned storefront check: on the Angular example at `f4beb8b1fa3ba9372bee78cad050396f4560dafa` (`underscore` 1.13.8 in `package.json` and the lockfile), `init` parsed 97 files and wrote 1,329 symbols, and `find_references reduce` returned `server/promotions.js,117,22,...,priceLines,calls,reduce,1,external` plus the two `unresolved` native controls, as recorded above.

Reproduce from the repository root, with `HEAD` at a commit that holds this section; nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/run"
git archive f4beb8b1fa3ba9372bee78cad050396f4560dafa | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/underscore-import-aliases"
sh "$F/replay.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-output.txt"
cp -R "$F/package.json" "$F/src" "$F/run.mjs" "$W/run"
(cd "$W/run" && npm install && node --experimental-transform-types run.mjs)
```

The recorded run used `mct-cli` 0.4.0 built from that source SHA (debug, `rustc` 1.100.1, SHA-256 `38c212c15a490cd2962fa6f029fb921ecb3e201519db98e77f0b29e6f6f63294`; the hash depends on the build directory). Context7 had no entry for `/jashkenas/underscore`, so the package contract comes from the published 1.13.8 `exports` map and the runtime run.

## Underscore local helper in an indexed directory (Item 103)

In [Item 96](#underscore-import-aliases-in-a-resolver-fixture-item-96), the `helpers.js` control imported `./vendor/helpers.js`, which indexing excludes by default. Its row therefore describes a call whose target file was not indexed, and says nothing about an indexed target. The Item 96 record above is unchanged. No parser, storefront or runtime code changed here.

[`replay-indexed.sh`](library-indexing/underscore-import-aliases/replay-indexed.sh) indexes three temporary copies of the same fixture: `excluded` (as committed), `arrow` (the helper moved byte for byte to `src/localcopy/`, with the import path updated) and `method` (as `arrow`, changing only `map: (rows, f) => rows.map(f)` into the method shorthand `map(rows, f) { return rows.map(f); }`). [`expected-indexed-output.txt`](library-indexing/underscore-import-aliases/expected-indexed-output.txt) is its exact output, absences included.

| Observed | `excluded` | `arrow` | `method` |
|---|---|---|---|
| Parsed files / symbols written | 12 / 37 | 13 / 38 | 13 / 41 |
| Helper file in `get_file_tree` | no | yes | yes |
| `map` symbol in the helper (`find_symbol map`) | no (only `List.map`) | no (only `List.map`) | yes, `src/localcopy/helpers.js:2`, kind `function` |
| `find_calls viaOtherModule` | `resolved` by name to `src/list.js:2` | `resolved` by name to `src/list.js:2` | `ambiguous`: `src/list.js:2`, `src/localcopy/helpers.js:2` |
| File edge from `src/helpers.js` | none; `helpers` listed as external | to `src/localcopy/helpers.js` | to `src/localcopy/helpers.js` |
| Result | ❌ (false link, target excluded) | ❌ (false link, target indexed) | ❌ (not linked to the imported file) |

So excluding the directory is not the only cause of the false link: with the file indexed, the arrow property yields no `map` symbol and `List.map` stays the sole candidate. The `method` control attributes that to the definition form. It does not fix the link: the import finds the file, but the call still matches by name. In `method`, `viaImportEquals` and `viaUnbound` also become `ambiguous`, because the project now has two `map` definitions. `find_callers map` also gains the helper's own `rows.map(f)` call in both indexed copies.

The `U` import row in `src/helpers.js` is `unresolved` in all three copies. With `underscore` 1.13.8 installed on Node 24.12.0, `run.mjs` returned `["1","2"]` for `helpers.js` in all three. Probed only for this default import and these two definition forms.

The run used `mct-cli` 0.4.0 built from `git archive 23a090108029ce9ad91fec975b391b8a563e5da6` with `rustc` 1.96.0 (debug, `--locked`), SHA-256 `4a71c8bb542a00f262480e24bdcc5d6d4bd48214287296f3cd47a863374be5c5` (the hash depends on the build directory). Reproduce from the repository root, with `HEAD` at a commit that holds this section; nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/npm"
git archive 23a090108029ce9ad91fec975b391b8a563e5da6 | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo +1.96.0 build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/underscore-import-aliases"
cp "$F/package.json" "$W/npm" && (cd "$W/npm" && npm install --ignore-scripts)
sh "$F/replay-indexed.sh" "$W/target/debug/mct-cli" "$W/npm/node_modules" | diff - "$F/expected-indexed-output.txt"
```

## Project module named `gsap.js` in a resolver fixture (Item 97)

This tests the sentence "a `gsap` imported from another path is the project's" in the [GSAP storefront section](#gsap-toast-animation-in-the-svelte-storefront). It does not hold for a path whose file name is `gsap`. No storefront, resolver or runtime code changed. The fixture is [`library-indexing/gsap-relative-import`](library-indexing/gsap-relative-import): `src/lib/gsap.js` and `src/lib/helpers.js` are identical (`const local = { from(node) { return node; } }`), `src/relative.js`, `src/plain.js` and `src/control.js` differ only in the import path (`./lib/gsap.js`, `./lib/helpers.js`, `gsap`), and `replay.sh` indexes four separate temporary copies: `relative`, `plain`, `npm` and `combined` (all files, so `from` has a same-name decoy). `expected-output.txt` is its exact output, absences included. `run.mjs` with the published `gsap` 3.15.1 on Node 24.12.0 printed `relative project`, `plain project` (both ran the local `from`) and `control function` (`gsap.from` returned a tween). The fixture is not part of `check.py`. The folder is `lib/` because indexing excludes `vendor/` by default.

Exact `find_calls` rows (columns `path,line,column,language,from,kind,to,depth,resolution,evidence,candidates,targets`; `js` = `javascript_typescript`):

| Case | Call | Observed | Result |
|---|---|---|---|
| `relative` | `./lib/gsap.js`, `gsap.from` | `src/relative.js,4,15,js,viaRelative,calls,from,1,external,,0,` | ❌ (the target is `src/lib/gsap.js:2`) |
| `plain` | `./lib/helpers.js`, `gsap.from` | `src/plain.js,4,15,js,viaPlain,calls,from,1,resolved,name,1,src/lib/helpers.js:2` | ✅ (linked by name, not by the import) |
| `npm` | `gsap`, `gsap.from` | `src/control.js,4,15,js,viaControl,calls,from,1,external,,0,` | ✅ |
| `combined` | `relative` and `control` calls | the same `external` rows | ❌ / ✅ |
| `combined` | `plain` call | `src/plain.js,4,15,js,viaPlain,calls,from,1,ambiguous,candidates,2,"src/lib/gsap.js:2, src/lib/helpers.js:2"` | 🟡 (the import does not pick `helpers.js`) |

`find_callers from` and `find_references from` return the same rows. `find_symbol from` lists the local definitions (`src/lib/gsap.js`, line 2; `src/lib/helpers.js`, line 2) and returns ``No symbol named `from` found in the index.`` in `npm`.

Imports, `find_references gsap` and `get_dependency_graph`:

| Case | Observed | Result |
|---|---|---|
| `relative` | Two `imports` rows (columns 1 and 8), `resolved,declared` to `src/lib/gsap.js:1`; file edge to `src/lib/gsap.js` | ✅ (the file is found although its call is `external`) |
| `plain` | `unresolved`; file edge to `src/lib/helpers.js`, and `gsap` also listed under external imports | 🟡 (no package is imported) |
| `npm` | `unresolved`; no edge; `gsap` external | ✅ |
| `combined`, `control.js` | `src/control.js,1,8,js,control,imports,gsap,1,resolved,declared,1,src/lib/gsap.js:1`; file edge `src/control.js → src/lib/gsap.js`, no external import | ❌ (the npm package is linked to the project file) |

`get_indexing_status` reports the manifest version `3.15.1`; the declaration does not prevent the false edge.

No fallback: every row above comes from the MCT CLI. By source inspection, `module_name` in `walker/globals.rs` reduces a specifier to its last segment without extension, so `./lib/gsap.js` and `gsap` are both `gsap`, and `is_package` in `libraries/namespaces.rs` accepts it. The `lodash.js` result of Item 95 has the same shape. Fixing it is a later item. Not probed: named or namespace imports, `require`, an extensionless `./gsap`, a `gsap/index.js` directory and the GSAP 2 aliases.

Reproduce from the repository root, with `HEAD` at a commit that holds this section; nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/run"
git archive 185da0655d5f6c3283e54e19efd11d690ee40807 | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/gsap-relative-import"
sh "$F/replay.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-output.txt"
cp -R "$F/package.json" "$F/src" "$F/run.mjs" "$W/run"
(cd "$W/run" && npm install && node run.mjs)
```

The recorded run used `mct-cli` 0.4.0 built from that source SHA (debug, `rustc` 1.100.1, SHA-256 `baf24c6e4636cd7fa227ecb9103e792e35623e15ce6517f0792138ca295b1681`; the hash depends on the build directory). Context7 `/greensock/gsap/3.15.0` shows the default import `import gsap from "gsap"`.

## Scoped package `@angular/core` and a project `core.js` (Item 106)

A scoped specifier does not keep its scope. With a project `core.js` in the index, `import { signal } from "@angular/core"` is linked to that file, both the call and the file dependency. No parser, storefront, resolver or runtime code changed.

`@angular/core` is the scoped package with a registration in `mct-lang-js-ts` (`PACKAGE` in `libraries/angular/mod.rs`, which reads `@Component` resource URLs), and the Angular storefront already imports it at 19.2.25 (`package.json` and lockfile). It is a different package from the Lodash, Underscore and GSAP items. The fixture is [`library-indexing/angular-scoped-import`](library-indexing/angular-scoped-import): `src/scoped.js` imports `signal` from `@angular/core`, `src/local.js` imports it from `./core.js`, and `src/core.js` defines a project `signal`. `replay.sh` indexes four temporary copies and `expected-output.txt` is its exact output, with each file tree, symbol list and absence. It is not part of `check.py`. On Node 24.12.0 with the published `@angular/core` 19.2.25 and `rxjs` 7.8.2, `run.mjs` printed `scoped @angular/core` and `local project`, so the two imports run different functions.

| Copy | `src/` files | Symbols | `find_symbol signal` |
|---|---|---|---|
| `isolated` | `scoped.js` | 3 | none |
| `decoy` | `scoped.js`, `core.js` | 6 | `src/core.js:2` |
| `local` | `local.js`, `core.js` | 6 | `src/core.js:2` |
| `combined` | all three | 9 | `src/core.js:2` |

| Copy | Import and call | `find_calls` | Import row and file edge | Result |
|---|---|---|---|---|
| `isolated` | `@angular/core`, `signal()` | `unresolved`, no target | `unresolved`; no edge; external import listed as `signal` | ❌ (not `external`; no false link) |
| `decoy` | `@angular/core`, `signal()` | `resolved` (`declared`) to `src/core.js:2` | `resolved` to `src/core.js:2`; edge `src/scoped.js → src/core.js`; no external import | ❌ (false link) |
| `local` | `./core.js`, `signal()` | `resolved` (`declared`) to `src/core.js:2` | `resolved` to `src/core.js:2`; edge `src/local.js → src/core.js` | ✅ |
| `combined` | both | both `resolved` to `src/core.js:2` | both edges | ❌ for `scoped.js`, ✅ for `local.js` |

`find_callers signal` and `find_references signal` agree: in `combined` they return the scoped and the local call with the same target and the same `declared` evidence, so the output does not tell them apart. `get_indexing_status` reports the manifest version `19.2.25`; the declared dependency does not prevent the false link.

By source inspection, `module_name` in `walker/globals.rs` keeps only the last segment of a specifier, so `@angular/core` and `./core.js` are both `core`; its unit test expects `@scope/pkg` to give `pkg`. Fixing it is a later item. Not probed: namespace or default imports, `require`, subpaths such as `@angular/core/rxjs-interop`, a `core/index.js` directory, TypeScript sources, other scoped packages and the storefront itself.

The run used `mct-cli` 0.4.0 built from `git archive 4035aaffbc1e77156053099be11108c783f3ec8b` with `rustc` 1.96.0 (debug, `--locked`), SHA-256 `863a724f48896cd82a4e210915023e9eed0dcc1f9761c0d5835cb40763499247` (the hash depends on the build directory). Context7 (`ctx7`, `/angular/angular/v19.2.25`) shows `signal` imported by name from `@angular/core`. Reproduce from the repository root, with `HEAD` at a commit that holds this section; nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/run"
git archive 4035aaffbc1e77156053099be11108c783f3ec8b | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo +1.96.0 build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/angular-scoped-import"
sh "$F/replay.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-output.txt"
cp -R "$F/package.json" "$F/src" "$F/run.mjs" "$W/run"
(cd "$W/run" && npm install --ignore-scripts && node run.mjs)
```

## Scoped subpath `@angular/core/rxjs-interop` and a project `rxjs-interop.js` (Item 108)

With a project `rxjs-interop.js` in the index, `import { toSignal } from "@angular/core/rxjs-interop"` is linked to that file, both the call and the file dependency. No parser, storefront, resolver or runtime code changed, and the Item 106 observations above are unchanged.

The fixture is [`library-indexing/angular-scoped-subpath-import`](library-indexing/angular-scoped-subpath-import): `src/scoped.js` imports `toSignal` from the subpath, `src/local.js` imports it from `./rxjs-interop.js`, and `src/rxjs-interop.js` defines a project `toSignal`. `replay.sh` indexes four temporary copies and `expected-output.txt` is its exact output, with each file tree, symbol list and absence. It is not part of `check.py`.

The published `@angular/core` 19.2.25 (the version the Angular storefront pins) exports `./rxjs-interop` from `fesm2022/rxjs-interop.mjs`, which exports `toSignal`. It accepts a call outside an injection context with `manualCleanup: true`. On Node 24.12.0, with that package and `rxjs` 7.8.2, `run.mjs` printed `scoped @angular/core/rxjs-interop` and `local project`: the scoped import returns an Angular signal holding the source value, the relative import returns the project object. Context7 (`ctx7`, `/angular/angular/v19.2.25`) shows `toSignal` calls in its NG0602 page but returned no snippet of the import line; the published `exports` map and the run are the evidence for the subpath.

| Copy | `src/` files | Symbols | `find_symbol toSignal` |
|---|---|---|---|
| `isolated` | `scoped.js` | 3 | none |
| `decoy` | `scoped.js`, `rxjs-interop.js` | 6 | `src/rxjs-interop.js:2` |
| `local` | `local.js`, `rxjs-interop.js` | 6 | `src/rxjs-interop.js:2` |
| `combined` | all three | 9 | `src/rxjs-interop.js:2` |

| Copy | Import and call | `find_calls` | Import row and file edge | Result |
|---|---|---|---|---|
| `isolated` | subpath, `toSignal()` | `unresolved`, no target | `unresolved`; no edge; external import listed as `toSignal` | ❌ (not `external`; no false link) |
| `decoy` | subpath, `toSignal()` | `resolved` (`declared`) to `src/rxjs-interop.js:2` | `resolved` to the same line; edge `src/scoped.js → src/rxjs-interop.js`; no external import | ❌ (false link) |
| `local` | `./rxjs-interop.js`, `toSignal()` | `resolved` (`declared`) to `src/rxjs-interop.js:2` | `resolved` to the same line; edge `src/local.js → src/rxjs-interop.js` | ✅ |
| `combined` | both | both `resolved` to `src/rxjs-interop.js:2` | both edges | ❌ for `scoped.js`, ✅ for `local.js` |

In `combined`, `find_callers toSignal` and `find_references toSignal` return the scoped and the local rows with the same target and the same `declared` evidence, so the output does not tell them apart. `get_indexing_status` reports `@angular/core` `19.2.25` from the manifest; the declared dependency does not prevent the false link.

Inferred cause, not isolated by a control: `module_name` in `walker/globals.rs` keeps only the last segment of a specifier and writes `-` as `_`, so the subpath and `./rxjs-interop.js` are both `rxjs_interop`. Fixing it is a later item. Not probed: namespace or default imports, `require`, dynamic `import()`, an `rxjs-interop/index.js` directory, TypeScript sources, other exports or subpaths, other scoped packages and the storefront itself.

The run used `mct-cli` 0.4.0 built from `git archive c394d0937b3e76d556299893f8eec51916e1ebc0` with `rustc` 1.96.0 (debug, `--locked`), SHA-256 `b1082ba947f4fca0c6517d8a60b1a0df85c5bacd1d331925e53fe4481f25bbd8` (the hash depends on the build directory). Reproduce from the repository root, with `HEAD` at a commit that holds this section; nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/run"
git archive c394d0937b3e76d556299893f8eec51916e1ebc0 | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo +1.96.0 build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/angular-scoped-subpath-import"
sh "$F/replay.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-output.txt"
cp -R "$F/package.json" "$F/src" "$F/run.mjs" "$W/run"
(cd "$W/run" && npm install --ignore-scripts && node run.mjs)
```

## Modernizr npm builder and a project `modernizr.js` (Item 110)

With a project `modernizr.js` in the index, `import { build } from "modernizr"` is linked to that file, both the call and the file dependency. In the other direction, `Modernizr.build` on a default import of the project file is classified `external`. No parser, storefront, resolver or runtime code changed, and earlier observations are unchanged.

`modernizr` is one of the packages registered in `mct-lang-js-ts` (`libraries/namespaces.rs`, global object `Modernizr`). The registration describes the browser global (`Modernizr.addTest`, `on`, `mq`, `prefixed`). The published npm package is something else: a Node builder whose `lib/cli.js` exports `build`, `metadata` and `options`. `build(config, callback)` passes the generated browser script to the callback as a string. This fixture calls only the builder. No generated build was indexed or run, and the browser global is not measured here (see the [Modernizr storefront section](#modernizr-feature-gate-in-the-astro-storefront)).

The fixture is [`library-indexing/modernizr-package-homonym`](library-indexing/modernizr-package-homonym): `src/member.js` calls `Modernizr.build` on the package's default import, `src/named.js` calls the named `build`, `src/local.js` does both on `./lib/modernizr.js`, and `src/lib/modernizr.js` defines a project `build` and a default object holding it. `replay.sh` indexes four temporary copies for this item (later copies belong to Item 111) and `expected-output.txt` is its exact output, with each file tree, symbol list and absence. It is not part of `check.py`.

With `modernizr` 3.13.1 on Node 24.12.0, `run.mjs` printed `member modernizr`, `named modernizr`, `localNamed project` and `localMember project`: the package calls return JavaScript source, both local calls run the project function. The evidence for the API is the installed package and that run; no Context7 tool was available.

| Copy | `src/` files | Symbols | `find_symbol build` |
|---|---|---|---|
| `isolated` | `member.js`, `named.js` | 6 | none |
| `decoy` | `member.js`, `named.js`, `lib/modernizr.js` | 10 | `src/lib/modernizr.js:2` |
| `local` | `local.js`, `lib/modernizr.js` | 9 | `src/lib/modernizr.js:2` |
| `combined` | all four | 15 | `src/lib/modernizr.js:2` |

| Copy | Import and call | `find_calls` | Import rows and file edge | Result |
|---|---|---|---|---|
| `isolated`, `decoy`, `combined` | npm default, `Modernizr.build()` | `external`, no target | `Modernizr` `unresolved`; no edge; external import `Modernizr` | ✅ |
| `isolated` | npm named, `build()` | `unresolved`, no target | `build` `unresolved`; no edge; external import `build` | ❌ (not `external`; no false link) |
| `decoy`, `combined` | npm named, `build()` | `resolved` (`declared`) to `src/lib/modernizr.js:2` | `build` `resolved` to the same line; edge `src/named.js → src/lib/modernizr.js`; no external import | ❌ (false link) |
| `local`, `combined` | `./lib/modernizr.js` named, `build()` | `resolved` (`declared`) to `src/lib/modernizr.js:2` | `build` `resolved` to the same line; edge `src/local.js → src/lib/modernizr.js` | ✅ |
| `local`, `combined` | `./lib/modernizr.js` default, `Modernizr.build()` | `external`, no target | `Modernizr` `unresolved`; the file edge comes from the named import; `Modernizr` also listed under external imports | ❌ (runs the project `build`) |

`find_callers build` and `find_references build` return the same call rows. In `combined`, the npm named call and the local named call have the same target and the same `declared` evidence, and the npm member call and the local member call are both `external`, so the output does not tell package from project. `get_indexing_status` reports `modernizr` `3.13.1` from the manifest; the declared dependency does not prevent either result.

Cause of the `external` local call: renaming the project file to `lib/flags.js`, in a one-off copy outside the fixture, gave `resolved` (`name`) to `src/lib/flags.js:2`. By source inspection, `module_name` in `walker/globals.rs` reduces `./lib/modernizr.js` to `modernizr`, which `is_package` accepts (the shape of Items 95 and 97).

Inferred cause of the false link, not isolated by a control: the same last-segment reduction, as in Items 106 and 108. Fixing both is a later item. Not probed: `require`, namespace imports, dynamic `import()`, an extensionless or `index.js` path, TypeScript sources, a generated browser build and the storefront itself.

The run used `mct-cli` 0.4.0 built from `git archive d092e1f85fc8a4fc0358479ed09b630a0e118b2c` with `rustc` 1.96.0 (debug, `--locked`), SHA-256 `6d448a4763b9dfb3cce03bfb3846c5ae3a7629873c887b889585b6cdebde4ebb` (the hash depends on the build directory). Reproduce from the repository root, with `HEAD` at a commit that holds this section; nothing is indexed inside the checkout:

```sh
W=$(mktemp -d) && mkdir "$W/cli" "$W/repo" "$W/run"
git archive d092e1f85fc8a4fc0358479ed09b630a0e118b2c | tar -x -C "$W/cli"
git archive HEAD examples | tar -x -C "$W/repo"
(cd "$W/cli" && CARGO_TARGET_DIR="$W/target" cargo +1.96.0 build -p mct-cli --locked)
F="$W/repo/examples/library-indexing/modernizr-package-homonym"
sh "$F/replay.sh" "$W/target/debug/mct-cli" | diff - "$F/expected-output.txt"
cp -R "$F/package.json" "$F/src" "$F/run.mjs" "$W/run"
(cd "$W/run" && npm install --ignore-scripts && node run.mjs)
```

## Methodology

- **Language-level uses of `-`.** Python has no ESM named, default or wildcard export syntax. JS/TS has no Python `__all__` contract. Python probes use syntax annotations, so the JavaScript JSDoc row does not apply.
- **Framework-level uses of `-`.** The Angular DI and `templateUrl` rows refer to Angular conventions. The nested router row tests explicit router mounts, child router declarations or URLconf includes. File-system route nesting in Astro, SvelteKit, Next.js and Nuxt is covered under file conventions. The component render row tests JSX or component tags, and the server-render row tests an explicit controller/view render call selecting an EJS, Django or Jinja template. The include and inheritance rows refer to template-language includes and inheritance. EJS includes are exercised. No EJS inheritance construct is used. In convention-specific rows, `-` describes fixtures outside the named convention. The JSX and TSX row uses React and Next.js. The other fixtures demonstrate their own component conventions.
- **Fixture-level uses of `-`.** The sampled Svelte and Express JavaScript declarations have no syntax parameter or return annotations. Svelte JSDoc is measured separately. The Pages Router row applies to Next.js. Neither Next.js fixture has a Pages Router tree. Vue's sampled error class has constructor assignments, and its field cell refers to the tested absence of a field row for `this.status = status`. A separate class-field syntax probe for that class does not apply.

A file catalogue row establishes presence. Parser output establishes symbols. A printed signature is text. Structured types, defaults and annotation provenance are separate data. The source return expression and its call or reference rows are separate again. A route declaration, literal URL and imported view each require their own evidence. A resolved edge names a concrete destination. For external imports, the matrix measures recorded references. The library-call row measures resolution to a concrete definition, with installed dependencies excluded. Angular cells use final evidence where available, and provisional evidence where identified below. Results describe the sampled fixtures and query surfaces. The evidence tables pair source lines and probe IDs. Each language matrix omits rows that are inapplicable to all its fixtures. The replay appendix gives exact arguments.

Links open the integrated checkout directories. The evidence below uses the frozen commits listed in [Snapshots and provenance](#snapshots-and-provenance).

The audit compares each real source construct with a narrowly scoped query in the corresponding fixture. It checks which files were catalogued, which yielded symbols, how declarations were printed, what the structured metadata API returned, and whether a reference or graph edge resolved. The probes use TOON, including the payload of two Python JSON envelope checks. All fixture runs use frozen Git archives and independent temporary indexes. No project server was run. The Svelte diff control alone alters source, changing one expression in a separate temporary Git copy.

Source paths below are relative to the named fixture. Fixture names in probe IDs match the replay directories. The setup pins the feature fixtures by Git tree object ID. In the evidence tables, abbreviated queries expand to `mct-cli --root "$root" call --tool TOOL --args '…'`. The metadata helper is marked `details`. Probe IDs identify exact commands and arguments in the [replay appendix](#probe-replay-appendix). Alias, receiver and direct-declaration evidence describe different strengths of attribution. A successful name search alone never establishes a dependency or call graph edge.

## Coverage boundaries

The [library support contract](../docs/01-architecture/library-support.md) covers additional surfaces. Dependency manifest sections, CommonJS exports, Next.js entry-point hints and special files (middleware, proxy and instrumentation), Astro inline scripts and middleware, Vue event/slot variants and Angular stylesheet URLs were outside these probes. Angular tested the `templateUrl` path, import resolution and two bindings. Generic JS/TS call attribution and template relationships are separate features. No result here establishes runtime URL behavior, framework-wide syntax support or that all parser surfaces were exercised. Go and Java are outside this audit.

## Snapshots and provenance

| Scope | Source and indexing roots |
|---|---|
| Seven JS/TS frameworks | Commit `b89717b99668993911db70412b9553940b995d10`. Fourteen independent indexes in a fresh archive under `examples/javascript-typescript/`. |
| Svelte follow-up | Storefront from `b89717b99668993911db70412b9553940b995d10` under `examples/javascript-typescript/svelte`. Endpoint fixture pinned by tree `29fa5e09f07ac93dbee1dd0033c196520e8cf3f4`. Init reported 71 parsed and 761 symbols with one CSS syntax error at `src/app.css:84` for the storefront, and 14 parsed and 57 symbols for the endpoint fixture. |
| Angular provisional | Integration commit `915c3b25aaacfacdc8a718d05e6ad9b8dff4ecd1`. Its Angular subtree matches feature commit `f518cbaa43aa7a8df42db26d4137f785b0c3ba49` and cherry-pick `71ef17e9` (tree `43a10b27626b906fcea33e27e8c01413135ff9a4`). Original queries ran in a separate archive under `examples/javascript-typescript/angular`. Init reported 96 parsed, 1,304 symbols and two HTML errors. |
| Angular final | Integration commit `9291cebba05409fcd6b583555a38c35530e31895` after `745ec413` and the cart-concurrency refinement. Final replay used a fresh archive under `examples/javascript-typescript/angular`. Init reported 97 parsed, 1,328 symbols and the same two HTML errors. The follow-up checks ran separately from this replay. |
| Django and Flask | Same `b89717b99668993911db70412b9553940b995d10` commit. Two independently indexed fixture roots in a fresh archive under `examples/python/`. Django init reported 110 parsed and 1,273 symbols. Flask reported 73 parsed and 1,170 symbols. |
| Laravel | Commit `2be1d151` (local, unpushed), tree `examples/php/laravel`, one fresh archive copy indexed with `mct-cli 0.4.0` (SHA-256 `ed1aac8d14189f7519c84b42c58c1dfc929d84ae234d922965ec4753f922fe1b`, the installed `~/.cargo/bin` build; it differs from the JS/TS and Python CLI SHA above). Init reported 113 parsed and 1,151 symbols. |
| Spring Boot | Commit `d4a0f933` (local, unpushed), tree `examples/java/spring-boot`, one fresh archive copy indexed with `mct-cli 0.4.0`; an earlier copy of `ec3ac985` differed in three error templates, and `83e7e28c` lacked the return and stock locking fixes (`ReturnService.java`, `InventoryService.java`, `ShippingService.java`, the new `Locks.java`) the later admin template, redirect, coupon-lock and cart-limit fixes, and ten concurrency and regression tests. | Local `mct-cli`, `init --force`, tool queries only; the live checkout was never indexed. |

Fixture probes used MCT CLI 0.4.0, SHA-256 `ad22a7ca3951fe564a8d44852a41a2c0f20feece8af5ddf175b264ec4d87595f`. The JS/TS audit attributes the build to `0bb0e83a` using the Pompano integration build log, reflog and unchanged Cargo and crate sources through the next storefront commit. Angular's original and follow-up reports cite that build revision. The Python auditor marked the exact executable source revision **unverified**. The fingerprint identifies the artifact used across the three reports. The binary has no verified embedded revision ID.

The Python auditor records an accidental checkout-index creation in **hake**. An initial scoped `status` returned zero indexed files and symbols. The following `call --tool find_symbol` for `build_registry` automatically populated the index. The auditor stopped live lookups and left that index in its resulting state. The JS/TS auditor's initial real-checkout status and query hit a writer coordination timeout. Those initial attempts used the installed CLI 0.4.0 with SHA-256 `ed1aac8d14189f7519c84b42c58c1dfc929d84ae234d922965ec4753f922fe1b`. Every fixture result in this report comes from temporary copies. Consolidation used Git reads, the supplied artifacts and the fresh final Angular replay. The real checkout was clean at final integration. The consolidation and this document update left its index untouched. The connected MCP root remains unverified.

## Modernizr export name and npm alias varied separately (Item 111)

Follow-up to Item 110 with the project file still named `lib/modernizr.js`. The project's export name and the local binding of the npm named import are changed one at a time. No parser, storefront, resolver or runtime code changed. Item 110's four copies print the same rows as before.

The fixture is the same [`library-indexing/modernizr-package-homonym`](library-indexing/modernizr-package-homonym). `src/aliased.js` is `named.js` with `import { build as compile } from "modernizr"`. `src/variants/export-renamed.js` (exports `assemble`) and `src/variants/export-as-alias.js` (exports `compile`) are copied over `lib/modernizr.js`. Each new copy also holds `member.js`, the npm member-call control. The last two copies index the project file as `lib/flags.js`.

`run.mjs` on Node 24.12.0 with `modernizr` 3.13.1 prints `member modernizr`, `named modernizr`, `aliased modernizr`, `localNamed project` and `localMember project`. The aliased binding runs the npm Node builder, not a project function or the browser global. Context7 was not available.

| Copy | Project file and export | npm binding | Import row (`find_references`) | File edge | Named call (`to` is `build`) |
|---|---|---|---|---|---|
| `decoy` (Item 110) | `modernizr.js`, `build` | `build` | `build`, `resolved` to `modernizr.js:2` | yes | `resolved` to `build` |
| `export-renamed` | `modernizr.js`, `assemble` | `build` | `build`, `unresolved` | no | `unresolved` |
| `import-aliased` | `modernizr.js`, `build` | `compile` | `compile`, `unresolved` | no | `resolved` to `build` |
| `export-as-alias` | `modernizr.js`, `compile` | `compile` | `compile`, `resolved` to `modernizr.js:2` | yes | `unresolved` |
| `other-basename` | `flags.js`, `build` | `build` and `compile` | both `unresolved` | no | both `unresolved` |
| `other-basename-as-alias` | `flags.js`, `compile` | `compile` | `compile`, `unresolved` | no | `unresolved` |

Resolved rows show `declared` evidence and one candidate. `Modernizr.build` on the npm default import is `external` with no target in every copy.

| Question | Observed in these copies | Result |
|---|---|---|
| Import-to-definition link | Needs the `modernizr` file name and a symbol named like the local alias. The original exported name is not followed | ❌ (false link in `export-as-alias`; npm imports should stay external) |
| File edge | Present exactly when the import row is `resolved`. The file name alone gives none | ❌ (same false link) |
| Named call | Recorded under the original exported name `build`, never `compile`. Resolves only with the `modernizr` file name and a project `build`, with or without a resolved import row | ❌ (false link in `import-aliased`) |
| Member call | `external` whatever the export name, alias or file name | ✅ |

In `import-aliased`, `get_dependency_graph` lists `compile` as an external import and draws no edge, while `find_calls` links the same binding's call to the project file. In `export-as-alias` it is the reverse.

The basename controls show that the `modernizr` file name is necessary for these links, and `export-renamed` shows that it is not sufficient. That the cause is the last-segment reduction of the module name, and that the call and the import are resolved by separate paths, is inferred from these rows, not from a source-level test.

Missing or ambiguous rows: `find_symbol compile` finds nothing in `import-aliased`, and no row connects `compile` to `build`. `find_callers compile` is empty in every copy that holds `aliased.js`, although `aliased.js` calls `compile`. The `Modernizr` default import is `unresolved` while its member call is `external`. No row has more than one candidate. Not probed: an aliased import of the local file, `require`, namespace imports, dynamic `import()`, TypeScript, a generated browser build and the storefront.

The run used `mct-cli` 0.4.0 built from `git archive 185da0655d5f6c3283e54e19efd11d690ee40807` with `rustc` 1.96.0 (debug, `--locked`), SHA-256 `332ceb0fb998a3227fa2b7e76a8735bbd50e8832cafdfe9353b7409d8f6d5f0a`. `Cargo.toml`, `Cargo.lock` and `crates` are identical at `5154eb60a63bea3662c7208eb47a0f12b3846e8c`. Reproduce with the Item 110 commands above, using either commit for the CLI archive.


## Shared query diagnostics

- On 2026-12-20, exploratory CLI calls supplied `tool` instead of `name` to `get_tool_schema`, or supplied `format: json` and got `format must be one of text, toon — got json`. The replay uses the corrected arguments. A supplemental JSON wrapper attempt put `--json` at the CLI root and returned `error: unexpected argument '--json' found`. The helper correction briefly omitted the `call` subcommand and returned `error: unexpected argument '--tool' found` for TOON commands. Final outputs were regenerated successfully with `call --json` or `call` as applicable. The corrected probe arguments are in the appendix.
- This audit ran the indexer and its query API. It did not run framework servers or certify runtime route/template behavior.

### Remaining unverified surfaces

The matrix marks untested default bindings in Angular, Astro, Express, Next.js, Nuxt and Vue, unsampled lazy imports and template binding forms, library-call resolution in Angular, and structured Python and Angular annotations. There is no separate Angular inferred-return or anonymous-callback attribution probe. Parsed Angular templates and the two failed templates are accounted for individually. The final replay did not repeat provisional global/local, utility signature or standalone parameter-symbol probes. See the [coverage boundaries](#coverage-boundaries) for framework contracts beyond these samples.

## Reproduce the probes

Keep every indexing command in a fresh archive. Set `REPO` to the absolute path of a Git checkout containing this publication branch and `MCT_CLI` to the absolute path of the matching executable. Check its version and SHA-256 against the provenance above.

The commands below use the publication commits. Each carries the same Git tree for the fixtures archived from its historical audit snapshot. The companion feature trees have the same object IDs in both histories.

| Historical audit snapshot | Publication commit |
|---|---|
| `b89717b99668993911db70412b9553940b995d10` | `5b41332b767b7de347b106a2ca0fb83680b9e7b2` |
| `915c3b25aaacfacdc8a718d05e6ad9b8dff4ecd1` | `a15537bb8211a70a2678a5bd3876016fbddab641` |
| `9291cebba05409fcd6b583555a38c35530e31895` | `ad5703e1cff98551fa6bc803de9d986dbeac8ebf` |

```sh
set -eu
: "${REPO:?Set an absolute checkout path}" "${MCT_CLI:?Set an absolute CLI path}"
audit=$(mktemp -d "${TMPDIR:-/tmp}/mct-storefront-audit.XXXXXX")
frozen=5b41332b767b7de347b106a2ca0fb83680b9e7b2
provisional=a15537bb8211a70a2678a5bd3876016fbddab641
final=ad5703e1cff98551fa6bc803de9d986dbeac8ebf
mct() { "$MCT_CLI" --root "$root" "$@"; }

extract() (
  destination=$1
  shift
  mkdir -p "$destination"
  git -C "$REPO" archive "$@" |
    tar -xf - -C "$destination" \
      --exclude=.mct-index --exclude=node_modules --exclude=dist \
      --exclude=.next --exclude=.nuxt --exclude=.output --exclude=.svelte-kit \
      --exclude=build --exclude=coverage --exclude=__pycache__ --exclude=.venv
)

"$MCT_CLI" --version
shasum -a 256 "$MCT_CLI"

path=examples/javascript-typescript/angular
extract "$audit/angular-provisional" "$provisional" "$path"
extract "$audit/angular-final" "$final" "$path"
for snapshot in angular-provisional angular-final; do
  root="$audit/$snapshot/$path"
  mct init --no-obsidian
done
for fixture in astro express nextjs nuxt react svelte vue; do
  path="examples/javascript-typescript/$fixture"
  extract "$audit/frozen" "$frozen" "$path"
  root="$audit/frozen/$path"
  mct init --no-obsidian
  mct status
done
while read -r fixture tree <&3; do
  root="$audit/frozen/examples/javascript-typescript/$fixture"
  extract "$root" "$tree"
  mct init --no-obsidian
  mct status
done 3<<'FEATURE_TREES'
astro-reviews 48b77978d2fe29ddf7779f0d1c9c6fc335b18999
express-nested-routers b8ecee9de73dae363a2c8ef0e987f5c14074d868
nextjs-grouped-routes aec732d2194eb898a6935e53d5d5e1e0165bb06d
nuxt-product-api 46fc7c9f4176ae2d65c41b7ec33ef3b96f793bff
react-data-router 2d75b6f490f908cc8a38a9c98f5e8a0a6a89cdd3
svelte-store-and-endpoints 29fa5e09f07ac93dbee1dd0033c196520e8cf3f4
vue-cart-composable 1f12f1c1039f1513533c15f9822b491602deba74
FEATURE_TREES
for fixture in django flask; do
  path="examples/python/$fixture"
  extract "$audit/frozen" "$frozen" "$path"
  root="$audit/frozen/$path"
  mct init --no-obsidian
done
for fixture in javascript-typescript/astro javascript-typescript/express javascript-typescript/react python/django python/flask; do
  path="examples/$fixture"
  extract "$audit/exports" "$frozen" "$path"
  root="$audit/exports/$path"
  mct init --no-obsidian
done
```

The original 14-root JS/TS run used plain `init`. This recipe uses `init --no-obsidian` to omit the optional Obsidian output. The export follow-up uses separate temporary copies for five fixtures.

### Structured metadata helper

The JS/TS reports used the public `Index::open_existing_read_only` and `symbol_details` API against the temporary indexes. The probed CLI's symbol output exposes signatures as text. Use the same crate artifact and dependent libraries built with Rust 1.96.0. Set `MCT_DEPS` to their absolute directory and `MCT_INDEX_RLIB` to the absolute path of the matching `mct_index` artifact. The original used `libmct_index-c1d9f3a62c5bf5db.rlib`. Save the source below to `$audit/details.rs` before compiling.

```sh
rustc +1.96.0 --edition=2024 -L "dependency=$MCT_DEPS" \
  --extern "mct_index=$MCT_INDEX_RLIB" "$audit/details.rs" -o "$audit/details"
```

<details>
<summary>Source for <code>details.rs</code></summary>

```rust
use mct_index::{ExcludeSet, Index};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [root, path, line, name] = args.as_slice() else {
        return Err("expected ROOT PATH LINE NAME".into());
    };
    let root = Path::new(root);
    let index = Index::open_existing_read_only(
        root,
        &root.join(".mct-index/index.sqlite3"),
        ExcludeSet::default(),
    )?;
    match index.symbol_details(path, line.parse()?, name)? {
        None => println!("detail: null"),
        Some(detail) => {
            println!("parameters_known: {}", detail.parameters_known);
            println!("return_type: {}", cell(&detail.return_type));
            println!("return_source: {}", cell(&detail.return_source));
            println!("parameters[{}]{{name,type,type_source,default,kind}}:", detail.parameters.len());
            for parameter in detail.parameters {
                println!("  {},{},{},{},{}", cell(&parameter.name), cell(&parameter.type_text),
                    cell(&parameter.type_source), cell(&parameter.default_text), parameter.kind);
            }
        }
    }
    Ok(())
}

fn cell(value: &Option<String>) -> String {
    value.as_ref().map_or_else(|| "null".into(), |text| format!("{text:?}"))
}
```

</details>

## Probe replay appendix

Run the setup above first. These commands retain the 249 original JS/TS query and metadata probes, the Angular and Python probes, and the additional export checks. Each comment identifies the original probe within its fixture. Status and init are setup commands outside the 249 count. The `angular-final/init` evidence comes from `init --no-obsidian` in the final Angular setup. Paths and IDs in the detail tables use `fixture/probe`. Inline excerpts and the detail tables record representative observations from these commands.

### JavaScript/TypeScript replay

<details>
<summary>angular-provisional (19 probes)</summary>

```sh
root="$audit/angular-provisional/examples/javascript-typescript/angular"
mct call --tool find_symbol --args '{"name":"summary"}'  # more
mct call --tool find_symbol --args '{"name":"products"}'  # more
mct call --tool find_symbol --args '{"name":"slug"}'  # more
mct call --tool find_symbol --args '{"name":"message"}'  # more
mct call --tool find_calls --args '{"function":"filterProducts"}'  # more
mct call --tool find_calls --args '{"function":"add"}'  # more
mct call --tool find_references --args '{"symbol":"menuOpen"}'  # more
mct call --tool search_symbols_like --args '{"query":"cart"}'  # more
mct call --tool find_symbol --args '{"name":"currency"}'  # queries
mct call --tool find_symbol --args '{"name":"filterProducts"}'  # queries
mct call --tool find_symbol --args '{"name":"term"}'  # queries
mct call --tool find_symbol --args '{"name":"CartService"}'  # queries
mct call --tool find_symbol --args '{"name":"add"}'  # queries
mct call --tool find_symbol --args '{"name":"routes"}'  # queries
mct call --tool find_symbol --args '{"name":"queryString"}'  # queries
mct call --tool get_dependency_graph --args '{"module":"src/app/app.routes.ts"}'  # queries
mct call --tool get_dependency_graph --args '{"module":"src/app/shared/header.component.ts"}'  # queries
mct call --tool find_references --args '{"symbol":"ApiService"}'  # queries
mct call --tool find_references --args '{"symbol":"routerLink"}'  # queries
```

</details>

<details>
<summary>angular-final (19 probes)</summary>

```sh
root="$audit/angular-final/examples/javascript-typescript/angular"
mct call --tool list_symbols --args '{"path":"src/app/core/action.ts","format":"toon"}'  # action
mct call --tool find_calls --args '{"function":"add","path":"src/app/core/cart.service.ts","format":"toon"}'  # add-calls
mct call --tool find_symbol --args '{"name":"add","path":"src/app/core/cart.service.ts","format":"toon"}'  # add
mct call --tool list_symbols --args '{"path":"src/app/pages/admin.component.html","format":"toon"}'  # admin-template
mct call --tool find_references --args '{"symbol":"menuOpen","format":"toon"}'  # binding
mct call --tool find_symbol --args '{"name":"change","path":"src/app/pages/cart.component.ts","format":"toon"}'  # cart-change
mct call --tool list_symbols --args '{"path":"src/app/pages/cart.component.html","format":"toon"}'  # cart-template
mct call --tool find_references --args '{"symbol":"/cart","format":"toon"}'  # cart-url
mct call --tool list_symbols --args '{"path":"src/app/pages/catalog.component.html","format":"toon"}'  # catalog-template
mct call --tool find_references --args '{"symbol":"load","path":"src/app/pages/checkout.component.ts","format":"toon"}'  # checkout-load
mct call --tool find_references --args '{"symbol":"ApiService","path":"src/app/core/cart.service.ts","format":"toon"}'  # di
mct call --tool get_dependency_graph --args '{"module":"src/app/shared/header.component.ts","depth":1,"format":"toon"}'  # header
mct call --tool list_symbols --args '{"path":"src/app/pages/order-detail.component.html","format":"toon"}'  # order-template
mct call --tool find_references --args '{"symbol":"message","path":"src/app/core/cart.service.ts","format":"toon"}'  # return-expr
mct call --tool get_dependency_graph --args '{"module":"src/app/app.routes.ts","depth":1,"format":"toon"}'  # route-graph
mct call --tool find_references --args '{"symbol":"routerLink","format":"toon"}'  # router-link
mct call --tool find_symbol --args '{"name":"routes","path":"src/app/app.routes.ts","format":"toon"}'  # routes
mct call --tool find_references --args '{"symbol":"CatalogComponent","path":"src/app/app.routes.ts","format":"toon"}'  # static-import
mct call --tool find_symbol --args '{"name":"summary","path":"src/app/core/cart.service.ts","format":"toon"}'  # summary
```

</details>

<details>
<summary>astro (17 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/astro"
mct call --tool list_symbols --args '{"path":"src/lib/money.ts","limit":500,"format":"toon"}'  # symbols.src_lib_money.ts
mct call --tool find_symbol --args '{"path":"src/lib/money.ts","name":"formatPrice","format":"toon"}'  # default.signature
"$audit/details" "$root" src/lib/money.ts 1 formatPrice  # default.metadata
mct call --tool list_symbols --args '{"path":"src/lib/payments.ts","limit":500,"format":"toon"}'  # symbols.src_lib_payments.ts
mct call --tool find_symbol --args '{"path":"src/lib/payments.ts","name":"charge","format":"toon"}'  # method.signature
"$audit/details" "$root" src/lib/payments.ts 18 charge  # method.metadata
mct call --tool list_symbols --args '{"path":"src/pages/api/favorites.ts","limit":500,"format":"toon"}'  # symbols.src_pages_api_favorites.ts
mct call --tool find_symbol --args '{"path":"src/pages/api/favorites.ts","name":"POST","format":"toon"}'  # handler.signature
"$audit/details" "$root" src/pages/api/favorites.ts 8 POST  # handler.metadata
mct call --tool get_dependency_graph --args '{"module":"src/pages/index.astro","depth":1,"limit":100,"format":"toon"}'  # template.imports
mct call --tool find_references --args '{"symbol":"ProductCard","limit":100,"format":"toon"}'  # render.ref
mct call --tool find_files --args '{"path":"src/pages","limit":120,"output_format":"toon"}'  # pages.files
mct call --tool find_references --args '{"symbol":"/products","limit":100,"format":"toon"}'  # page.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/products\"","limit":12,"format":"toon"}'  # page.url.literal
mct call --tool find_references --args '{"symbol":"/api/favorites","limit":100,"format":"toon"}'  # endpoint.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/api/favorites\"","limit":12,"format":"toon"}'  # endpoint.url.literal
mct call --tool list_symbols --args '{"path":"src/pages/index.astro","limit":500,"format":"toon"}'  # template.symbols
```

</details>

<details>
<summary>astro-reviews (12 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/astro-reviews"
mct call --tool list_symbols --args '{"path":"src/pages/api/reviews/[id].json.ts","limit":500,"format":"toon"}'  # symbols.src_pages_api_reviews_[id].json.ts
mct call --tool find_symbol --args '{"path":"src/pages/api/reviews/[id].json.ts","name":"GET","format":"toon"}'  # satisfies.signature
"$audit/details" "$root" 'src/pages/api/reviews/[id].json.ts' 6 GET  # satisfies.metadata
mct call --tool list_symbols --args '{"path":"src/pages/products/[id].astro","limit":500,"format":"toon"}'  # symbols.src_pages_products_[id].astro
mct call --tool find_symbol --args '{"path":"src/pages/products/[id].astro","name":"getStaticPaths","format":"toon"}'  # frontmatter.signature
"$audit/details" "$root" 'src/pages/products/[id].astro' 8 getStaticPaths  # frontmatter.metadata
mct call --tool get_dependency_graph --args '{"module":"src/pages/products/[id].astro","depth":1,"limit":100,"format":"toon"}'  # page.imports
mct call --tool find_calls --args '{"path":"src/pages/products/[id].astro","function":"getStaticPaths","limit":100,"format":"toon"}'  # page.calls
mct call --tool find_references --args '{"symbol":"render","limit":100,"format":"toon"}'  # frontmatter.ref
mct call --tool find_files --args '{"path":"src/pages","limit":120,"output_format":"toon"}'  # pages.files
mct call --tool find_references --args '{"symbol":"Content","path":"src/pages/products/[id].astro","format":"toon"}'  # content.render
mct call --tool find_references --args '{"symbol":"Reviews","path":"src/pages/products/[id].astro","format":"toon"}'  # reviews.render
```

</details>

<details>
<summary>astro export checks</summary>

```sh
root="$audit/exports/examples/javascript-typescript/astro"
mct call --tool get_dependency_graph --args '{"module":"src/lib/store.ts","format":"toon"}'  # exports/astro
mct call --tool find_references --args '{"symbol":"formatPrice","format":"toon"}'  # exports/astro
```

</details>

<details>
<summary>express (26 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/express"
mct call --tool list_symbols --args '{"path":"src/web/http.js","limit":500,"format":"toon"}'  # symbols.src_web_http.js
mct call --tool find_symbol --args '{"path":"src/web/http.js","name":"safeNext","format":"toon"}'  # default.signature
"$audit/details" "$root" src/web/http.js 24 safeNext  # default.metadata
mct call --tool list_symbols --args '{"path":"src/app.js","limit":500,"format":"toon"}'  # symbols.src_app.js
mct call --tool find_symbol --args '{"path":"src/app.js","name":"createApp","format":"toon"}'  # app.signature
"$audit/details" "$root" src/app.js 18 createApp  # app.metadata
mct call --tool get_dependency_graph --args '{"module":"src/routes/products.js","depth":1,"limit":100,"format":"toon"}'  # router.imports
mct call --tool find_calls --args '{"path":"src/controllers/products.js","function":"indexProducts","limit":100,"format":"toon"}'  # controller.calls
mct call --tool find_calls --args '{"path":"src/controllers/products.js","function":"showProduct","limit":100,"format":"toon"}'  # show.calls
mct call --tool find_references --args '{"symbol":"productsRouter","limit":100,"format":"toon"}'  # router.ref
mct call --tool find_references --args '{"symbol":"indexProducts","limit":100,"format":"toon"}'  # controller.ref
mct call --tool find_references --args '{"symbol":"product-card","limit":100,"format":"toon"}'  # include.ref
mct call --tool find_files --args '{"path":"views/products","limit":120,"output_format":"toon"}'  # ejs.files
mct call --tool find_files --args '{"path":"views/partials/product-card.ejs","limit":120,"output_format":"toon"}'  # partial.file
mct call --tool find_references --args '{"symbol":"/products","limit":100,"format":"toon"}'  # route.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/products\"","limit":12,"format":"toon"}'  # route.url.literal
mct call --tool find_references --args '{"symbol":"products/index","limit":100,"format":"toon"}'  # view.name.ref
mct call --tool hybrid_search_like --args '{"query":"\"products/index\"","limit":12,"format":"toon"}'  # view.name.literal
mct call --tool find_references --args '{"symbol":"products/show","limit":100,"format":"toon"}'  # view.show.ref
mct call --tool hybrid_search_like --args '{"query":"\"products/show\"","limit":12,"format":"toon"}'  # view.show.literal
mct call --tool find_path --args '{"from":"showProduct","from_path":"src/controllers/products.js","to":"show","to_path":"views/products/show.ejs","direction":"references","format":"toon"}'  # view.path
mct call --tool list_symbols --args '{"path":"src/routes/products.js","limit":500,"format":"toon"}'  # router.symbols
mct call --tool list_symbols --args '{"path":"views/products/index.ejs","limit":500,"format":"toon"}'  # ejs.symbols
mct call --tool list_symbols --args '{"path":"views/products/show.ejs","limit":500,"format":"toon"}'  # ejs.show.symbols
mct call --tool find_references --args '{"symbol":"get","limit":100,"path":"src/routes/products.js","format":"toon"}'  # get.ref
mct call --tool find_references --args '{"symbol":"use","limit":100,"path":"src/app.js","format":"toon"}'  # mount.ref
```

</details>

<details>
<summary>express-nested-routers (20 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/express-nested-routers"
mct call --tool list_symbols --args '{"path":"src/domain/products/repository.js","limit":500,"format":"toon"}'  # symbols.src_domain_products_repository.js
mct call --tool find_symbol --args '{"path":"src/domain/products/repository.js","name":"insert","format":"toon"}'  # method.signature
"$audit/details" "$root" src/domain/products/repository.js 13 insert  # method.metadata
mct call --tool list_symbols --args '{"path":"src/http/middleware/validate.js","limit":500,"format":"toon"}'  # symbols.src_http_middleware_validate.js
mct call --tool find_symbol --args '{"path":"src/http/middleware/validate.js","name":"validateBody","format":"toon"}'  # outer.signature
"$audit/details" "$root" src/http/middleware/validate.js 4 validateBody  # outer.metadata
mct call --tool find_symbol --args '{"path":"src/http/middleware/validate.js","name":"validate","format":"toon"}'  # nested.signature
"$audit/details" "$root" src/http/middleware/validate.js 5 validate  # nested.metadata
mct call --tool list_symbols --args '{"path":"src/http/routes/products.js","limit":500,"format":"toon"}'  # symbols.src_http_routes_products.js
mct call --tool find_symbol --args '{"path":"src/http/routes/products.js","name":"productsRouter","format":"toon"}'  # router.signature
"$audit/details" "$root" src/http/routes/products.js 5 productsRouter  # router.metadata
mct call --tool get_dependency_graph --args '{"module":"src/http/routes/products.js","depth":1,"limit":100,"format":"toon"}'  # router.imports
mct call --tool find_calls --args '{"path":"src/http/routes/products.js","function":"productsRouter","limit":100,"format":"toon"}'  # router.calls
mct call --tool find_references --args '{"symbol":"reviewsRouter","limit":100,"format":"toon"}'  # router.ref
mct call --tool find_references --args '{"symbol":"forProduct","limit":100,"format":"toon"}'  # injected.ref
mct call --tool find_path --args '{"from":"productsRouter","from_path":"src/http/routes/products.js","to":"reviewsRouter","to_path":"src/http/routes/reviews.js","direction":"references","format":"toon"}'  # router.path
mct call --tool find_references --args '{"symbol":"/:productId/reviews","limit":100,"format":"toon"}'  # nested.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/:productId/reviews\"","limit":12,"format":"toon"}'  # nested.url.literal
mct call --tool find_symbol --args '{"path":"src/domain/products/repository.js","name":"#rows","format":"toon"}'  # scope.field
mct call --tool list_symbols --args '{"path":"src/http/routes/products.js","limit":200,"format":"toon"}'  # callback.symbols
```

</details>

<details>
<summary>express export checks</summary>

```sh
root="$audit/exports/examples/javascript-typescript/express"
mct call --tool get_dependency_graph --args '{"module":"src/domain/services.js","format":"toon"}'  # exports/express
mct call --tool find_references --args '{"symbol":"placeOrder","format":"toon"}'  # exports/express
mct call --tool find_references --args '{"symbol":"AppError","format":"toon"}'  # exports/express
```

</details>

<details>
<summary>nextjs (23 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/nextjs"
mct call --tool list_symbols --args '{"path":"lib/money.ts","limit":500,"format":"toon"}'  # symbols.lib_money.ts
mct call --tool find_symbol --args '{"path":"lib/money.ts","name":"formatPrice","format":"toon"}'  # default.signature
"$audit/details" "$root" lib/money.ts 4 formatPrice  # default.metadata
mct call --tool list_symbols --args '{"path":"lib/pricing.ts","limit":500,"format":"toon"}'  # symbols.lib_pricing.ts
mct call --tool find_symbol --args '{"path":"lib/pricing.ts","name":"rejection","format":"toon"}'  # method.signature
"$audit/details" "$root" lib/pricing.ts 47 rejection  # method.metadata
mct call --tool list_symbols --args '{"path":"app/api/products/route.ts","limit":500,"format":"toon"}'  # symbols.app_api_products_route.ts
mct call --tool find_symbol --args '{"path":"app/api/products/route.ts","name":"GET","format":"toon"}'  # handler.signature
"$audit/details" "$root" app/api/products/route.ts 3 GET  # handler.metadata
mct call --tool list_symbols --args '{"path":"app/layout.tsx","limit":500,"format":"toon"}'  # symbols.app_layout.tsx
mct call --tool find_symbol --args '{"path":"app/layout.tsx","name":"RootLayout","format":"toon"}'  # layout.signature
"$audit/details" "$root" app/layout.tsx 17 RootLayout  # layout.metadata
mct call --tool get_dependency_graph --args '{"module":"app/page.tsx","depth":1,"limit":100,"format":"toon"}'  # page.imports
mct call --tool find_calls --args '{"path":"app/api/products/route.ts","function":"GET","limit":100,"format":"toon"}'  # endpoint.calls
mct call --tool find_references --args '{"symbol":"ProductCard","limit":100,"format":"toon"}'  # render.ref
mct call --tool find_references --args '{"symbol":"Link","limit":100,"format":"toon"}'  # link.component.ref
mct call --tool find_files --args '{"path":"app","limit":120,"output_format":"toon"}'  # app.files
mct call --tool find_files --args '{"path":"pages","limit":120,"output_format":"toon"}'  # pages.files
mct call --tool find_references --args '{"symbol":"/products","limit":100,"format":"toon"}'  # page.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/products\"","limit":12,"format":"toon"}'  # page.url.literal
mct call --tool find_path --args '{"from":"HomePage","from_path":"app/page.tsx","to":"ProductsPage","to_path":"app/products/page.tsx","direction":"references","format":"toon"}'  # route.path
mct call --tool find_files --args '{"path":"src/pages","limit":120,"output_format":"toon"}'  # src.pages.files
mct call --tool find_symbol --args '{"path":"lib/money.ts","name":"locale","format":"toon"}'  # scope.shadow
```

</details>

<details>
<summary>nextjs-grouped-routes (10 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/nextjs-grouped-routes"
mct call --tool list_symbols --args '{"path":"app/api/products/[slug]/route.ts","limit":500,"format":"toon"}'  # symbols.app_api_products_[slug]_route.ts
mct call --tool find_symbol --args '{"path":"app/api/products/[slug]/route.ts","name":"GET","format":"toon"}'  # handler.signature
"$audit/details" "$root" 'app/api/products/[slug]/route.ts' 3 GET  # handler.metadata
mct call --tool get_dependency_graph --args '{"module":"app/(shop)/page.tsx","depth":1,"limit":100,"format":"toon"}'  # group.imports
mct call --tool find_calls --args '{"path":"app/api/products/[slug]/route.ts","function":"GET","limit":100,"format":"toon"}'  # endpoint.calls
mct call --tool find_files --args '{"path":"app","limit":120,"output_format":"toon"}'  # app.files
mct call --tool find_files --args '{"path":"pages","limit":120,"output_format":"toon"}'  # pages.files
mct call --tool find_files --args '{"path":"src/pages","limit":120,"output_format":"toon"}'  # src.pages.files
mct call --tool find_references --args '{"symbol":"/products/","limit":100,"format":"toon"}'  # dynamic.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/products/\"","limit":12,"format":"toon"}'  # dynamic.url.literal
```

</details>

<details>
<summary>nuxt (26 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/nuxt"
mct call --tool list_symbols --args '{"path":"server/lib/pricing.ts","limit":500,"format":"toon"}'  # symbols.server_lib_pricing.ts
mct call --tool find_symbol --args '{"path":"server/lib/pricing.ts","name":"find","format":"toon"}'  # method.signature
"$audit/details" "$root" server/lib/pricing.ts 100 find  # method.metadata
mct call --tool list_symbols --args '{"path":"server/utils/http.ts","limit":500,"format":"toon"}'  # symbols.server_utils_http.ts
mct call --tool find_symbol --args '{"path":"server/utils/http.ts","name":"idParam","format":"toon"}'  # default.signature
"$audit/details" "$root" server/utils/http.ts 31 idParam  # default.metadata
mct call --tool find_symbol --args '{"path":"server/utils/http.ts","name":"storeHandler","format":"toon"}'  # inferred.signature
"$audit/details" "$root" server/utils/http.ts 6 storeHandler  # inferred.metadata
mct call --tool list_symbols --args '{"path":"shared/validation.ts","limit":500,"format":"toon"}'  # symbols.shared_validation.ts
mct call --tool find_symbol --args '{"path":"shared/validation.ts","name":"text","format":"toon"}'  # assigned_arrow.signature
"$audit/details" "$root" shared/validation.ts 16 text  # assigned_arrow.metadata
mct call --tool list_symbols --args '{"path":"server/api/products.get.ts","limit":500,"format":"toon"}'  # symbols.server_api_products.get.ts
mct call --tool get_dependency_graph --args '{"module":"app/pages/index.vue","depth":1,"limit":100,"format":"toon"}'  # page.imports
mct call --tool find_calls --args '{"path":"server/utils/http.ts","function":"idParam","limit":100,"format":"toon"}'  # util.calls
mct call --tool find_references --args '{"symbol":"NuxtPage","limit":100,"format":"toon"}'  # page.shell.ref
mct call --tool find_references --args '{"symbol":"useFetch","limit":100,"format":"toon"}'  # fetch.ref
mct call --tool find_files --args '{"path":"app/pages","limit":120,"output_format":"toon"}'  # pages.files
mct call --tool find_references --args '{"symbol":"/api/products","limit":100,"format":"toon"}'  # endpoint.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/api/products\"","limit":12,"format":"toon"}'  # endpoint.url.literal
mct call --tool find_path --args '{"from":"index","from_path":"app/pages/index.vue","to":"products.get","to_path":"server/api/products.get.ts","direction":"references","format":"toon"}'  # endpoint.path
mct call --tool list_symbols --args '{"path":"app/pages/index.vue","limit":500,"format":"toon"}'  # sfc.symbols
mct call --tool find_files --args '{"path":"server/api/products.get.ts","limit":120,"output_format":"toon"}'  # api.file
mct call --tool find_symbol --args '{"path":"app/pages/index.vue","name":"search","format":"toon"}'  # sfc.signature
"$audit/details" "$root" app/pages/index.vue 12 search  # sfc.metadata
mct call --tool find_symbol --args '{"path":"server/lib/pricing.ts","name":"db","format":"toon"}'  # scope.field
mct call --tool list_symbols --args '{"path":"app/app.vue","limit":100,"format":"toon"}'  # shell.symbols
```

</details>

<details>
<summary>nuxt-product-api (11 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/nuxt-product-api"
mct call --tool list_symbols --args '{"path":"server/api/products/index.get.ts","limit":500,"format":"toon"}'  # symbols.server_api_products_index.get.ts
mct call --tool get_dependency_graph --args '{"module":"app/pages/index.vue","depth":1,"limit":100,"format":"toon"}'  # page.imports
mct call --tool find_references --args '{"symbol":"defineEventHandler","limit":100,"format":"toon"}'  # handler.ref
mct call --tool find_references --args '{"symbol":"ProductCard","limit":100,"format":"toon"}'  # render.ref
mct call --tool find_files --args '{"path":"server/api/products","limit":120,"output_format":"toon"}'  # api.files
mct call --tool find_references --args '{"symbol":"/api/products","limit":100,"format":"toon"}'  # endpoint.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/api/products\"","limit":12,"format":"toon"}'  # endpoint.url.literal
mct call --tool list_symbols --args '{"path":"app/pages/index.vue","limit":500,"format":"toon"}'  # sfc.symbols
mct call --tool find_files --args '{"path":"app/components/Product/Card.vue","limit":120,"output_format":"toon"}'  # auto.component.file
mct call --tool get_dependency_graph --args '{"module":"server/api/products/index.get.ts","depth":1,"limit":100,"format":"toon"}'  # endpoint.imports
mct call --tool find_references --args '{"symbol":"listProducts","limit":100,"format":"toon"}'  # endpoint.service.ref
```

</details>

<details>
<summary>react (28 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/react"
mct call --tool list_symbols --args '{"path":"server/db.ts","limit":500,"format":"toon"}'  # symbols.server_db.ts
mct call --tool find_symbol --args '{"path":"server/db.ts","name":"openDatabase","format":"toon"}'  # default.signature
"$audit/details" "$root" server/db.ts 219 openDatabase  # default.metadata
mct call --tool list_symbols --args '{"path":"server/payments.ts","limit":500,"format":"toon"}'  # symbols.server_payments.ts
mct call --tool find_symbol --args '{"path":"server/payments.ts","name":"charge","format":"toon"}'  # method.signature
"$audit/details" "$root" server/payments.ts 11 charge  # method.metadata
mct call --tool list_symbols --args '{"path":"src/hooks/useApi.ts","limit":500,"format":"toon"}'  # symbols.src_hooks_useApi.ts
mct call --tool find_symbol --args '{"path":"src/hooks/useApi.ts","name":"useApi","format":"toon"}'  # generic.signature
"$audit/details" "$root" src/hooks/useApi.ts 16 useApi  # generic.metadata
mct call --tool list_symbols --args '{"path":"src/Counter.tsx","limit":500,"format":"toon"}'  # symbols.src_Counter.tsx
mct call --tool find_symbol --args '{"path":"src/Counter.tsx","name":"Counter","format":"toon"}'  # inferred.signature
"$audit/details" "$root" src/Counter.tsx 4 Counter  # inferred.metadata
mct call --tool get_dependency_graph --args '{"module":"src/App.jsx","depth":1,"limit":100,"format":"toon"}'  # router.imports
mct call --tool find_calls --args '{"path":"src/App.jsx","function":"App","limit":100,"format":"toon"}'  # app.calls
mct call --tool find_calls --args '{"path":"src/Counter.tsx","function":"Counter","limit":100,"format":"toon"}'  # counter.calls
mct call --tool find_references --args '{"symbol":"BrowserRouter","limit":100,"format":"toon"}'  # router.ref
mct call --tool find_references --args '{"symbol":"CounterLabel","limit":100,"format":"toon"}'  # render.ref
mct call --tool find_references --args '{"symbol":"ProductDetail","limit":100,"format":"toon"}'  # route.component
mct call --tool find_files --args '{"path":"src/App.jsx","limit":120,"output_format":"toon"}'  # jsx.file
mct call --tool find_references --args '{"symbol":"products/:slug","limit":100,"format":"toon"}'  # route.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"products/:slug\"","limit":12,"format":"toon"}'  # route.url.literal
mct call --tool find_path --args '{"from":"Counter","from_path":"src/Counter.tsx","to":"CounterLabel","to_path":"src/CounterLabel.tsx","direction":"references","format":"toon"}'  # render.path
mct call --tool list_symbols --args '{"path":"src/App.jsx","limit":500,"format":"toon"}'  # router.symbols
mct call --tool find_references --args '{"symbol":"onChange","limit":100,"path":"src/Counter.tsx","format":"toon"}'  # callback.ref
mct call --tool find_symbol --args '{"path":"server/db.ts","name":"MIGRATIONS","format":"toon"}'  # scope.global
mct call --tool find_symbol --args '{"path":"server/db.ts","name":"db","format":"toon"}'  # scope.local
mct call --tool find_symbol --args '{"path":"server/payments.ts","name":"charges","format":"toon"}'  # scope.field
mct call --tool find_path --args '{"from":"App","from_path":"src/App.jsx","to":"ProductDetail","to_path":"src/pages/ProductDetail.tsx","direction":"references","format":"toon"}'  # route.path
```

</details>

<details>
<summary>react-data-router (7 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/react-data-router"
mct call --tool get_dependency_graph --args '{"module":"src/router.tsx","depth":1,"limit":100,"format":"toon"}'  # router.imports
mct call --tool find_references --args '{"symbol":"createBrowserRouter","limit":100,"format":"toon"}'  # router.ref
mct call --tool find_references --args '{"symbol":"ProductsPage","limit":100,"format":"toon"}'  # route.component
mct call --tool list_symbols --args '{"path":"src/router.tsx","limit":500,"format":"toon"}'  # router.symbols
mct call --tool find_references --args '{"symbol":"productLoader","limit":100,"format":"toon"}'  # loader.ref
mct call --tool find_references --args '{"symbol":"products/:id","limit":100,"format":"toon"}'  # route.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"products/:id\"","limit":12,"format":"toon"}'  # route.url.literal
```

</details>

<details>
<summary>react export checks</summary>

```sh
root="$audit/exports/examples/javascript-typescript/react"
mct call --tool get_dependency_graph --args '{"module":"server/services.ts","format":"toon"}'  # exports/react
mct call --tool find_references --args '{"symbol":"openDatabase","definition_path":"server/db.ts","format":"toon"}'  # exports/react
mct call --tool find_references --args '{"symbol":"placeOrder","format":"toon"}'  # exports/react
mct call --tool find_references --args '{"symbol":"App","format":"toon"}'  # exports/react
```

</details>

<details>
<summary>svelte (25 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/svelte"
mct call --tool list_symbols --args '{"path":"src/lib/server/db.js","limit":500,"format":"toon"}'  # symbols.src_lib_server_db.js
mct call --tool find_symbol --args '{"path":"src/lib/server/db.js","name":"openDatabase","format":"toon"}'  # default.signature
"$audit/details" "$root" src/lib/server/db.js 209 openDatabase  # default.metadata
mct call --tool list_symbols --args '{"path":"src/lib/server/payments.js","limit":500,"format":"toon"}'  # symbols.src_lib_server_payments.js
mct call --tool find_symbol --args '{"path":"src/lib/server/payments.js","name":"charge","format":"toon"}'  # method.signature
"$audit/details" "$root" src/lib/server/payments.js 18 charge  # method.metadata
mct call --tool list_symbols --args '{"path":"src/routes/+page.svelte","limit":500,"format":"toon"}'  # symbols.src_routes_+page.svelte
mct call --tool find_symbol --args '{"path":"src/routes/+page.svelte","name":"pageHref","format":"toon"}'  # sfc.signature
"$audit/details" "$root" src/routes/+page.svelte 13 pageHref  # sfc.metadata
mct call --tool list_symbols --args '{"path":"src/routes/+page.server.js","limit":500,"format":"toon"}'  # symbols.src_routes_+page.server.js
mct call --tool get_dependency_graph --args '{"module":"src/routes/+page.svelte","depth":1,"limit":100,"format":"toon"}'  # sfc.imports
mct call --tool find_calls --args '{"path":"src/routes/+page.svelte","function":"pageHref","limit":100,"format":"toon"}'  # sfc.calls
mct call --tool find_references --args '{"symbol":"ProductCard","limit":100,"format":"toon"}'  # render.ref
mct call --tool find_references --args '{"symbol":"pageHref","limit":100,"format":"toon"}'  # template.call.ref
mct call --tool find_files --args '{"path":"src/routes","limit":120,"output_format":"toon"}'  # routes.files
mct call --tool find_references --args '{"symbol":"/","limit":100,"format":"toon"}'  # page.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/\"","limit":12,"format":"toon"}'  # page.url.literal
mct call --tool find_files --args '{"path":"src/routes/+page.svelte","limit":120,"output_format":"toon"}'  # sfc.file
mct call --tool find_symbol --args '{"path":"src/lib/server/db.js","name":"transaction","format":"toon"}'  # doc.signature
"$audit/details" "$root" src/lib/server/db.js 252 transaction  # doc.metadata
mct call --tool find_symbol --args '{"path":"src/lib/server/payments.js","name":"charge","format":"toon"}'  # doc_payment.signature
"$audit/details" "$root" src/lib/server/payments.js 9 charge  # doc_payment.metadata
mct call --tool find_symbol --args '{"path":"src/lib/server/db.js","name":"db","format":"toon"}'  # scope.shadow
mct call --tool find_calls --args '{"path":"src/routes/+page.server.js","function":"load","format":"toon"}'  # page.load.calls
"$audit/details" "$root" src/routes/+page.server.js 5 load  # page.load.metadata
```

</details>

<details>
<summary>svelte-store-and-endpoints (12 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/svelte-store-and-endpoints"
mct call --tool list_symbols --args '{"path":"src/lib/cart.svelte.js","limit":500,"format":"toon"}'  # symbols.src_lib_cart.svelte.js
mct call --tool find_symbol --args '{"path":"src/lib/cart.svelte.js","name":"setCart","format":"toon"}'  # runes.signature
"$audit/details" "$root" src/lib/cart.svelte.js 16 setCart  # runes.metadata
mct call --tool list_symbols --args '{"path":"src/routes/api/products/+server.js","limit":500,"format":"toon"}'  # symbols.src_routes_api_products_+server.js
mct call --tool find_symbol --args '{"path":"src/routes/api/products/+server.js","name":"GET","format":"toon"}'  # handler.signature
"$audit/details" "$root" src/routes/api/products/+server.js 4 GET  # handler.metadata
mct call --tool get_dependency_graph --args '{"module":"src/routes/api/products/+server.js","depth":1,"limit":100,"format":"toon"}'  # endpoint.imports
mct call --tool find_calls --args '{"path":"src/routes/api/products/+server.js","function":"GET","limit":100,"format":"toon"}'  # endpoint.calls
mct call --tool find_files --args '{"path":"src/routes","limit":120,"output_format":"toon"}'  # routes.files
mct call --tool find_references --args '{"symbol":"state","limit":100,"format":"toon"}'  # rune.ref
mct call --tool find_references --args '{"symbol":"/api/products","limit":100,"format":"toon"}'  # endpoint.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/api/products\"","limit":12,"format":"toon"}'  # endpoint.url.literal
```

</details>

<details>
<summary>vue (16 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/vue"
mct call --tool list_symbols --args '{"path":"shared/money.js","limit":500,"format":"toon"}'  # symbols.shared_money.js
mct call --tool find_symbol --args '{"path":"shared/money.js","name":"formatMoney","format":"toon"}'  # default.signature
"$audit/details" "$root" shared/money.js 4 formatMoney  # default.metadata
mct call --tool list_symbols --args '{"path":"server/errors.js","limit":500,"format":"toon"}'  # symbols.server_errors.js
mct call --tool find_symbol --args '{"path":"server/errors.js","name":"constructor","format":"toon"}'  # method.signature
"$audit/details" "$root" server/errors.js 3 constructor  # method.metadata
mct call --tool get_dependency_graph --args '{"module":"src/router/index.js","depth":1,"limit":100,"format":"toon"}'  # router.imports
mct call --tool find_calls --args '{"path":"shared/money.js","function":"formatMoney","limit":100,"format":"toon"}'  # money.calls
mct call --tool find_references --args '{"symbol":"createRouter","limit":100,"format":"toon"}'  # router.ref
mct call --tool find_references --args '{"symbol":"ProductView","limit":100,"format":"toon"}'  # route.component
mct call --tool find_files --args '{"path":"src/views/ProductView.vue","limit":120,"output_format":"toon"}'  # sfc.file
mct call --tool find_references --args '{"symbol":"/products/:slug","limit":100,"format":"toon"}'  # route.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/products/:slug\"","limit":12,"format":"toon"}'  # route.url.literal
mct call --tool list_symbols --args '{"path":"src/router/index.js","limit":500,"format":"toon"}'  # router.symbols
mct call --tool find_references --args '{"symbol":"beforeEach","limit":100,"path":"src/router/index.js","format":"toon"}'  # guard.ref
mct call --tool find_symbol --args '{"path":"shared/money.js","name":"currency","format":"toon"}'  # scope.shadow
```

</details>

<details>
<summary>vue-cart-composable (16 probes)</summary>

```sh
root="$audit/frozen/examples/javascript-typescript/vue-cart-composable"
mct call --tool list_symbols --args '{"path":"src/views/ProductView.vue","limit":500,"format":"toon"}'  # symbols.src_views_ProductView.vue
mct call --tool list_symbols --args '{"path":"src/router.ts","limit":500,"format":"toon"}'  # symbols.src_router.ts
mct call --tool get_dependency_graph --args '{"module":"src/views/ProductView.vue","depth":1,"limit":100,"format":"toon"}'  # sfc.imports
mct call --tool find_references --args '{"symbol":"QuantityInput","limit":100,"format":"toon"}'  # render.ref
mct call --tool find_references --args '{"symbol":"ReviewList","limit":100,"format":"toon"}'  # lazy.render.ref
mct call --tool find_references --args '{"symbol":"useCart","limit":100,"format":"toon"}'  # composable.ref
mct call --tool get_dependency_graph --args '{"module":"src/router.ts","depth":1,"limit":100,"format":"toon"}'  # router.imports
mct call --tool find_references --args '{"symbol":"/products/:id","limit":100,"format":"toon"}'  # route.url.ref
mct call --tool hybrid_search_like --args '{"query":"\"/products/:id\"","limit":12,"format":"toon"}'  # route.url.literal
mct call --tool find_symbol --args '{"path":"src/state/cart.ts","name":"useCart","format":"toon"}'  # composable.signature
"$audit/details" "$root" src/state/cart.ts 21 useCart  # composable.metadata
mct call --tool list_symbols --args '{"path":"src/state/cart.ts","limit":200,"format":"toon"}'  # cart.symbols
mct call --tool find_symbol --args '{"path":"src/state/cart.ts","name":"add","format":"toon"}'  # cart.add.signature
mct call --tool find_symbol --args '{"path":"src/state/cart.ts","name":"createCart","format":"toon"}'  # cart.create.signature
"$audit/details" "$root" src/state/cart.ts 11 add  # cart.add.metadata
"$audit/details" "$root" src/state/cart.ts 5 createCart  # cart.create.metadata
```

</details>

### Python replay

<details>
<summary>django (47 probes)</summary>

```sh
root="$audit/frozen/examples/python/django"
mct call --tool find_references --args '{"symbol": "base.html", "format": "toon", "depth": 1}'  # dbase
mct call --tool list_symbols --args '{"path": "templates/base.html", "format": "toon"}'  # dbasefile
mct call --tool list_symbols --args '{"path": "products/templates/products/detail.html", "format": "toon"}'  # ddetail
mct call --tool find_symbol --args '{"name": "get_absolute_url", "format": "toon"}'  # dexplicit
mct call --tool find_symbol --args '{"name": "stock", "format": "toon"}'  # dfield
mct call --tool find_symbol --args '{"name": "FALLBACK_IMAGE", "format": "toon"}'  # dglobals
mct call --tool find_references --args '{"symbol": "include", "format": "toon", "depth": 1}'  # dinclude
mct call --tool find_references --args '{"symbol": "products.urls", "format": "toon"}'  # dincludetarget
mct call --tool find_symbol --args '{"name": "product_detail", "format": "toon"}'  # dinferred
mct call --tool list_symbols --args '{"path": "products/inventory.py", "limit": 100, "format": "toon"}'  # dinventory
mct call --json --tool find_symbol --args '{"name": "restock", "format": "toon"}'  # djson.json
mct call --tool list_symbols --args '{"path": "orders/checkout.py", "format": "toon", "limit": 100}'  # dlambda
mct call --tool find_calls --args '{"function": "place_order", "format": "toon", "depth": 1}'  # dlambdac
mct call --tool list_symbols --args '{"path": "products/templates/products/list.html", "format": "toon"}'  # dlist
mct call --tool get_dependency_graph --args '{"module": "products/templates/products/list.html", "format": "toon", "depth": 1}'  # dlistg
mct call --tool find_symbol --args '{"name": "images", "format": "toon"}'  # dlocal
mct call --tool list_symbols --args '{"path": "products/models.py", "format": "toon"}'  # dmodels
mct call --tool find_references --args '{"symbol": "products:list", "format": "toon"}'  # dnamelist
mct call --tool find_references --args '{"symbol": "products:detail", "format": "toon", "depth": 1}'  # dnspace
mct call --tool find_references --args '{"symbol": "products/_favorite.html", "format": "toon", "depth": 1}'  # dpart
mct call --tool list_symbols --args '{"path": "products/templates/products/_favorite.html", "format": "toon"}'  # dpartialfile
mct call --tool find_references --args '{"symbol": "path", "format": "toon", "depth": 1}'  # dpath
mct call --tool find_path --args '{"from": "product_list", "to": "search_products", "format": "toon"}'  # dpositivepath
mct call --tool find_symbol --args '{"name": "quantity", "path": "products/inventory.py", "format": "toon"}'  # dquantity
mct call --tool find_calls --args '{"function": "get_absolute_url", "format": "toon", "depth": 1}'  # drcall
mct call --tool find_symbol --args '{"name": "reference", "path": "products/inventory.py", "format": "toon"}'  # dreference
mct call --tool find_symbol --args '{"name": "restock", "format": "toon"}'  # drestock
mct call --tool find_references --args '{"symbol": "reverse", "format": "toon", "depth": 1}'  # dreverse
mct call --tool list_symbols --args '{"path": "store/urls.py", "format": "toon", "limit": 100}'  # droot
mct call --tool get_dependency_graph --args '{"module": "store/urls.py", "format": "toon", "depth": 1}'  # drootg
mct call --tool find_path --args '{"from": "get_absolute_url", "to": "product_detail", "direction": "references", "format": "toon"}'  # droutepath
mct call --tool list_symbols --args '{"path": "store/settings.py", "format": "toon"}'  # dsettings
mct call --tool get_dependency_graph --args '{"module": "store/settings.py", "format": "toon", "depth": 1}'  # dsettingsg
mct call --tool get_file_skeleton --args '{"path": "products/inventory.py"}'  # dshape
mct call --tool find_references --args '{"symbol": "products/list.html", "format": "toon", "depth": 1}'  # dtempl
mct call --tool find_references --args '{"symbol": "products:favorite-toggle", "format": "toon"}'  # dtemplatetag
mct call --tool find_references --args '{"symbol": "store.urls", "format": "toon"}'  # durlconf
mct call --tool get_dependency_graph --args '{"module": "products/urls.py", "format": "toon", "depth": 1}'  # durlg
mct call --tool list_symbols --args '{"path": "products/urls.py", "format": "toon", "limit": 100}'  # durls
mct call --tool list_symbols --args '{"path": "products/views.py", "format": "toon", "limit": 100}'  # dview
mct call --tool find_calls --args '{"function": "product_list", "format": "toon", "depth": 1}'  # dviewc
mct call --tool find_references --args '{"symbol": "product_detail", "format": "toon", "depth": 1}'  # dviewdr
mct call --tool get_dependency_graph --args '{"module": "products/views.py", "format": "toon", "depth": 1}'  # dviewg
mct call --tool find_references --args '{"symbol": "product_list", "format": "toon", "depth": 1}'  # dviewr
mct call --tool get_tool_schema --args '{"name": "list_symbols"}'  # schemaL
mct call --tool get_tool_schema --args '{"name": "find_symbol"}'  # schemaS
mct call --tool get_tool_schema --args '{"name": "find_path"}'  # schemaX
```

</details>

<details>
<summary>django export checks</summary>

```sh
root="$audit/exports/examples/python/django"
mct call --tool list_symbols --args '{"path":"orders/workflows.py","format":"toon"}'  # exports/django
mct call --tool find_references --args '{"symbol":"merge_session_cart","format":"toon"}'  # exports/django
```

</details>

<details>
<summary>flask (49 probes)</summary>

```sh
root="$audit/frozen/examples/python/flask"
mct call --tool list_symbols --args '{"path": "app.py", "format": "toon"}'  # fapp
mct call --tool find_calls --args '{"function": "create_app", "format": "toon", "depth": 1}'  # fappc
mct call --tool get_dependency_graph --args '{"module": "app.py", "format": "toon", "depth": 1}'  # fappg
mct call --tool find_references --args '{"symbol": "base.html", "format": "toon", "depth": 1}'  # fbase
mct call --tool list_symbols --args '{"path": "store/templates/base.html", "format": "toon"}'  # fbasefile
mct call --tool find_symbol --args '{"name": "products", "format": "toon"}'  # fblue
mct call --tool find_references --args '{"symbol": "products", "format": "toon", "depth": 1}'  # fbluepr
mct call --tool find_references --args '{"symbol": "get", "format": "toon", "depth": 1}'  # fdecor
mct call --tool find_symbol --args '{"name": "advance_shipment", "format": "toon"}'  # fdefault
mct call --tool list_symbols --args '{"path": "store/templates/products/detail.html", "format": "toon"}'  # fdetail
mct call --tool find_references --args '{"symbol": "products.product_list", "format": "toon", "depth": 1}'  # fendpoint
mct call --tool find_symbol --args '{"name": "cancel_order", "format": "toon"}'  # fexplicit
mct call --tool list_symbols --args '{"path": "store/templates/products/favorites.html", "format": "toon"}'  # ffavorites
mct call --tool get_dependency_graph --args '{"module": "store/templates/products/favorites.html", "depth": 1, "format": "toon"}'  # ffavoritesg
mct call --tool find_symbol --args '{"name": "stock", "format": "toon"}'  # ffield
mct call --tool find_symbol --args '{"name": "ROLES", "format": "toon"}'  # fglobals
mct call --tool find_calls --args '{"function": "home", "format": "toon", "depth": 1}'  # fhome
mct call --tool find_references --args '{"symbol": "_forms.html", "format": "toon", "depth": 1}'  # fimport
mct call --tool find_symbol --args '{"name": "delivered_at", "format": "toon"}'  # finferred
mct call --json --tool find_symbol --args '{"name": "advance_shipment", "format": "toon"}'  # fjson.json
mct call --tool list_symbols --args '{"path": "store/services/shipping.py", "format": "toon", "limit": 100}'  # flambda
mct call --tool find_calls --args '{"function": "cancel_order", "format": "toon", "depth": 1}'  # flambdac
mct call --tool find_symbol --args '{"name": "amount", "format": "toon"}'  # flocal
mct call --tool list_symbols --args '{"path": "store/templates/accounts/login.html", "format": "toon"}'  # flogin
mct call --tool find_calls --args '{"function": "plans_page", "depth": 1, "format": "toon"}'  # fmember
mct call --tool find_references --args '{"symbol": "membership.join", "format": "toon"}'  # fmemberendpoint
mct call --tool find_references --args '{"symbol": "membership/plans.html", "format": "toon"}'  # fmemberrender
mct call --tool find_symbol --args '{"name": "price", "format": "toon"}'  # fmethod
mct call --tool list_symbols --args '{"path": "store/models.py", "format": "toon"}'  # fmodels
mct call --tool find_symbol --args '{"name": "note", "path": "store/services/shipping.py", "format": "toon"}'  # fnote
mct call --tool find_symbol --args '{"name": "order_id", "path": "store/services/shipping.py", "format": "toon"}'  # forderid
mct call --tool find_references --args '{"symbol": "products/_favorite.html", "format": "toon", "depth": 1}'  # fpart
mct call --tool list_symbols --args '{"path": "store/templates/products/_favorite.html", "format": "toon"}'  # fpartialfile
mct call --tool find_symbol --args '{"name": "quantities", "format": "toon"}'  # fplainmethod
mct call --tool list_symbols --args '{"path": "store/templates/membership/plans.html", "format": "toon"}'  # fplans
mct call --tool get_dependency_graph --args '{"module": "store/templates/membership/plans.html", "format": "toon", "depth": 1}'  # fplansg
mct call --tool find_path --args '{"from": "product_list", "to": "search_products", "format": "toon"}'  # fpositivepath
mct call --tool find_references --args '{"symbol": "register_blueprint", "format": "toon", "depth": 1}'  # fregister
mct call --tool find_references --args '{"symbol": "render_template", "format": "toon", "depth": 1}'  # frender
mct call --tool find_references --args '{"symbol": "/products", "format": "toon"}'  # froute
mct call --tool find_path --args '{"from": "home", "to": "product_list", "direction": "references", "format": "toon"}'  # froutepath
mct call --tool get_file_skeleton --args '{"path": "store/services/shipping.py"}'  # fshape
mct call --tool find_references --args '{"symbol": "products/list.html", "format": "toon", "depth": 1}'  # ftempl
mct call --tool find_references --args '{"symbol": "url_for", "format": "toon", "depth": 1}'  # furl
mct call --tool list_symbols --args '{"path": "store/views/catalog.py", "format": "toon", "limit": 100}'  # fview
mct call --tool find_calls --args '{"function": "product_list", "format": "toon", "depth": 1}'  # fviewc
mct call --tool get_dependency_graph --args '{"module": "store/views/catalog.py", "format": "toon", "depth": 1}'  # fviewg
mct call --tool find_references --args '{"symbol": "product_list", "format": "toon", "depth": 1}'  # fviewr
mct call --tool get_dependency_graph --args '{"module": "store/views/__init__.py", "format": "toon", "depth": 1}'  # fviews
```

</details>

<details>
<summary>flask export checks</summary>

```sh
root="$audit/exports/examples/python/flask"
mct call --tool list_symbols --args '{"path":"store/services/__init__.py","format":"toon"}'  # exports/flask
mct call --tool find_references --args '{"symbol":"format_money","format":"toon"}'  # exports/flask
```

</details>

### PHP replay

Run in a shell with `REPO` and `MCT_CLI` set as in [Reproduce the probes](#reproduce-the-probes). This replay uses commit `2be1d151` of the Laravel branch (`git -C "$REPO" rev-parse 2be1d151` must succeed) and its own temporary archive. Never index the live checkout.

```sh
set -eu
php_audit=$(mktemp -d "${TMPDIR:-/tmp}/mct-laravel.XXXXXX")
git -C "$REPO" archive 2be1d151 examples/php/laravel | tar -xf - -C "$php_audit"
root="$php_audit/examples/php/laravel"
mct() { "$MCT_CLI" --root "$root" "$@"; }
call() { mct call --tool "$1" --args "$2"; }
mct init --no-obsidian --force
mct status
call list_symbols '{"path":"database/seeders/DatabaseSeeder.php"}'
call list_symbols '{"path":"app/Http/Controllers/CartController.php"}'
call find_symbol '{"name":"placeOrder"}'
call find_symbol '{"name":"adjust"}'
call find_calls '{"function":"placeOrder"}'
call find_callers '{"function":"adjust"}'
call find_references '{"symbol":"EnsureRole"}'
call find_references '{"symbol":"OrderController"}'
call get_dependency_graph '{"module":"app/Services/CheckoutService.php"}'
call get_dependency_graph '{"module":"resources/views/orders/show.blade.php"}'
call list_symbols '{"path":"routes/web.php"}'
call find_references '{"symbol":"orders.show"}'
call find_references '{"symbol":"x-field"}'
call find_references '{"symbol":"hasMany"}'
call type_hierarchy '{"symbol":"Order"}'
call find_path '{"from":"placeOrder","to":"adjust"}'
call find_tests '{"path":"tests"}'
call find_tests '{"path":"app/Services/CheckoutService.php"}'
call find_dead_code '{"path":"app"}'
call impact_analysis '{"symbol":"InventoryService"}'
call get_file_tree '{"path":"resources/views"}'
call get_indexing_status '{}'
```

### Java replay

Run in a shell with `REPO` and `MCT_CLI` set as in [Reproduce the probes](#reproduce-the-probes). This replay uses commit `d4a0f933` (`git -C "$REPO" rev-parse d4a0f933` must succeed) and its own temporary archive. Never index the live checkout.

```sh
set -eu
java_audit=$(mktemp -d "${TMPDIR:-/tmp}/mct-spring.XXXXXX")
git -C "$REPO" archive d4a0f933 examples/java/spring-boot | tar -xf - -C "$java_audit"
root="$java_audit/examples/java/spring-boot"
mct() { "$MCT_CLI" --root "$root" "$@"; }
call() { mct call --tool "$1" --args "$2"; }
svc=src/main/java/example/storefront
mct init --no-obsidian --force
mct status
call list_symbols '{"path":"'$svc'/service/CheckoutService.java"}'
call list_symbols '{"path":"'$svc'/web/CartController.java"}'
call find_symbol '{"name":"placeOrder"}'
call find_symbol '{"name":"lockAll"}'
call find_calls '{"function":"placeOrder"}'
call find_callers '{"function":"adjust"}'
call find_references '{"symbol":"InventoryService"}'
call find_references '{"symbol":"CartService"}'
call find_references '{"symbol":"Service"}'
call find_references '{"symbol":"GetMapping"}'
call find_references '{"symbol":"/cart/add"}'
call find_references '{"symbol":"catalog/index"}'
call find_references '{"symbol":"fragments"}'
call get_dependency_graph '{"module":"'$svc'/service/CheckoutService.java"}'
call get_dependency_graph '{"module":"'$svc'/web/CartController.java"}'
call get_dependency_graph '{"module":"src/main/resources/templates/catalog/index.html"}'
call list_symbols '{"path":"src/main/resources/templates/catalog/index.html"}'
call type_hierarchy '{"symbol":"ProductRepository"}'
call type_hierarchy '{"symbol":"SecurityConfig"}'
call find_path '{"from":"placeOrder","to":"adjust"}'
call find_path '{"from":"CheckoutController","to":"InventoryService"}'
call find_tests '{"path":"src/test"}'
call find_tests '{"path":"'$svc'/service/CheckoutService.java"}'
call find_dead_code '{"path":"src/main/java"}'
call impact_analysis '{"symbol":"InventoryService"}'
call get_file_tree '{"path":"src/main/resources/templates"}'
call get_file_skeleton '{"path":"'$svc'/web/CartController.java"}'
call get_file_skeleton '{"path":"src/main/resources/templates/layout.html"}'
call search_symbols_like '{"query":"restock"}'
call find_files '{"query":"Controller"}'
call get_project_overview '{"path":"'$svc'/service"}'
call build_context_pack '{"symbol":"placeOrder"}'
call get_indexing_status '{}'
```

### C# replay

Same setup as the Java replay. It uses commit `f057b675` (`git -C "$REPO" rev-parse f057b675` must succeed) and its own temporary archive; never point it at a live checkout.

```sh
set -eu
cs_audit=$(mktemp -d "${TMPDIR:-/tmp}/mct-aspnet.XXXXXX")
git -C "$REPO" archive f057b675 examples/csharp/aspnet-core | tar -xf - -C "$cs_audit"
root="$cs_audit/examples/csharp/aspnet-core"
mct() { "$MCT_CLI" --root "$root" "$@"; }
call() { mct call --tool "$1" --args "$2"; }
mct init --no-obsidian --force
mct status
call list_symbols '{"path":"src/Storefront/Services/Checkout.cs"}'
call find_symbol '{"name":"PlaceOrder"}'
call find_calls '{"function":"PlaceOrder"}'
call find_callers '{"function":"Adjust"}'
call find_references '{"symbol":"Cart"}'
call find_references '{"symbol":"/cart/add"}'
call find_references '{"symbol":"Authorize"}'
call get_dependency_graph '{"module":"src/Storefront/Controllers/CartController.cs"}'
call type_hierarchy '{"symbol":"StoreController"}'
call list_symbols '{"path":"src/Storefront/Views/Cart/Index.cshtml"}'
call find_tests '{"path":"tests"}'
call find_dead_code '{}'
call find_path '{"from":"Place","to":"Adjust"}'
```

### Kotlin replay

Same setup as the Java replay. It uses commit `c078d85b` (`git -C "$REPO" rev-parse c078d85b` must succeed) and its own temporary archive; never point it at a live checkout.

```sh
set -eu
kt_audit=$(mktemp -d "${TMPDIR:-/tmp}/mct-ktor.XXXXXX")
git -C "$REPO" archive c078d85b examples/kotlin/ktor | tar -xf - -C "$kt_audit"
root="$kt_audit/examples/kotlin/ktor"
mct() { "$MCT_CLI" --root "$root" "$@"; }
call() { mct call --tool "$1" --args "$2"; }
mct init --no-obsidian --force
mct status
call list_symbols '{"path":"src/main/kotlin/example/storefront/service/Checkout.kt"}'
call find_symbol '{"name":"placeOrder"}'
call find_calls '{"function":"placeOrder"}'
call find_callers '{"function":"adjust"}'
call find_references '{"symbol":"Cart"}'
call find_references '{"symbol":"cartRoutes"}'
call find_references '{"symbol":"/cart/add"}'
call find_references '{"symbol":"checkout.ftl"}'
call get_file_skeleton '{"path":"src/main/kotlin/example/storefront/web/CartRoutes.kt"}'
call get_dependency_graph '{"module":"src/main/kotlin/example/storefront/Main.kt"}'
call list_symbols '{"path":"src/main/resources/templates/cart.ftl"}'
call type_hierarchy '{"symbol":"StoreException"}'
call find_tests '{"path":"src/test"}'
call find_dead_code '{}'
call find_path '{"from":"placeOrder","to":"adjust"}'
```

### Rust replay

Same setup as the Java replay. It uses commit `46ae7838` (`git -C "$REPO" rev-parse 46ae7838` must succeed) and its own temporary archive; never point it at a live checkout.

```sh
set -eu
rs_audit=$(mktemp -d "${TMPDIR:-/tmp}/mct-axum.XXXXXX")
git -C "$REPO" archive 46ae7838 examples/rust/axum examples/library-indexing | tar -xf - -C "$rs_audit"
root="$rs_audit/examples/rust/axum"
mct-cli --root "$root" init --no-obsidian --force
call() { mct-cli --root "$root" call --tool "$1" --args "$2"; }
call get_indexing_status '{}'
call get_file_skeleton '{"path":"src/checkout.rs"}'
call find_symbol '{"name":"place_in"}'
call find_callers '{"function":"adjust"}'
call find_calls '{"function":"place_in"}'
call find_path '{"from":"place_order","to":"adjust"}'
call find_references '{"symbol":"cart_add"}'
call find_references '{"symbol":"create_coupon"}'
call find_references '{"symbol":"change_password"}'
call list_symbols '{"path":"src/promotions.rs"}'
call find_references '{"symbol":"deliver_confirmation"}'
call find_calls '{"function":"merge"}'
call find_references '{"symbol":"deliver"}'
call find_references '{"symbol":"deliver_with"}'
call find_references '{"symbol":"publish"}'
call find_references '{"symbol":"enqueue"}'
call find_calls '{"function":"recover"}'
mct-cli --root "$root" files --category source   # total 44
call find_references '{"symbol":"/cart/add"}'
call find_references '{"symbol":"cart.html"}'
call find_references '{"symbol":"FromRequestParts"}'
call get_dependency_graph '{"module":"src/lib.rs"}'
call list_symbols '{"path":"src/web/mod.rs"}'
call list_symbols '{"path":"templates/layout.html"}'
call type_hierarchy '{"symbol":"StoreError"}'
call type_hierarchy '{"symbol":"Ctx"}'
call find_tests '{"path":"tests"}'
call find_dead_code '{}'
python3 -I "$rs_audit/examples/library-indexing/check.py" "$(command -v mct-cli)"   # the CLI path is a required argument
rm -rf "$rs_audit"
```

Behavior checks (not indexing): `cd examples/rust/axum && cargo test --locked` on the same archive.

### MCT tool replay

Run this section in the shell initialized under [Reproduce the probes](#reproduce-the-probes). It creates a separate archive root for each tool-matrix column, using the final Angular tree and the frozen tree for all other storefronts. The archives for the preceding probes can remain in place.

```sh
tool_roots="$audit/tool-roots"
for fixture in angular astro express nextjs nuxt react svelte vue django flask; do
  language=javascript-typescript
  snapshot=$frozen
  case "$fixture" in
    angular) snapshot=$final ;;
    django|flask) language=python ;;
  esac
  path="examples/$language/$fixture"
  root="$tool_roots/$fixture"
  extract "$root" "$snapshot:$path"
  (cd "$root" && mct init --no-obsidian)
done

root="$tool_roots/angular"
(
  cd "$root"
  mct call --help
  mct call --tool discover_tool_categories --args '{}'
  mct call --tool get_tool_schema --args '{"name":"get_file_skeleton"}'
  mct call --tool get_tool_schema --args '{"name":"find_path"}'
)
```

Save the following rows as `$audit/tool-inputs`. The columns are fixture, caller file and name, callee file and name, companion file, framework dependency module, framework reference term, and the from-file/name and to-file/name for the framework path.

```text
angular|src/app/core/cart.service.ts|add|src/app/core/cart.service.ts|load|src/app/shared/header.component.html|src/app/shared/header.component.ts|/cart|src/app/app.routes.ts|routes|src/app/pages/cart.component.ts|CartComponent
astro|src/pages/api/favorites.ts|POST|src/lib/catalog.ts|setFavorite|src/components/ProductCard.astro|src/pages/index.astro|ProductCard|src/pages/index.astro|index|src/components/ProductCard.astro|ProductCard
express|src/domain/catalog.js|restock|src/domain/inventory.js|moveStock|views/products/index.ejs|src/routes/products.js|/products/:slug|src/routes/products.js|productsRouter|src/controllers/products.js|showProduct
nextjs|lib/catalog.ts|listProducts|lib/catalog.ts|withImages|app/products/page.tsx|app/page.tsx|/products|app/page.tsx|HomePage|app/products/page.tsx|ProductsPage
nuxt|server/lib/pricing.ts|joinPlan|server/lib/payments.ts|chargeCard|app/pages/index.vue|app/pages/index.vue|/api/products|app/pages/index.vue|index|server/api/products.get.ts|products.get
react|server/catalog.ts|restock|server/catalog.ts|moveStock|src/pages/ProductDetail.tsx|src/App.jsx|ProductDetail|src/App.jsx|App|src/pages/ProductDetail.tsx|ProductDetail
svelte|src/routes/+page.server.js|load|src/lib/server/products.js|listProducts|src/routes/+page.svelte|src/routes/+page.server.js|listProducts|src/routes/+page.server.js|load|src/routes/+page.svelte|+page
vue|server/catalog.js|restock|server/inventory.js|moveStock|src/views/ProductView.vue|src/router/index.js|/products/:slug|src/router/index.js|routes|src/views/ProductView.vue|ProductView
django|products/inventory.py|restock|products/inventory.py|_move|products/templates/products/detail.html|products/urls.py|products:detail|products/models.py|get_absolute_url|products/views.py|product_detail
flask|store/views/catalog.py|product_detail|store/views/catalog.py|detail_page|store/templates/products/detail.html|store/views/catalog.py|products.product_list|store/views/catalog.py|home|store/views/catalog.py|product_list
```

Save this driver as `$audit/tool-replay.py`. Each tool runs with the matching temporary root as its working directory. Arguments are serialized for the CLI's input protocol. Outputs stay in the CLI's native format, with TOON selected on tools that expose that option.

```python
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

cli, source_root, inputs, output = map(Path, sys.argv[1:])
output.mkdir(exist_ok=True)

def probe(row):
    name, file, caller, target, callee, companion, module, term, route_file, route, end_file, end = row.split("|")
    root = source_root / name
    out = output / name
    out.mkdir(exist_ok=True)
    directory = str(Path(file).parent)
    toon = {"format": "toon"}
    cases = {
        "tests": ("find_tests", {"path": "products/tests.py" if name == "django" else "tests", "limit": 20, **toon}),
        "skeleton": ("get_file_skeleton", {"path": file}),
        "directory": ("get_file_skeleton", {"path": directory}),
        "companion": ("get_file_skeleton", {"path": companion}),
        "files": ("find_files", {"path": file, "output_format": "toon"}),
        "companion-files": ("find_files", {"path": companion, "output_format": "toon"}),
        "symbol": ("find_symbol", {"name": caller, "path": file, **toon}),
        "listed": ("list_symbols", {"path": file, "limit": 100, **toon}),
        "dir-listed": ("list_symbols", {"path": directory, "limit": 100, **toon}),
        "companion-listed": ("list_symbols", {"path": companion, "limit": 100, **toon}),
        "caller-site": ("find_callers", {"function": callee, "path": file, "depth": 1, **toon}),
        "caller-any": ("find_callers", {"function": callee, "depth": 1, **toon}),
        "ref-site": ("find_references", {"symbol": callee, "path": file, "depth": 1, **toon}),
        "ref-any": ("find_references", {"symbol": callee, "depth": 1, **toon}),
        "impact-any": ("impact_analysis", {"symbol": callee, "depth": 1, **toon}),
        "route-symbol": ("find_symbol", {"name": route, "path": route_file, **toon}),
        "endpoint-symbol": ("find_symbol", {"name": end, "path": end_file, **toon}),
        "route-calls": ("find_calls", {"function": route, "path": route_file, "depth": 1, **toon}),
        "endpoint-refs": ("find_references", {"symbol": end, "depth": 1, **toon}),
        "calls": ("find_calls", {"function": caller, "path": file, "depth": 1, **toon}),
        "callers": ("find_callers", {"function": callee, "path": target, "depth": 1, **toon}),
        "refs": ("find_references", {"symbol": callee, "path": target, "depth": 1, **toon}),
        "framework-refs": ("find_references", {"symbol": term, "depth": 1, **toon}),
        "dependencies": ("get_dependency_graph", {"module": file, "depth": 1, **toon}),
        "framework-deps": ("get_dependency_graph", {"module": module, "depth": 1, **toon}),
        "path": ("find_path", {"from": caller, "from_path": file, "to": callee, "to_path": target, **toon}),
        "framework-path": ("find_path", {"from": route, "from_path": route_file, "to": end, "to_path": end_file, "direction": "references", **toon}),
        "context": ("build_context_pack", {"symbol": caller, "path": file, "depth": 1, **toon}),
        "tree": ("get_file_tree", {"path": str(Path(companion).parent), "depth": 1}),
        "overview": ("get_project_overview", {"path": file, "max_symbols_per_module": 5}),
        "search": ("search_symbols_like", {"query": caller, "path": file, "limit": 5, **toon}),
        "impact": ("impact_analysis", {"symbol": callee, "path": target, "depth": 1, **toon}),
        "status": ("get_indexing_status", {}),
    }
    if name == "express":
        cases["reexport-call"] = ("find_calls", {"function": "showProduct", "path": end_file, **toon})
        cases["reexport-path"] = ("find_path", {"from": "showProduct", "from_path": end_file, "to": "getProduct", "to_path": file, **toon})
        cases["render"] = ("find_calls", {"function": "indexProducts", "path": end_file, **toon})
    if name == "nextjs":
        cases["jsx-refs"] = ("find_references", {"symbol": "ProductCard", "path": route_file, "depth": 1, **toon})
        cases["jsx-path"] = ("find_path", {"from": route, "from_path": route_file, "to": "ProductCard", "to_path": "components/ProductCard.tsx", "direction": "references", **toon})
    if name in {"django", "flask"}:
        render_file, render_fun = (end_file, end) if name == "django" else (file, callee)
        cases["render"] = ("find_calls", {"function": render_fun, "path": render_file, **toon})
    if name == "angular":
        cases["template-refs"] = (
            "find_references", {"symbol": "header.component.html", "path": module, "depth": 1, **toon}
        )
        cases["failed-html"] = ("get_file_skeleton", {"path": "src/app/pages/catalog.component.html"})
        cases["failed-html-list"] = ("list_symbols", {"path": "src/app/pages/catalog.component.html", **toon})
    for key, (tool, args) in cases.items():
        finished = subprocess.run(
            [cli, "--root", root, "call", "--tool", tool, "--args", json.dumps(args)],
            cwd=root, text=True, capture_output=True, timeout=60,
        )
        (out / (key + ".toon")).write_text(finished.stdout + finished.stderr)
        if finished.returncode:
            print(name, key, finished.returncode, finished.stderr.splitlines()[:1])

with ThreadPoolExecutor(max_workers=5) as pool:
    list(pool.map(probe, inputs.read_text().splitlines()))
```

```sh
python3 "$audit/tool-replay.py" "$MCT_CLI" "$tool_roots" \
  "$audit/tool-inputs" "$audit/tool-results"
```

Results are written under `$audit/tool-results/<fixture>/` by case name. Directory skeleton rejection and the companion skeleton failures described above are expected. Empty query replies, unresolved rows and tool errors remain visible in the captured output.

### Svelte follow-up replay

Use the same `REPO` and `MCT_CLI` as above. The replay writes named output and init logs under one new scratch directory.

```sh
set -eu
: "${REPO:?Set REPO to the Git checkout’s absolute path}"
repo=$(git -C "$REPO" rev-parse --show-toplevel)
: "${MCT_CLI:?Set MCT_CLI to the audited executable’s absolute path}"
case "$MCT_CLI" in /*) ;; *) exit 2 ;; esac
expected=ad22a7ca3951fe564a8d44852a41a2c0f20feece8af5ddf175b264ec4d87595f
test "$(shasum -a 256 "$MCT_CLI" | cut -d ' ' -f 1)" = "$expected"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/mct-svelte-followup.XXXXXX")
mkdir "$scratch/store" "$scratch/endpoints" "$scratch/diff" "$scratch/out"
store=5b41332b767b7de347b106a2ca0fb83680b9e7b2:examples/javascript-typescript/svelte
endpoints=29fa5e09f07ac93dbee1dd0033c196520e8cf3f4
for fixture in store endpoints diff; do
  tree=$store
  if [ "$fixture" = endpoints ]; then tree=$endpoints; fi
  git -C "$repo" archive "$tree" > "$scratch/fixture.tar"
  tar -xf "$scratch/fixture.tar" -C "$scratch/$fixture" \
    --exclude=.mct-index --exclude=node_modules --exclude=.svelte-kit \
    --exclude=dist --exclude=build
done
# Only this temporary repository is used for the working-tree diff control.
diff_root="$scratch/diff"
git -C "$diff_root" init -q
git -C "$diff_root" add -f -- .
git -C "$diff_root" -c core.hooksPath=/dev/null -c user.name=Audit \
  -c user.email=audit@example.invalid commit -qm 'Track source for diff control'
python3 - "$diff_root/src/lib/server/products.js" <<'PYTHON'
from pathlib import Path
import sys

file = Path(sys.argv[1])
source = file.read_text()
old = 'const needle = String(q).trim().toLowerCase();'
assert source.count(old) == 1
file.write_text(source.replace(old, 'const needle = String(q).toLowerCase().trim();'))
PYTHON
for fixture in store endpoints diff; do
  root="$scratch/$fixture"
  (cd "$root" && "$MCT_CLI" --root "$root" init --no-obsidian) \
    > "$scratch/out/$fixture.init" 2>&1
done
python3 - "$MCT_CLI" "$scratch" <<'PYTHON'
import json
import pathlib
import subprocess
import sys

binary, scratch = map(pathlib.Path, sys.argv[1:])
home = 'src/routes/+page.server.js'
detail = 'src/routes/products/[id]/+page.server.js'
api = 'src/routes/api/products/+server.js'
products = 'src/lib/server/products.js'
db = 'src/lib/server/db.js'
page = 'src/routes/+page.svelte'
detail_page = 'src/routes/products/[id]/+page.svelte'
layout = 'src/routes/+layout.server.js'
hooks = 'src/hooks.server.js'
payments = 'src/lib/server/payments.js'

def query(fixture, key, tool, args, toon=True):
    root = scratch / fixture
    args = {'format': 'toon', **args} if toon else args
    result = subprocess.run(
        [str(binary), '--root', str(root), 'call', '--tool', tool, '--args', json.dumps(args)],
        cwd=root, capture_output=True, text=True, check=False,
    )
    (scratch / 'out' / f'{fixture}.{key}').write_text(
        f'{tool} {json.dumps(args)}\nexit={result.returncode}\n'
        + result.stdout + result.stderr
    )

def path(fixture, key, start, start_file, end, end_file, direction='references'):
    query(fixture, key, 'find_path', {
        'from': start, 'from_path': start_file, 'to': end,
        'to_path': end_file, 'direction': direction,
    })

for fixture, service in [('store', products), ('endpoints', db)]:
    path(fixture, 'api-call', 'GET', api, 'listProducts', service, 'calls')
    path(fixture, 'detail-call', 'load', detail, 'findProduct', service, 'calls')
    path(fixture, 'page-target', 'load', detail, '+page', detail_page)
    path(fixture, 'page-companion', 'load', home, 'load', detail)
    path(fixture, 'api-target', 'load', home, 'GET', api)
    path(fixture, 'hook-layout', 'handle', hooks, 'load', layout)
    query(fixture, 'detail-page-file', 'find_files', {'path': detail_page, 'output_format': 'toon'}, toon=False)
    query(fixture, 'detail-page-symbols', 'list_symbols', {'path': detail_page})
    for key, literal, source in [
        ('home-url', '/', page if fixture == 'store' else 'src/routes/+layout.svelte'),
        ('detail-url', '/products/{product.id}' if fixture == 'endpoints'
         else '/products/{product.slug}', page if fixture == 'endpoints'
         else 'src/lib/components/ProductCard.svelte'),
        ('api-url', '/api/products', None),
    ]:
        query(fixture, key, 'find_references', {
            'symbol': literal, **({'path': source} if source else {}),
        })
    query(fixture, 'api-callers', 'find_callers', {'function': 'listProducts', 'path': api})
    query(fixture, 'api-imports', 'get_dependency_graph', {'module': api, 'depth': 1})
    query(fixture, 'default-symbols', 'list_symbols', {'path': 'vite.config.js'})
    query(fixture, 'default-name', 'find_symbol', {'name': 'default', 'path': 'vite.config.js'})
    query(fixture, 'default-call', 'find_references', {'symbol': 'defineConfig', 'path': 'vite.config.js'})
    query(fixture, 'route-hints', 'find_dead_code', {'path': 'src/routes', 'limit': 100})
    query(fixture, 'hook-hints', 'find_dead_code', {'path': hooks})

query('store', 'named-reexport', 'find_references', {'symbol': 'listCategories', 'path': home})
query('store', 'wildcard-reexport', 'find_references', {'symbol': 'favoriteIds', 'path': home})
path('store', 'named-path', 'load', home, 'listCategories', products, 'calls')
path('store', 'wildcard-path', 'load', home, 'favoriteIds', 'src/lib/server/favorites.js', 'calls')
query('store', 'barrel-imports', 'get_dependency_graph', {'module': 'src/lib/server/index.js', 'depth': 1})

search = {'query': 'listProducts', 'path': products, 'top_k': 3}
query('store', 'hybrid-name', 'hybrid_search_like', search)
query('store', 'old-hybrid', 'hybrid_search', search)
for name in ['search_symbols_like', 'search_symbols']:
    query('store', name, name, search)
phrase = {'query': '"This product does not exist."', 'path': detail}
query('store', 'hybrid-literal', 'hybrid_search_like', phrase)
query('store', 'semantic', 'semantic_search', {**search, 'query': 'filter and paginate products'}, toon=False)
query('store', 'hierarchy', 'type_hierarchy', {
    'symbol': 'SimulatedGateway', 'path': payments, 'direction': 'parents',
})
query('store', 'duplicate', 'find_duplicate_code', {'path': 'src/routes', 'limit': 5}, toon=False)
query('endpoints', 'duplicate', 'find_duplicate_code', {'path': api, 'limit': 5}, toon=False)
query('store', 'duplicate-short', 'find_duplicate_code', {
    'path': 'src/routes', 'limit': 5, 'min_lines': 4, 'min_tokens': 20,
}, toon=False)
query('store', 'duplicate-src', 'find_duplicate_code', {
    'path': 'src', 'limit': 5, 'min_lines': 4, 'min_tokens': 20,
}, toon=False)
query('diff', 'impact', 'diff_impact', {'base': 'HEAD'})
query('store', 'diff-no-git', 'diff_impact', {'base': 'HEAD'})
query('store', 'batch', 'batch', {'queries': [
    {'tool': 'find_symbol', 'args': {'name': 'load', 'path': home}},
    {'tool': 'find_path', 'args': {'from': 'load', 'from_path': home, 'to': '/', 'to_path': page}},
    {'tool': 'find_symbol', 'args': {}},
    {'tool': 'find_symbol', 'args': {'name': 'GET', 'path': api}},
]}, toon=False)
PYTHON
printf 'Replay outputs: %s\n' "$scratch/out"
```
