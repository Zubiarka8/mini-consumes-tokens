#!/usr/bin/env python3
"""Index each example and check one representative query per library."""

import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent
# Storefront examples that live outside this directory.
STOREFRONTS = {"laravel": ROOT.parent / "php" / "laravel", "spring-boot": ROOT.parent / "java" / "spring-boot", "aspnet-core": ROOT.parent / "csharp" / "aspnet-core", "ktor": ROOT.parent / "kotlin" / "ktor", "axum": ROOT.parent / "rust" / "axum", "gin": ROOT.parent / "go" / "gin", "express-jquery": ROOT.parent / "javascript-typescript" / "express", "express-lodash": ROOT.parent / "javascript-typescript" / "express", "angular-underscore": ROOT.parent / "javascript-typescript" / "angular", "svelte-gsap": ROOT.parent / "javascript-typescript" / "svelte", "astro-modernizr": ROOT.parent / "javascript-typescript" / "astro"}

# Expected snippets are from the compact TOON output. They assert a target and,
# where relevant, its resolution; the accompanying progress record states scope.
CASES = {
    "react": ("find_references", {"symbol": "CounterLabel"}, ",renders,CounterLabel,1,resolved,"),
    "angular": ("get_dependency_graph", {"module": "src/counter.component.ts"}, "src/counter.component.html"),
    "vue": ("find_references", {"symbol": "increment"}, ",references,increment,1,resolved,"),
    "jquery": ("find_references", {"symbol": "markSelected"}, ",calls,markSelected,1,ambiguous,"),
    "lodash": ("find_calls", {"function": "summarize"}, ",calls,map,1,external,"),
    "underscore": ("find_calls", {"function": "summarize"}, ",calls,map,1,external,"),
    "gsap": ("find_calls", {"function": "animateCard"}, ",calls,to,1,external,"),
    "modernizr": ("find_calls", {"function": "registerFeatures"}, ",calls,addTest,1,external,"),
    "astro": ("find_references", {"symbol": "Greeting"}, ",renders,Greeting,1,resolved,"),
    "nextjs": ("find_dead_code", {"path": "app"}, "possible entry point (next.js, app-router-file-convention)"),
    "cffi": ("find_dead_code", {"path": "app.py"}, "possible entry point (cffi, def-extern-callback)"),
    "boto3": ("find_calls", {"function": "build_client"}, ",calls,client,"),
    "packaging": ("find_calls", {"function": "parse_version"}, ",calls,Version,"),
    "typing_extensions": ("find_calls", {"function": "make_item"}, ",calls,Item,"),
    "certifi": ("find_calls", {"function": "ca_bundle"}, ",calls,where,"),
    "idna": ("find_calls", {"function": "encode_host"}, ",calls,encode,"),
    "urllib3": ("find_calls", {"function": "make_pool"}, ",calls,PoolManager,"),
    "charset_normalizer": ("find_calls", {"function": "detect"}, ",calls,from_bytes,"),
    "requests": ("find_calls", {"function": "create_session"}, ",calls,Session,"),
    "cryptography": ("find_calls", {"function": "cipher"}, ",calls,Fernet,"),
    "laravel": ("find_references", {"symbol": "orders.show"}, ",references,orders.show,1,resolved,declared,"),
    "spring-boot": ("find_callers", {"function": "adjust"}, ",calls,adjust,1,resolved,declared,"),
    "aspnet-core": ("find_callers", {"function": "Adjust"}, ",calls,Adjust,1,resolved,declared,"),
    "ktor": ("find_callers", {"function": "adjust"}, ",calls,adjust,1,resolved,name,"),
    "axum": ("find_callers", {"function": "adjust"}, ",calls,adjust,1,resolved,declared,"),
    "gin": ("find_callers", {"function": "Adjust"}, ",calls,Adjust,1,resolved,declared,"),
    "pyside6": ("find_calls", {"function": "create_app"}, ",calls,QApplication,"),
    "customtkinter": ("find_calls", {"function": "create_window"}, ",calls,CTk,"),
    "kivy": ("find_calls", {"function": "create_button"}, ",calls,Button,"),
    "pygame": ("find_calls", {"function": "start"}, ",calls,init,"),
    "dearpygui": ("find_calls", {"function": "create_interface"}, ",calls,add_button,"),
    "flask": ("find_calls", {"function": "create_app"}, ",calls,Flask,"),
    "django": ("find_calls", {"function": "routes"}, ",calls,path,"),
    "express": ("find_calls", {"function": "createApp"}, ",calls,express,1,unresolved,"),
    "fastify": ("find_calls", {"function": "buildApp"}, ",calls,Fastify,1,unresolved,"),
    "svelte": ("find_calls", {"function": "load"}, ",calls,listProducts,1,resolved,"),
    "nuxt": ("find_references", {"symbol": "listProducts"}, "products.get,calls,listProducts,1,resolved,name,"),
    "handlebars": ("find_calls", {"function": "createRenderer"}, ",calls,registerHelper,1,unresolved,"),
    "ejs": ("find_references", {"symbol": "render"}, ",products,calls,render,1,unresolved,"),
    "pug": ("find_references", {"symbol": "compileFile"}, ",receipt,calls,compileFile,1,unresolved,"),
    "express-jquery": ("find_symbol", {"name": "quantityField"}, ",method,quantityField,jQuery.fn,"),
    "express-lodash": ("find_references", {"symbol": "map"}, "src/domain/catalog.js,63,14,javascript_typescript,listProducts,calls,map,1,external,"),
    "angular-underscore": ("find_references", {"symbol": "reduce"}, "server/promotions.js,117,22,javascript_typescript,priceLines,calls,reduce,1,external,"),
    "svelte-gsap": ("find_references", {"symbol": "from"}, "src/lib/motion.js,12,10,javascript_typescript,popIn,calls,from,1,external,"),
    "astro-modernizr": ("find_references", {"symbol": "canToggleInPlace"}, "src/components/FavoriteButton.astro,56,7,javascript_typescript,FavoriteButton,calls,canToggleInPlace,1,resolved,declared,1,src/lib/favorites-client.ts:3"),
    "express-advanced": ("find_references", {"symbol": "forProduct"}, ",reviewsRouter,calls,forProduct,1,unresolved,"),
    "fastify-advanced": ("find_references", {"symbol": "Repository"}, ",ProductRepository,implements,Repository,1,resolved,name,"),
    "flask-advanced": ("find_references", {"symbol": "login_required"}, ",create,references,login_required,1,resolved,declared,"),
    "django-advanced": ("find_references", {"symbol": "published"}, ",get_queryset,calls,published,1,resolved,name,"),
    "react-advanced": ("find_references", {"symbol": "CartProvider"}, ",main,renders,CartProvider,1,resolved,name,"),
    "nextjs-advanced": ("find_dead_code", {"path": "."}, "function,proxy,proxy.ts,"),
    "vue-advanced": ("find_references", {"symbol": "QuantityInput"}, ",ProductView,renders,QuantityInput,1,resolved,name,"),
    "angular-advanced": ("find_references", {"symbol": "withProduct"}, ",add,calls,withProduct,1,resolved,declared,"),
    "svelte-advanced": ("find_references", {"symbol": "findProduct"}, ",load,calls,findProduct,1,resolved,declared,"),
    "nuxt-advanced": ("find_references", {"symbol": "requireAdmin"}, "index.post,calls,requireAdmin,1,resolved,name,"),
    "astro-advanced": ("find_references", {"symbol": "listReviews"}, ",Reviews,calls,listReviews,1,resolved,declared,"),
    "pyside6-advanced": ("find_references", {"symbol": "add_from_input"}, ",__init__,references,add_from_input,1,resolved,declared,"),
    "pygame-advanced": ("find_references", {"symbol": "score_for"}, ",update,calls,score_for,1,resolved,declared,"),
    "requests-advanced": ("find_references", {"symbol": "parse_issue"}, ",issues,calls,parse_issue,1,resolved,declared,"),
    "lodash-advanced": ("find_references", {"symbol": "percentOf"}, ",main,calls,percentOf,1,external,"),
    "jquery-advanced": ("find_references", {"symbol": "stepper"}, ",main,calls,stepper,1,ambiguous,receiver,"),
    "gsap-advanced": ("find_references", {"symbol": "markDone"}, ",heroTimeline,references,markDone,1,resolved,declared,"),
    "underscore-advanced": ("find_references", {"symbol": "discounted"}, ",shelf,references,discounted,1,resolved,declared,"),
    "modernizr-advanced": ("find_references", {"symbol": "prefixed"}, ",transformProperty,calls,prefixed,1,unresolved,"),
    "handlebars-advanced": ("find_references", {"symbol": "isOverdue"}, ",ifOverdue,calls,isOverdue,1,resolved,declared,"),
    "ejs-advanced": ("find_references", {"symbol": "escapeCsv"}, ",render,references,escapeCsv,1,resolved,declared,"),
    "pug-advanced": ("find_references", {"symbol": "money"}, ",filters,references,money,1,resolved,declared,"),
    "kivy-advanced": ("find_references", {"symbol": "_tick"}, ",on_running,references,_tick,1,resolved,declared,"),
    "customtkinter-advanced": ("find_references", {"symbol": "_on_tool"}, ",__init__,references,_on_tool,1,resolved,declared,"),
    "dearpygui-advanced": ("find_references", {"symbol": "on_clear"}, ",build_window,references,on_clear,1,resolved,declared,"),
    "boto3-advanced": ("find_references", {"symbol": "RETRY_CONFIG"}, ",__init__,references,RETRY_CONFIG,1,resolved,declared,"),
    "urllib3-advanced": ("find_references", {"symbol": "TIMEOUT"}, ",__init__,references,TIMEOUT,1,resolved,declared,"),
    "cryptography-advanced": ("find_references", {"symbol": "keyring"}, ",__init__,calls,keyring,1,resolved,declared,"),
    "cffi-advanced": ("find_references", {"symbol": "descending"}, ",compare_ints_desc,calls,descending,1,resolved,declared,"),
    "packaging-advanced": ("find_references", {"symbol": "pins_from_wheels"}, ",check,calls,pins_from_wheels,1,resolved,declared,"),
    "typing_extensions-advanced": ("find_references", {"symbol": "OrderPlaced"}, ",is_placed,references,OrderPlaced,1,resolved,declared,"),
    "idna-advanced": ("find_references", {"symbol": "HostError"}, ",safe_hosts,references,HostError,1,resolved,declared,"),
    "certifi-advanced": ("find_references", {"symbol": "bundle_path"}, ",make_context,calls,bundle_path,1,resolved,declared,"),
    "charset_normalizer-advanced": ("find_references", {"symbol": "UndecodableError"}, ",convert_all,references,UndecodableError,1,resolved,declared,"),
}


# Each check must traverse a real import between files in the expanded project.
HIERARCHIES = {
    "react": ("src/main.jsx", "src/App.jsx"),
    "vue": ("src/main.js", "src/App.vue"),
    "angular": ("src/main.ts", "src/app/app.component.ts"),
    "astro": ("src/pages/products.astro", "src/components/ProductCard.astro"),
    "nextjs": ("app/products/page.tsx", "components/ProductCard.tsx"),
    **{name: ("src/main.js", "src/app.js") for name in ("jquery", "lodash", "underscore", "gsap", "modernizr")},
    "django": ("products/views.py", "products/services.py"),
    "flask": ("wsgi.py", "app.py"),
    "laravel": ("routes/web.php", "app/Http/Controllers/OrderController.php"),
    "spring-boot": ("src/main/java/example/storefront/web/CartController.java", "src/main/java/example/storefront/service/CartService.java"),
    "ktor": ("src/main/kotlin/example/storefront/Main.kt", "src/main/kotlin/example/storefront/web/CartRoutes.kt"),
    "axum": ("src/lib.rs", "src/web/mod.rs"),
    # gin has no import edge: Go module-local imports do not resolve to files (see the audit).
    # aspnet-core has no import edge: C# `using` namespaces do not resolve to files (see the audit).
    **{name: ("main.py", f"{package}/service.py") for name, package in {
        "boto3": "storage", "packaging": "versions", "typing_extensions": "catalog",
        "certifi": "certificates", "idna": "domains", "urllib3": "transport",
        "charset_normalizer": "encoding", "requests": "http_client",
        "cryptography": "security", "pyside6": "desktop", "customtkinter": "desktop",
        "kivy": "mobile", "pygame": "game", "dearpygui": "interface",
    }.items()},
    "cffi": ("main.py", "interop/declarations.py"),
    "express": ("src/app.js", "src/routes/products.js"),
    "fastify": ("src/app.js", "src/plugins/catalog.js"),
    "svelte": ("src/routes/+page.server.js", "src/lib/server/products.js"),
    "nuxt": ("tests/catalog.test.mjs", "server/utils/catalog.ts"),
    "handlebars": ("src/render.js", "src/helpers.js"),
    "ejs": ("src/routes/products.js", "src/services/catalog.js"),
    "pug": ("src/routes/orders.js", "src/mail/receipt.js"),
    "express-advanced": ("src/app.js", "src/domain/products/service.js"),
    "fastify-advanced": ("src/plugins/repository.ts", "src/domain/product-repository.ts"),
    "flask-advanced": ("shop/catalog.py", "shop/auth.py"),
    "django-advanced": ("catalog/models.py", "catalog/pricing.py"),
    "react-advanced": ("src/components/Header.tsx", "src/state/cart-context.tsx"),
    "nextjs-advanced": ("app/actions.ts", "lib/db.ts"),
    "vue-advanced": ("src/views/ProductView.vue", "src/state/cart.ts"),
    "angular-advanced": ("src/app/core/cart.store.ts", "src/app/core/cart-math.ts"),
    "svelte-advanced": ("src/routes/products/[id]/+page.server.js", "src/lib/server/db.js"),
    "nuxt-advanced": ("tests/validate.test.mjs", "shared/utils/validate.ts"),
    "astro-advanced": ("src/components/Reviews.astro", "src/lib/reviews.ts"),
    "pyside6-advanced": ("tracker/worker.py", "tracker/store.py"),
    "pygame-advanced": ("dodger/scenes.py", "dodger/scoring.py"),
    "requests-advanced": ("ghclient/client.py", "ghclient/models.py"),
    "lodash-advanced": ("src/main.js", "src/pipeline/orders.js"),
    "jquery-advanced": ("src/ui/cart.js", "src/services/cart-api.js"),
    "gsap-advanced": ("src/ui/page.js", "src/animations/hero.js"),
    "underscore-advanced": ("src/main.js", "src/catalog/shelf.js"),
    "modernizr-advanced": ("src/ui/gallery.js", "src/features/runtime.js"),
    "handlebars-advanced": ("src/index.js", "src/engine.js"),
    "ejs-advanced": ("src/routes/orders.js", "src/mail/render.js"),
    "pug-advanced": ("src/build/site.js", "src/build/compile.js"),
    "kivy-advanced": ("stopwatch/app.py", "stopwatch/screens.py"),
    "customtkinter-advanced": ("notes/app.py", "notes/widgets.py"),
    "dearpygui-advanced": ("monitor/app.py", "monitor/callbacks.py"),
    "boto3-advanced": ("archive/sync.py", "archive/objects.py"),
    "urllib3-advanced": ("feeds/client.py", "feeds/policy.py"),
    "cryptography-advanced": ("vault/store.py", "vault/keys.py"),
    "cffi-advanced": ("native/sorter.py", "native/compare.py"),
    "packaging-advanced": ("lockcheck/check.py", "lockcheck/pins.py"),
    "typing_extensions-advanced": ("events/dispatch.py", "events/handlers.py"),
    "idna-advanced": ("hosts/normalize.py", "hosts/convert.py"),
    "certifi-advanced": ("tlscheck/probe.py", "tlscheck/context.py"),
    "charset_normalizer-advanced": ("decoder/convert.py", "decoder/detect.py"),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path, help="Path to the mct-cli binary")
    args = parser.parse_args()
    cli = args.cli.resolve()
    failures = []
    for name, (tool, arguments, expected) in CASES.items():
        command = [str(cli), "--root", str(STOREFRONTS.get(name, ROOT / name))]
        try:
            subprocess.run(command + ["init"], check=True, capture_output=True, text=True)
            result = subprocess.run(
                command + ["call", "--tool", tool, "--args", json.dumps(arguments)],
                check=True, capture_output=True, text=True,
            )
            if expected not in result.stdout:
                raise ValueError(f"missing {expected!r} in {result.stdout}")
            if name in HIERARCHIES:
                source, target = HIERARCHIES[name]
                graph = subprocess.run(
                    command + ["call", "--tool", "get_dependency_graph", "--args", json.dumps({"module": source})],
                    check=True, capture_output=True, text=True,
                )
                edge = f"{source},{target},1"
                if edge not in graph.stdout:
                    raise ValueError(f"missing import edge {edge!r} in {graph.stdout}")
        except (OSError, subprocess.CalledProcessError, ValueError) as error:
            failures.append(name)
            print(f"FAIL {name}: {error}")
        else:
            print(f"PASS {name}")
    return bool(failures)


if __name__ == "__main__":
    raise SystemExit(main())
