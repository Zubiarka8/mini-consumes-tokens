//! An inline event handler attribute (`onclick="save()"`) runs its value as
//! JavaScript, so each function it calls by name is a `calls` relation to a
//! JavaScript function, through the real parse -> SQLite -> query pipeline
//! with both parsers: `save` in `app.js` is no dead code. A member call
//! (`form.reset()`), a keyword (`return`, `if`), text inside a string
//! literal and a non-event attribute name nothing. Only a JavaScript
//! `function` qualifies: a CSS rule or an HTML element of the same name
//! never does. The HTML standard runs an event handler content attribute's
//! value as the body of a function called on the event.
//!
//! The project is written to a temporary directory, so its names never
//! become candidates in this repository's own index.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use mct_core::{LanguageRegistry, RelationKind};
use mct_index::{Index, Resolution};
use mct_lang_css::CssParser;
use mct_lang_html::HtmlParser;
use mct_lang_js_ts::JsTsParser;

const HTML: &str = r#"<html><head><script src="app.js"></script></head>
<body>
<button onclick="save()">Save</button>
<form id="f" onsubmit="return validate(this) && track('submit()');">
  <input onchange="form.reset(); if (ready) { refresh(1) }" title="clear()">
</form>
<div class="clear" ONMOUSEOVER = "highlight ( event )"></div>
</body></html>
"#;

const JS: &str = "\
function save() { return 1; }
function validate(f) { return !!f; }
function track(name) { return name; }
function refresh(n) { return n; }
function highlight(e) { return e; }
function clear() { return 0; }
function reset() { return 0; }
";

fn calls_in(source: &str) -> Vec<String> {
    let parsed = mct_corpus::parse_source(&HtmlParser, "index.html", "HTML", source);
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == RelationKind::Calls)
        .map(|(i, r)| {
            let target = parsed.relation_targets.iter().find(|t| t.relation == i);
            let language = target.and_then(|t| t.language.clone()).unwrap_or_default();
            format!("{} {} {language}", r.location.line, r.to_name)
        })
        .collect()
}

#[test]
fn an_event_handler_calls_each_function_it_names() {
    assert_eq!(
        calls_in(HTML),
        [
            "3 save javascript_typescript",
            "4 validate javascript_typescript",
            "4 track javascript_typescript",
            "5 refresh javascript_typescript",
            "7 highlight javascript_typescript",
        ]
    );
}

#[test]
fn no_other_attribute_or_markup_calls_anything() {
    assert!(calls_in("<p title=\"save()\" data-on=\"x()\">save()</p>\n").is_empty());
    assert!(calls_in("<a href=\"javascript:void(0)\" on=\"y()\">a</a>\n").is_empty());
}

#[test]
fn an_inline_script_calls_each_function_it_names() {
    assert_eq!(
        calls_in(
            "<script>\n// skip()\nboot(); window.go(); app.member(); const s = 'no()';\n\
             if (/[\"(]/.test(s)) { nested(inner()) }\n</script>\n\
             <script type=\"module\">start()</script>\n"
        ),
        [
            "3 boot javascript_typescript",
            "3 go javascript_typescript",
            "4 nested javascript_typescript",
            "4 inner javascript_typescript",
            "6 start javascript_typescript",
        ]
    );
}

/// A name the page declares itself, or imports from a package, is not a
/// function of another file; data blocks are not JavaScript.
#[test]
fn a_name_the_page_binds_is_not_another_files_function() {
    assert_eq!(
        calls_in(
            "<script>function save() {} const f = (cb) => cb(); save(); f(); ({ m() {} })</script>\n\
             <button onclick=\"save(); other()\">x</button>\n\
             <script type=\"module\">import v, { ref } from 'vue'; ref(); v();\n\
             import { boot as b } from './a.js'; b()</script>\n\
             <script type=\"application/json\">data()</script>\n\
             <script type=\"text/template\">tpl()</script>\n"
        ),
        [
            "2 other javascript_typescript",
            "4 boot javascript_typescript",
        ]
    );
}

#[test]
fn template_values_in_a_script_or_handler_are_not_calls() {
    assert_eq!(
        calls_in(
            "<script>go({{ url_for('x') }}); {% if has('y') %}run();{% endif %}</script>\n\
             <b onclick=\"open_({{ id_of(x) }})\">x</b>\n\
             <b onclick=\"{% if a > has('y') %}shut(){% endif %}\">x</b>\n"
        ),
        [
            "1 go javascript_typescript",
            "1 run javascript_typescript",
            "2 open_ javascript_typescript",
            "3 shut javascript_typescript",
        ]
    );
}

#[test]
fn a_module_import_links_the_local_file() {
    let parsed = mct_corpus::parse_source(
        &HtmlParser,
        "index.html",
        "HTML",
        "<script type=\"module\">import { a } from './js/a.js'; import 'vue';</script>\n",
    );
    let imports: Vec<_> = parsed
        .relations
        .iter()
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["./js/a.js", "a"]);
    assert!(parsed
        .relation_targets
        .iter()
        .any(|t| t.path.as_deref() == Some("js/a.js")));
}

/// The names `source` calls, without lines or languages.
fn names_in(source: &str) -> Vec<String> {
    calls_in(source)
        .iter()
        .map(|call| call.split(' ').nth(1).unwrap().to_string())
        .collect()
}

/// A browser decodes the character references of an attribute before it
/// runs a handler. It never decodes those of a script body.
#[test]
fn a_handler_is_read_with_its_character_references_decoded() {
    for value in [
        "go(&quot;x&quot;)",
        "go(&#34;x&#34;)",
        "go(&#x22;x&#x22;)",
        "go({&quot;id&quot;: 1})",
        "if (a &lt; b &amp;&amp; c) go(&#39;x&#39;)",
        "go({{ data|tojson }}, &quot;x&quot;)",
    ] {
        let source = format!("<b onclick=\"{value}\">x</b>\n");
        assert_eq!(names_in(&source), ["go"], "{value}");
    }
    // Decoded once, so this is the text `&quot;stop()&quot;` in a string.
    let twice = "<b onclick=\"go('&amp;quot;stop()&amp;quot;')\">x</b>\n";
    assert_eq!(names_in(twice), ["go"]);
    assert!(names_in("<b onclick=\"x = &quot;stop()&quot;\">x</b>\n").is_empty());
    assert_eq!(
        names_in("<script>const t = '&#39;; go(); //';</script>\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_name_bound_by_a_loop_a_catch_or_a_pattern_is_not_called() {
    for code in [
        "for (const cb of list) cb()",
        "import * as cb from './a.js'; cb()",
        "for (let cb in map) { cb() }",
        "for (const [k, cb] of map) cb()",
        "try { x } catch (cb) { cb() }",
        "const { a: cb } = x; cb()",
        "const { a: { cb = 1 } } = x; cb()",
        "window.cb = function () {}; cb()",
        "document.on(() => { globalThis.cb = () => 1 }); cb()",
    ] {
        let source = format!("<script>{code}</script>\n");
        assert!(names_in(&source).is_empty(), "{code}");
    }
    // A key, a default value and the list looped over are uses.
    assert_eq!(
        names_in("<script>const { [key()]: a } = x; const { [k]: b } = x; k()</script>\n"),
        ["key", "k"]
    );
    assert_eq!(
        names_in("<script>const { cb: a = go() } = x; cb()</script>\n"),
        ["go", "cb"]
    );
    assert_eq!(
        names_in("<script>for (const a of list()) {}</script>\n"),
        ["list"]
    );
}

#[test]
fn a_handler_sees_the_globals_of_the_page_only() {
    let page = |script: &str| names_in(&format!("{script}<b onclick=\"save()\">x</b>\n"));
    assert!(page("<script>function save() {}</script>").is_empty());
    assert!(page("<script>window.save = () => 1</script>").is_empty());
    // A module's names and a loop's variable are not globals.
    assert_eq!(
        page("<script type=\"module\">function save() {}</script>"),
        ["save"]
    );
    assert_eq!(page("<script>for (const save of x) {}</script>"), ["save"]);
    // Publishing another file's function declares nothing new.
    assert_eq!(
        page("<script type=\"module\">import { save } from './a.js'; window.save = save;</script>"),
        ["save"]
    );
}

#[test]
fn a_script_with_a_src_does_not_run_its_body() {
    assert!(names_in("<script src=\"app.js\">ignored()</script>\n").is_empty());
    assert!(names_in("<script src=\"\">ignored()</script>\n").is_empty());
}

#[test]
fn a_callee_glued_to_a_template_value_is_unknown() {
    let calls = names_in(
        "<script>init_{{ id }}(); {{ fn }}(); go('{{ x }}'); run({{ x }});</script>\n\
         <b onclick=\"toggle_{{ id }}(); shut()\">x</b>\n",
    );
    assert_eq!(calls, ["go", "run", "shut"]);
}

/// The files of a call's target: what the index makes of a page and its
/// scripts.
fn call_targets(page: &str, name: &str, more: &[(&str, &str)]) -> Vec<(Resolution, Vec<String>)> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "mct-lang-html-module-calls-{}-{unique}",
        std::process::id()
    ));
    let files = [
        ("index.html", page),
        ("a.js", "export function boot() {}\n"),
        (
            "z.js",
            "export function boot() {}\nexport function only() {}\n",
        ),
        ("public/w.js", "export function boot() {}\n"),
    ];
    for (path, text) in files.iter().chain(more) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut registry = LanguageRegistry::new();
    registry.register(Arc::new(HtmlParser));
    registry.register(Arc::new(JsTsParser));
    let index = mct_corpus::open_indexed_with_registry(
        &root,
        &registry,
        4 + more.len(),
        "page and scripts",
    );
    let found = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|hit| hit.relative_path == "index.html" && hit.kind == "calls")
        .map(|hit| {
            let ids: Vec<_> = hit.target_id.into_iter().collect();
            let files = index.symbols_by_ids(&ids).unwrap();
            let files = files.into_iter().map(|s| s.relative_path).collect();
            (hit.resolution, files)
        })
        .collect();
    std::fs::remove_dir_all(&root).unwrap();
    found
}

#[test]
fn an_imported_function_is_the_one_of_the_file_it_names() {
    for (spec, file) in [
        ("./a.js", "a.js"),
        ("./z.js", "z.js"),
        ("./z.js?v=2", "z.js"),
        ("./z", "z.js"),
        ("/w.js", "public/w.js"),
    ] {
        let page = format!(
            "<script type=\"module\">import {{ boot as b }} from \"{spec}\"; b()</script>\n"
        );
        assert_eq!(
            call_targets(&page, "boot", &[]),
            [(Resolution::Resolved, vec![file.to_string()])],
            "{spec}"
        );
    }
}

/// `/s.js` is served from `static/` in a SvelteKit app, not from `public/`.
#[test]
fn an_imported_function_is_found_under_the_framework_web_root() {
    let page = "<script type=\"module\">import { boot } from \"/s.js\"; boot()</script>\n";
    let files = [
        ("svelte.config.js", "export default {};\n"),
        ("static/s.js", "export function boot() {}\n"),
        ("public/s.js", "export function boot() {}\n"),
    ];
    assert_eq!(
        call_targets(page, "boot", &files),
        [(Resolution::Resolved, vec!["static/s.js".to_string()])]
    );
}

/// A module function published for the handlers through a wrapper is used by
/// that wrapper: the import is the nearer binding of the name.
#[test]
fn an_imported_function_published_by_a_wrapper_is_called() {
    for script in [
        "import { boot } from './a.js'; window.boot = () => boot(1);",
        "import { boot } from './a.js'; window.boot = function (e) { x(); boot(e) };",
        "import { boot as b } from './a.js'; window.boot = () => b();",
        "import { boot } from './a.js'; globalThis.boot = () => { boot() }",
        // The name of a default import is its function's, when they agree.
        "import boot from './a.js'; window.boot = () => boot();",
    ] {
        let page =
            format!("<script type=\"module\">{script}</script>\n<b onclick=\"boot()\">x</b>\n");
        assert_eq!(
            call_targets(&page, "boot", &[]),
            [(Resolution::Resolved, vec!["a.js".to_string()])],
            "{script}"
        );
    }
    // The import also wins over a function another script declares.
    let page = "<script>function boot() {}</script>\n\
                <script type=\"module\">import { boot } from './a.js'; boot()</script>\n";
    assert_eq!(
        call_targets(page, "boot", &[]),
        [(Resolution::Resolved, vec!["a.js".to_string()])]
    );
}

/// `only` is a function of `z.js`, which none of these pages call.
#[test]
fn a_wrapper_of_something_else_links_no_other_file() {
    for script in [
        // The wrapped function is the script's own, or comes from elsewhere.
        "const only = () => 1; window.only = () => only();",
        "import { only } from 'pkg'; window.only = () => only();",
        "import { only } from 'https://cdn.example/z.js'; window.only = () => only();",
        "import * as only from './z.js'; window.only = () => only();",
        "window.only = function only() { only() };",
        // `window.only` is the page's function, not the import.
        "import { only } from './z.js'; window.only = () => 1; window.only();",
    ] {
        let page =
            format!("<script type=\"module\">{script}</script>\n<b onclick=\"only()\">x</b>\n");
        assert!(call_targets(&page, "only", &[]).is_empty(), "{script}");
    }
    // A default import of another name is not looked up in other files.
    let page = "<script type=\"module\">import only from './a.js'; only()</script>\n";
    assert_eq!(
        call_targets(page, "only", &[]),
        [(Resolution::Unresolved, vec![])]
    );
}

/// `var self = this` is an object of the page, not the window.
#[test]
fn a_local_self_is_not_the_window() {
    let page = |script: &str| names_in(&format!("{script}<b onclick=\"save()\">x</b>\n"));
    assert_eq!(
        page("<script>function F() { var self = this; self.save = function () {}; self.run() }</script>"),
        ["save"]
    );
    assert_eq!(page("<script>self.run()</script>"), ["run", "save"]);
    // The module's own `go` does not hide the one of the window.
    assert_eq!(
        page("<script type=\"module\">const go = 1; window.go()</script>"),
        ["go", "save"]
    );
}

/// `only` exists in one local file, so a link by name alone would find it.
#[test]
fn a_function_imported_from_elsewhere_is_not_a_local_one() {
    for (base, spec) in [
        ("", "https://cdn.example/x.js"),
        ("", "//cdn.example/z.js"),
        ("", "pkg"),
        ("", "../../out/z.js"),
        ("<base href=\"https://cdn.example/\">", "./z.js"),
    ] {
        let page = format!(
            "{base}<script type=\"module\">import {{ only }} from \"{spec}\"; only()</script>\n"
        );
        assert!(call_targets(&page, "only", &[]).is_empty(), "{base}{spec}");
    }
    let page = "<script type=\"module\">import { only } from './a.js'; only()</script>\n";
    assert_eq!(
        call_targets(page, "only", &[]),
        [(Resolution::Unresolved, vec![])]
    );
}

fn indexed() -> (Index, PathBuf) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "mct-lang-html-event-handlers-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("index.html"), HTML).unwrap();
    std::fs::write(root.join("app.js"), JS).unwrap();
    std::fs::write(root.join("style.css"), ".clear { color: red; }\n").unwrap();
    let mut registry = LanguageRegistry::new();
    registry.register(Arc::new(HtmlParser));
    registry.register(Arc::new(CssParser));
    registry.register(Arc::new(JsTsParser));
    let index = mct_corpus::open_indexed_with_registry(
        &root,
        &registry,
        3,
        "index.html, app.js, style.css",
    );
    (index, root)
}

#[test]
fn a_handler_call_resolves_to_the_javascript_function() {
    let (index, root) = indexed();
    for name in ["save", "validate", "track", "refresh", "highlight"] {
        let hits: Vec<_> = index
            .find_references(name)
            .unwrap()
            .into_iter()
            .filter(|h| h.relative_path == "index.html" && h.kind == "calls")
            .collect();
        assert_eq!(hits.len(), 1, "{name}: {hits:?}");
        assert_eq!(hits[0].resolution, Resolution::Resolved, "{name}: {hits:?}");
        let target = index.symbols_by_ids(&[hits[0].target_id.unwrap()]).unwrap();
        assert_eq!(target[0].relative_path, "app.js", "{name}");
    }
    for name in ["clear", "reset"] {
        let calls: Vec<_> = index
            .find_references(name)
            .unwrap()
            .into_iter()
            .filter(|h| h.kind == "calls")
            .collect();
        assert!(calls.is_empty(), "{name}: {calls:?}");
    }
    std::fs::remove_dir_all(root).ok();
}
