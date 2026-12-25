//! HTTP join points across languages (issue #561, ADR-038): a `fetch` or
//! `axios` call with a literal path is linked to the axum or Express handler
//! that declares the same endpoint. The link is proven by the literal value,
//! never by a name, and every existing relation keeps its resolution.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-mcp-server/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use mct_index::{ExcludeSet, Index, RelationHit, Resolution, ResolutionEvidence};

struct Project {
    root: PathBuf,
    index: Index,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "mct-http-join-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join(".mct-index")).unwrap();
        for (path, contents) in files {
            write(&root, path, contents);
        }
        let root = root.canonicalize().unwrap();
        let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
        index
            .reindex(&mct_languages::build_registry(), true)
            .unwrap();
        Self { root, index }
    }

    fn callers(&self, handler: &str) -> Vec<RelationHit> {
        self.index.find_callers(handler).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write(root: &Path, rel: &str, contents: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

const AXUM: &str = r#"
use axum::{routing::get, Router};
async fn list_orders() {}
async fn show_order() {}
fn app() -> Router {
    Router::new()
        .route("/api/orders", get(list_orders))
        .route("/api/orders/{id}", get(show_order))
}
"#;

fn only(hits: &[RelationHit]) -> &RelationHit {
    assert_eq!(hits.len(), 1, "{hits:?}");
    &hits[0]
}

#[test]
fn fetch_calls_the_axum_handler_that_declares_the_endpoint() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "web/app.js",
            "function loadOrders() { return fetch(\"/api/orders\"); }",
        ),
    ]);
    let callers = project.callers("list_orders");
    let hit = only(&callers);
    assert_eq!(hit.from_symbol, "loadOrders");
    assert_eq!(hit.relative_path, "web/app.js");
    assert_eq!(hit.kind, "calls");
    assert_eq!(hit.resolution, Resolution::Resolved);
    assert_eq!(hit.evidence, ResolutionEvidence::Declared);
    assert!(hit.target_id.is_some());
    assert_eq!(hit.candidates[0].relative_path, "server/api.rs");
}

#[test]
fn fetch_calls_the_express_handler_that_declares_the_endpoint() {
    let project = Project::new(&[
        (
            "server/app.js",
            "const express = require(\"express\");\nconst app = express();\n\
             function listOrders(req, res) {}\napp.get(\"/api/orders\", listOrders);\n",
        ),
        (
            "web/app.ts",
            "export async function load() { await fetch('/api/orders'); }",
        ),
    ]);
    let hit_list = project.callers("listOrders");
    let hit = only(&hit_list);
    assert_eq!(hit.from_symbol, "load");
    assert_eq!(hit.resolution, Resolution::Resolved);
}

#[test]
fn path_parameters_match_across_spellings() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "server/app.js",
            "const express = require(\"express\");\nfunction getUser(req, res) {}\n\
             express().get(\"/api/users/:id\", getUser);\n",
        ),
        (
            "web/app.js",
            "function a(id) { return fetch(`/api/orders/${id}`); }\n\
             function b(id) { return fetch(`/api/users/${id}`); }\n\
             function c() { return fetch('/api/orders/[id]'); }\n",
        ),
    ]);
    let orders = project.callers("show_order");
    let mut from: Vec<_> = orders.iter().map(|h| h.from_symbol.as_str()).collect();
    from.sort_unstable();
    assert_eq!(from, ["a", "c"], "{orders:?}");
    assert_eq!(only(&project.callers("getUser")).from_symbol, "b");
}

#[test]
fn axios_uses_its_method_name_and_fetch_its_options() {
    let project = Project::new(&[
        (
            "server/api.rs",
            "use axum::{routing::{get, post}, Router};\nasync fn list() {}\nasync fn create() {}\n\
             fn app() -> Router { Router::new().route(\"/notes\", get(list).post(create)) }",
        ),
        (
            "web/app.js",
            "function a() { return axios.get('/notes'); }\n\
             function b() { return fetch('/notes', { method: 'POST' }); }\n",
        ),
    ]);
    assert_eq!(only(&project.callers("list")).from_symbol, "a");
    assert_eq!(only(&project.callers("create")).from_symbol, "b");
}

#[test]
fn what_is_not_a_literal_match_gives_no_link() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "web/app.js",
            "function method() { return fetch('/api/orders', { method: 'POST' }); }\n\
             function concatenated(base) { return fetch(base + '/api/orders'); }\n\
             function middle(x) { return fetch(`/api/${x}/orders`); }\n\
             function other_host() { return fetch('https://example.com/api/orders'); }\n\
             function dynamic_method(m) { return fetch('/api/orders', { method: m }); }\n\
             function spread(o) { return fetch('/api/orders', { ...o }); }\n\
             function other_path() { return fetch('/api/invoices'); }\n",
        ),
    ]);
    assert!(project.callers("list_orders").is_empty());
    assert!(project.callers("show_order").is_empty());
}

#[test]
fn an_endpoint_declared_twice_is_ambiguous_and_picks_none() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "fixtures/app.js",
            "const express = require(\"express\");\nfunction fakeOrders(req, res) {}\n\
             express().get(\"/api/orders\", fakeOrders);\n",
        ),
        (
            "web/app.js",
            "function load() { return fetch('/api/orders'); }",
        ),
    ]);
    for handler in ["list_orders", "fakeOrders"] {
        let hits = project.callers(handler);
        let hit = only(&hits);
        assert_eq!(hit.from_symbol, "load");
        assert_eq!(hit.resolution, Resolution::Ambiguous, "{handler}");
        assert_eq!(hit.evidence, ResolutionEvidence::Candidates);
        assert_eq!(hit.target_id, None);
    }
}

#[test]
fn a_handler_imported_from_elsewhere_or_computed_declares_nothing() {
    let project = Project::new(&[
        (
            "server/api.rs",
            "use axum::{routing::get, Router};\nuse crate::h::imported;\nfn local() {}\n\
             fn app() -> Router { Router::new().route(\"/a\", get(imported))\
             .route(path(), get(local)).route(\"/c\", get(|| async {})) }",
        ),
        (
            "web/app.js",
            "function a() { fetch('/a'); fetch('/b'); fetch('/c'); }",
        ),
    ]);
    assert!(project.callers("imported").is_empty());
    assert!(project.callers("local").is_empty());
}

#[test]
fn a_same_named_function_in_another_scope_is_never_picked() {
    let project = Project::new(&[
        (
            "server/api.rs",
            "use axum::{routing::get, Router};\nfn dup() {}\nmod inner { pub fn dup() {} }\n\
             fn app() -> Router { Router::new().route(\"/b\", get(dup)) }",
        ),
        ("web/app.js", "function a() { fetch('/b'); }"),
    ]);
    let hits = project.callers("dup");
    let hit = only(&hits);
    assert_eq!(hit.resolution, Resolution::Ambiguous, "{hit:?}");
    assert_eq!(hit.target_id, None);
}

#[test]
fn the_link_follows_reindexing_and_leaves_other_relations_alone() {
    let mut project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "web/app.js",
            "function load() { return fetch('/api/orders'); }",
        ),
    ]);
    let registry = mct_languages::build_registry();

    // No change: the pass writes nothing.
    let report = project.index.reindex(&registry, false).unwrap();
    assert!(!report.published, "{report:?}");

    // The handler moves out of the route: the link goes away.
    write(
        &project.root,
        "server/api.rs",
        "use axum::{routing::get, Router};\nasync fn list_orders() {}\nfn app() -> Router { Router::new() }",
    );
    project
        .index
        .reindex_paths(&registry, &[project.root.join("server/api.rs")])
        .unwrap();
    assert!(project.callers("list_orders").is_empty());

    // The route comes back: so does the link.
    write(&project.root, "server/api.rs", AXUM);
    project
        .index
        .reindex_paths(&registry, &[project.root.join("server/api.rs")])
        .unwrap();
    assert_eq!(only(&project.callers("list_orders")).from_symbol, "load");

    // The frontend file is deleted: the link goes with it.
    fs::remove_file(project.root.join("web/app.js")).unwrap();
    project
        .index
        .reindex_paths(&registry, &[project.root.join("web/app.js")])
        .unwrap();
    assert!(project.callers("list_orders").is_empty());
}

#[test]
fn flask_and_fastapi_routes_are_declared_and_clients_use_them() {
    let project = Project::new(&[
        (
            "app/api.py",
            "from flask import Flask\napp = Flask(__name__)\n\
             @app.route('/api/orders/<int:order_id>', methods=['GET', 'DELETE'])\n\
             def order(order_id):\n    pass\n\
             @app.get(\"/api/health\")\ndef health():\n    pass\n\
             @app.post(f\"/api/{x}\")\ndef computed():\n    pass\n",
        ),
        (
            "web/app.js",
            "function a(id) { return fetch(`/api/orders/${id}`); }\n\
             function b(id) { return fetch(`/api/orders/${id}`, { method: 'DELETE' }); }\n\
             function c() { return fetch('/api/orders/1', { method: 'POST' }); }\n",
        ),
        (
            "tests/test_api.py",
            "def test_health(client):\n    client.get('/api/health')\n",
        ),
    ]);
    let mut from: Vec<_> = project
        .callers("order")
        .iter()
        .map(|h| h.from_symbol.clone())
        .collect();
    from.sort_unstable();
    assert_eq!(from, ["a", "b"]);
    assert_eq!(only(&project.callers("health")).from_symbol, "test_health");
    assert!(project.callers("computed").is_empty());
}

#[test]
fn go_routes_are_declared_and_httptest_requests_use_them() {
    let project = Project::new(&[
        (
            "server/main.go",
            "package main\nimport (\"net/http\"; \"github.com/gin-gonic/gin\")\n\
             func listOrders(c *gin.Context) {}\nfunc showOrder(w http.ResponseWriter, r *http.Request) {}\n\
             func setup(r *gin.Engine, mux *http.ServeMux) {\n\
             \tr.GET(\"/api/orders\", listOrders)\n\
             \tmux.HandleFunc(\"GET /api/orders/{id}\", showOrder)\n\
             \tmux.HandleFunc(\"/api/any\", showOrder)\n}\n",
        ),
        (
            "server/main_test.go",
            "package main\nimport (\"net/http\"; \"net/http/httptest\")\n\
             func TestList(t *testing.T) { httptest.NewRequest(\"GET\", \"/api/orders\", nil) }\n\
             func TestShow(t *testing.T) { httptest.NewRequest(http.MethodGet, \"/api/orders/7\", nil) }\n",
        ),
        ("web/app.js", "function a(id) { return fetch(`/api/orders/${id}`); }"),
    ]);
    assert_eq!(only(&project.callers("listOrders")).from_symbol, "TestList");
    let mut from: Vec<_> = project
        .callers("showOrder")
        .iter()
        .map(|h| h.from_symbol.clone())
        .collect();
    from.sort_unstable();
    assert_eq!(from, ["a"]);
}

#[test]
fn spring_routes_use_the_class_prefix_and_mockmvc_uses_them() {
    let project = Project::new(&[
        (
            "src/OrderController.java",
            "import org.springframework.web.bind.annotation.*;\n\
             @RestController\n@RequestMapping(\"/api/orders\")\npublic class OrderController {\n\
             @GetMapping\npublic String list() { return \"\"; }\n\
             @GetMapping(\"/{id}\")\npublic String show() { return \"\"; }\n\
             @RequestMapping(value = \"/{id}\", method = RequestMethod.DELETE)\npublic void remove() {}\n\
             @PostMapping(PATH)\npublic void create() {}\n}\n\
             @RestController\n@RequestMapping(BASE)\nclass Other {\n@GetMapping(\"/x\")\npublic void x() {}\n}\n",
        ),
        (
            "src/OrderTest.java",
            "import org.springframework.test.web.servlet.MockMvc;\nclass OrderTest {\n\
             void listWorks() throws Exception { mvc.perform(get(\"/api/orders\")); }\n\
             void removeWorks() throws Exception { mvc.perform(delete(\"/api/orders/7\")); }\n}\n",
        ),
        (
            "web/app.js",
            "function a(id) { return fetch(`/api/orders/${id}`); }\n\
             function b(id) { return fetch(`/api/orders/${id}`, { method: 'DELETE' }); }",
        ),
    ]);
    assert_eq!(only(&project.callers("list")).from_symbol, "listWorks");
    assert_eq!(only(&project.callers("show")).from_symbol, "a");
    assert_eq!(only(&project.callers("remove")).from_symbol, "b");
    assert!(project.callers("create").is_empty());
    assert!(project.callers("x").is_empty());
}

#[test]
fn kotlin_spring_routes_use_the_class_prefix() {
    let project = Project::new(&[
        (
            "src/Orders.kt",
            "import org.springframework.web.bind.annotation.*\n\
             @RestController\n@RequestMapping(\"/api/orders\")\nclass Orders {\n\
             @GetMapping\nfun listAll(): String = \"\"\n\
             @GetMapping(\"/{id}\")\nfun showOne(): String = \"\"\n\
             @RequestMapping(value = [\"/{id}\"], method = [RequestMethod.DELETE])\nfun dropOne() {}\n\
             @PostMapping(path = \"/x\")\nfun makeOne() {}\n}\n",
        ),
        (
            "web/app.js",
            "function a() { return fetch('/api/orders'); }\n\
             function b(id) { return fetch(`/api/orders/${id}`); }\n\
             function c() { return fetch('/api/orders/x', { method: 'POST' }); }",
        ),
    ]);
    assert_eq!(only(&project.callers("listAll")).from_symbol, "a");
    assert_eq!(only(&project.callers("showOne")).from_symbol, "b");
    assert_eq!(only(&project.callers("makeOne")).from_symbol, "c");
}

#[test]
fn aspnet_controllers_and_minimal_apis_declare_routes() {
    let project = Project::new(&[
        (
            "Api/OrdersController.cs",
            "using Microsoft.AspNetCore.Mvc;\n[ApiController]\n[Route(\"api/orders\")]\n\
             public class OrdersController : ControllerBase {\n\
             [HttpGet]\npublic string ListAll() => \"\";\n\
             [HttpGet(\"{id:int}\")]\npublic string ShowOne(int id) => \"\";\n\
             [HttpDelete(\"~/api/gone\")]\npublic void Gone() {}\n}\n\
             [Route(\"api/[controller]\")]\npublic class TokenController : ControllerBase {\n\
             [HttpGet]\npublic string Tokened() => \"\";\n}\n",
        ),
        (
            "Api/Program.cs",
            "using Microsoft.AspNetCore.Builder;\nvar app = WebApplication.Create();\n\
             app.MapPost(\"/api/ping\", Ping);\n\
             static string Ping() => \"pong\";\n",
        ),
        (
            "Api.Tests/OrdersTests.cs",
            "using System.Net.Http;\nclass OrdersTests {\n\
             async Task ListWorks(HttpClient client) { await client.GetAsync(\"/api/orders\"); }\n\
             async Task PingWorks(HttpClient client) { await client.PostAsync(\"/api/ping\", null); }\n}\n",
        ),
        (
            "web/app.js",
            "function a(id) { return fetch(`/api/orders/${id}`); }\n\
             function b() { return fetch('/api/gone', { method: 'DELETE' }); }\n\
             function c() { return fetch('/api/token'); }",
        ),
    ]);
    let mut list: Vec<_> = project
        .callers("ListAll")
        .iter()
        .map(|h| h.from_symbol.clone())
        .collect();
    list.sort_unstable();
    assert_eq!(list, ["ListWorks"]);
    assert_eq!(only(&project.callers("ShowOne")).from_symbol, "a");
    assert_eq!(only(&project.callers("Gone")).from_symbol, "b");
    assert_eq!(only(&project.callers("Ping")).from_symbol, "PingWorks");
    assert!(project.callers("Tokened").is_empty());
}

#[test]
fn symfony_routes_are_declared_and_laravel_tests_use_them() {
    let project = Project::new(&[
        (
            "src/OrderController.php",
            "<?php\nuse Symfony\\Component\\Routing\\Attribute\\Route;\n\
             #[Route('/api/orders')]\nclass OrderController {\n\
             #[Route('/', methods: ['GET'])]\npublic function index() {}\n\
             #[Route('/{id}', methods: ['GET', 'DELETE'])]\npublic function item() {}\n\
             #[Route('/any')]\npublic function anything() {}\n}\n",
        ),
        (
            "tests/OrderTest.php",
            "<?php\nuse Illuminate\\Foundation\\Testing\\TestCase;\nclass OrderTest extends TestCase {\n\
             public function testIndex() { $this->getJson('/api/orders'); }\n\
             public function testAny() { $this->get('/api/orders/any'); }\n}\n",
        ),
        ("web/app.js", "function a(id) { return fetch(`/api/orders/${id}`); }"),
    ]);
    assert_eq!(only(&project.callers("index")).from_symbol, "testIndex");
    assert_eq!(only(&project.callers("item")).from_symbol, "a");
    assert!(project.callers("anything").is_empty());
}

#[test]
fn curl_to_this_machine_uses_an_endpoint() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "scripts/smoke.sh",
            "#!/usr/bin/env bash\nlist() {\n  curl -s http://localhost:3000/api/orders\n}\n\
             other() {\n  curl -s https://example.com/api/orders\n  curl -s -X POST http://localhost:3000/api/orders\n  curl -s \"http://localhost:3000/$path\"\n}\n",
        ),
    ]);
    let hits = project.callers("list_orders");
    assert_eq!(only(&hits).from_symbol, "list");
}

#[test]
fn powershell_requests_to_this_machine_use_an_endpoint() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "scripts/Smoke.ps1",
            "function Get-Orders {\n  Invoke-RestMethod -Uri \"http://localhost:3000/api/orders\" -Method Get\n}\n\
             function Other {\n  Invoke-RestMethod -Uri http://localhost:3000/api/orders -Method Post\n  \
             Invoke-WebRequest \"https://example.com/api/orders\"\n  Invoke-RestMethod -Uri \"http://localhost:3000/$path\"\n}\n",
        ),
    ]);
    let hits = project.callers("list_orders");
    assert_eq!(only(&hits).from_symbol, "Get-Orders");
}

#[test]
fn lapis_and_httplib_routes_are_declared() {
    let project = Project::new(&[
        (
            "app.lua",
            "local lapis = require(\"lapis\")\nlocal app = lapis.Application()\n\
             local function list_orders(self) return {} end\n\
             app:get(\"/api/orders\", list_orders)\n\
             app:get(\"/api/anon\", function(self) return {} end)\n",
        ),
        (
            "server.cpp",
            "#include <httplib.h>\nvoid show_order(const httplib::Request&, httplib::Response&) {}\n\
             void serve(httplib::Server& svr) { svr.Get(\"/api/orders/:id\", show_order); }\n\
             void probe(httplib::Client& cli) { cli.Get(\"/api/orders\"); }\n",
        ),
        ("web/app.js", "function a(id) { return fetch(`/api/orders/${id}`); }"),
    ]);
    assert_eq!(only(&project.callers("list_orders")).from_symbol, "probe");
    assert_eq!(only(&project.callers("show_order")).from_symbol, "a");
}

#[test]
fn reqwest_requests_to_this_machine_use_an_endpoint() {
    let project = Project::new(&[
        (
            "server/main.rs",
            "use axum::{routing::get, Router};\nasync fn health() {}\n\
             fn app() -> Router { Router::new().route(\"/api/health\", get(health)) }\n",
        ),
        (
            "client/main.rs",
            "async fn ping(client: &reqwest::Client) {\n\
             \x20   client.get(\"http://localhost:3000/api/health\").send().await;\n\
             \x20   let _ = reqwest::get(\"https://example.com/api/health\").await;\n\
             \x20   let _ = reqwest::get(\"/api/health\").await;\n}\n\
             async fn direct() { reqwest::get(\"http://127.0.0.1/api/health\").await; }\n",
        ),
        (
            "other/lookup.rs",
            "fn f(map: &std::collections::HashMap<String, u8>) { map.get(\"/api/health\"); }\n",
        ),
    ]);
    let mut from: Vec<_> = project
        .callers("health")
        .iter()
        .map(|h| h.from_symbol.clone())
        .collect();
    from.sort_unstable();
    assert_eq!(from, ["direct", "ping"]);
}

#[test]
fn jquery_and_xmlhttprequest_use_an_endpoint() {
    let project = Project::new(&[
        (
            "server/app.js",
            "const express = require('express');\nconst app = express();\n\
             function list(req, res) {}\nfunction create(req, res) {}\n\
             app.get('/api/items', list);\napp.post('/api/items', create);\n",
        ),
        (
            "web/legacy.js",
            "function a() { return $.ajax({ url: '/api/items', type: 'GET' }); }\n\
             function b() { return $.post('/api/items', {}); }\n\
             function c() { var x = new XMLHttpRequest(); x.open('GET', '/api/items'); }\n\
             function d() { window.open('/api/items'); }\n\
             function e(u) { return $.ajax({ url: u }); }\n\
             function f() { return $.ajax({ url: '/api/items', ...extra }); }\n",
        ),
    ]);
    let names = |handler| {
        let mut from: Vec<_> = project
            .callers(handler)
            .iter()
            .map(|h| h.from_symbol.clone())
            .collect();
        from.sort_unstable();
        from
    };
    assert_eq!(names("list"), ["a", "c"]);
    assert_eq!(names("create"), ["b"]);
}

#[test]
fn jquery_http_forms_link_only_the_shapes_the_walker_reads() {
    let project = Project::new(&[
        (
            "server/app.js",
            "const express = require('express');\nconst app = express();\n\
             function list(req, res) {}\nfunction create(req, res) {}\n\
             function show(req, res) {}\nfunction update(req, res) {}\n\
             function remove(req, res) {}\n\
             app.get('/api/items', list);\napp.post('/api/items', create);\n\
             app.get('/api/items/:id', show);\napp.put('/api/items/:id', update);\n\
             app.delete('/api/items/:id', remove);\n",
        ),
        (
            "web/read.js",
            "function getAll() { return $.get('/api/items', render); }\n\
             function viaJQuery() { return jQuery.get('/api/items?page=2'); }\n\
             function absolute() { return $.get('http://localhost:3000/api/items'); }\n\
             function showOne(id) { return $.getJSON(`/api/items/${id}`); }\n",
        ),
        (
            "web/write.js",
            "function make() { return $.ajax({ url: '/api/items', method: 'POST' }); }\n\
             function change(id) { return $.ajax({ url: `/api/items/${id}`, method: 'put' }); }\n\
             function drop(id) { return $.ajax({ url: `/api/items/${id}`, type: 'DELETE' }); }\n",
        ),
        (
            // Valid jQuery 3.7.1 calls, or plain look-alikes, that must give no link.
            "web/unread.js",
            "function urlThenSettings() { return $.ajax('/api/items/9', { method: 'DELETE' }); }\n\
             function settingsGet() { return $.get({ url: '/api/items' }); }\n\
             function verbVariable(verb) { return $.ajax({ url: '/api/items', method: verb }); }\n\
             function variablePath(url) { return $.get(url); }\n\
             function elementGet() { return $('#row').get('/api/items'); }\n\
             function aliased() { const jq = $; return jq.get('/api/items'); }\n\
             function otherHost() { return $.get('https://example.com/api/items'); }\n\
             function fixedId() { return $.getJSON('/api/items/7'); }\n\
             function notAMethod() { return $.put('/api/items/1'); }\n",
        ),
    ]);
    let names = |handler| {
        let mut from: Vec<_> = project
            .callers(handler)
            .iter()
            .map(|h| h.from_symbol.clone())
            .collect();
        from.sort_unstable();
        from
    };
    assert_eq!(names("list"), ["absolute", "getAll", "viaJQuery"]);
    assert_eq!(names("create"), ["make"]);
    assert_eq!(names("show"), ["showOne"]);
    assert_eq!(names("update"), ["change"]);
    assert_eq!(names("remove"), ["drop"]);
}

#[test]
fn jaxrs_resources_declare_and_retrofit_interfaces_use() {
    let project = Project::new(&[
        (
            "server/OrderResource.java",
            "import jakarta.ws.rs.*;\n@Path(\"/api/orders\")\npublic class OrderResource {\n\
             \x20 @GET public String list() { return \"\"; }\n\
             \x20 @GET @Path(\"/{id}\") public String show(@PathParam(\"id\") long id) { return \"\"; }\n\
             \x20 @POST @DELETE public void both() {}\n}\n",
        ),
        (
            "client/OrderApi.java",
            "import retrofit2.http.*;\npublic interface OrderApi {\n\
             \x20 @GET(\"/api/orders\") Call<String> all();\n\
             \x20 @GET(\"/api/orders/{id}\") Call<String> one(@Path(\"id\") long id);\n\
             \x20 @GET(\"api/orders\") Call<String> relative();\n}\n",
        ),
    ]);
    assert_eq!(only(&project.callers("list")).from_symbol, "all");
    assert_eq!(only(&project.callers("show")).from_symbol, "one");
    assert!(project.callers("both").is_empty());
}

#[test]
fn kotlin_retrofit_functions_use_an_endpoint() {
    let project = Project::new(&[
        (
            "server/OrderController.kt",
            "import org.springframework.web.bind.annotation.*\n\
             @RestController\nclass OrderController {\n\
             \x20 @GetMapping(\"/api/orders\") fun list(): String = \"\"\n}\n",
        ),
        (
            "client/OrderApi.kt",
            "import retrofit2.http.GET\ninterface OrderApi {\n\
             \x20 @GET(\"/api/orders\") suspend fun all(): String\n\
             \x20 @GET(\"api/orders\") suspend fun relative(): String\n}\n",
        ),
    ]);
    assert_eq!(only(&project.callers("list")).from_symbol, "all");
}

#[test]
fn html_forms_use_an_endpoint() {
    let project = Project::new(&[
        (
            "server/app.py",
            "from flask import Flask\napp = Flask(__name__)\n\
             @app.post('/api/orders')\ndef create():\n    pass\n\
             @app.get('/api/search')\ndef search():\n    pass\n",
        ),
        (
            "web/index.html",
            "<html><body>\n<form id=\"order\" action=\"/api/orders\" method=\"POST\"></form>\n\
             <form id=\"find\" action=\"/api/search\"></form>\n\
             <form id=\"dialog\" action=\"/api/orders\" method=\"dialog\"></form>\n\
             <form id=\"other\" action=\"https://example.com/api/search\"></form>\n\
             </body></html>\n",
        ),
    ]);
    assert_eq!(only(&project.callers("create")).from_symbol, "order");
    assert_eq!(only(&project.callers("search")).from_symbol, "find");
}

#[test]
fn go_http_client_calls_to_this_machine_use_an_endpoint() {
    let project = Project::new(&[
        (
            "server/main.go",
            "package main\nimport \"net/http\"\nfunc health(w http.ResponseWriter, r *http.Request) {}\n\
             func serve(mux *http.ServeMux) { mux.HandleFunc(\"GET /api/health\", health) }\n",
        ),
        (
            "client/main.go",
            "package main\nimport \"net/http\"\n\
             func ping() { http.Get(\"http://localhost:8080/api/health\") }\n\
             func remote() { http.Get(\"https://example.com/api/health\") }\n\
             func relative() { http.Get(\"/api/health\") }\n",
        ),
    ]);
    assert_eq!(only(&project.callers("health")).from_symbol, "ping");
}

#[test]
fn python_test_clients_and_urlopen_use_an_endpoint() {
    let project = Project::new(&[
        (
            "app/api.py",
            "from flask import Flask\napp = Flask(__name__)\n\
             @app.get('/api/health')\ndef health():\n    pass\n",
        ),
        (
            "tests/test_api.py",
            "class T:\n    def test_client(self):\n        self.client.get('/api/health')\n\
             \x20   def test_other(self):\n        self.thing.get('/api/health')\n\
             def probe():\n    urlopen('http://localhost:5000/api/health')\n\
             def remote():\n    urlopen('https://example.com/api/health')\n",
        ),
    ]);
    let mut from: Vec<_> = project
        .callers("health")
        .iter()
        .map(|h| h.from_symbol.clone())
        .collect();
    from.sort_unstable();
    assert_eq!(from, ["probe", "test_client"]);
}

#[test]
fn wget_to_this_machine_uses_an_endpoint() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "scripts/smoke.sh",
            "#!/usr/bin/env bash\nlist() {\n  wget -qO- http://localhost:3000/api/orders\n}\n\
             other() {\n  wget -qO- https://example.com/api/orders\n  wget --post-data=a=1 http://localhost:3000/api/orders\n}\n",
        ),
    ]);
    assert_eq!(only(&project.callers("list_orders")).from_symbol, "list");
}

#[test]
fn csharp_refit_interface_methods_use_an_endpoint() {
    let project = Project::new(&[
        (
            "Server/OrdersController.cs",
            "using Microsoft.AspNetCore.Mvc;\n[Route(\"api/orders\")]\npublic class OrdersController : ControllerBase {\n\
             \x20 [HttpGet] public string List() => \"\";\n}\n",
        ),
        (
            "Client/IOrdersApi.cs",
            "using Refit;\npublic interface IOrdersApi {\n\
             \x20 [Get(\"/api/orders\")] Task<string> All();\n\
             \x20 [Get(\"api/orders\")] Task<string> Relative();\n}\n",
        ),
    ]);
    assert_eq!(only(&project.callers("List")).from_symbol, "All");
}

#[test]
fn lua_resty_http_requests_to_this_machine_use_an_endpoint() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "client.lua",
            "local http = require(\"resty.http\")\n\
             local function list()\n  local c = http.new()\n  return c:request_uri(\"http://localhost:3000/api/orders\")\nend\n\
             local function create()\n  local c = http.new()\n  return c:request_uri(\"http://localhost:3000/api/orders\", { method = \"POST\" })\nend\n\
             local function remote()\n  local c = http.new()\n  return c:request_uri(\"https://example.com/api/orders\")\nend\n",
        ),
    ]);
    assert_eq!(only(&project.callers("list_orders")).from_symbol, "list");
}

#[test]
fn crow_routes_are_declared() {
    let project = Project::new(&[
        (
            "server.cpp",
            "#include \"crow.h\"\nvoid list_orders() {}\nvoid create_order() {}\nvoid show_order() {}\n\
             void setup(crow::SimpleApp& app) {\n\
             \x20 CROW_ROUTE(app, \"/api/orders\")(list_orders);\n\
             \x20 CROW_ROUTE(app, \"/api/orders\").methods(crow::HTTPMethod::Post)(create_order);\n\
             \x20 CROW_ROUTE(app, \"/api/orders/<int>\")(show_order);\n\
             \x20 CROW_ROUTE(app, \"/api/anon\")([]() { return 1; });\n}\n",
        ),
        (
            "web/app.js",
            "function a() { return fetch('/api/orders'); }\n\
             function b() { return fetch('/api/orders', { method: 'POST' }); }\n\
             function c(id) { return fetch(`/api/orders/${id}`); }\n",
        ),
    ]);
    assert_eq!(only(&project.callers("list_orders")).from_symbol, "a");
    assert_eq!(only(&project.callers("create_order")).from_symbol, "b");
    assert_eq!(only(&project.callers("show_order")).from_symbol, "c");
}

#[test]
fn godot_http_requests_to_this_machine_use_an_endpoint() {
    let project = Project::new(&[
        ("server/api.rs", AXUM),
        (
            "game/scores.gd",
            concat!(
                "extends Node\n\n",
                "const ORDERS := \"http://localhost:3000/api/orders\"\n",
                "var http: HTTPRequest\n\n",
                "func listed():\n",
                "    http.request(\"http://localhost:3000/api/orders\")\n\n",
                "func held():\n",
                "    var probe := HTTPRequest.new()\n",
                "    probe.request(ORDERS, [], HTTPClient.METHOD_GET)\n\n",
                "func other(path):\n",
                "    http.request(ORDERS, [], HTTPClient.METHOD_POST)\n",
                "    http.request(\"https://example.com/api/orders\")\n",
                "    http.request(\"http://localhost:3000/\" + path)\n",
            ),
        ),
    ]);
    let mut from: Vec<_> = project
        .callers("list_orders")
        .iter()
        .map(|h| {
            assert_eq!(h.resolution, Resolution::Resolved, "{h:?}");
            h.from_symbol.clone()
        })
        .collect();
    from.sort_unstable();
    // A literal URL and one held in a constant; a POST, another host and a
    // computed URL match no GET route.
    assert_eq!(from, ["held", "listed"]);
}
