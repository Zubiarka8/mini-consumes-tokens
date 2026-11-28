//! Exports Next.js may load by file convention.
//!
//! Next.js reads some files by name, and nothing in the source names the
//! exports it loads from them, so `find_dead_code` would report them as
//! unreferenced:
//!
//! - **App Router** (13+): the files of an `app` directory (`<root>/app/` or
//!   `<root>/src/app/`). The default export of a `page`, `layout`,
//!   `template`, `loading`, `error`, `global-error`, `not-found` or `default`
//!   file is rendered, a `route` file's `GET`, `HEAD`, `POST`, `PUT`,
//!   `PATCH`, `DELETE` and `OPTIONS` exports handle requests, and
//!   `generateStaticParams`, `generateMetadata` and `generateViewport` are
//!   called at build or request time.
//! - **Pages Router** (9+, when `getStaticProps`, `getStaticPaths` and
//!   `getServerSideProps` arrived): every file of a `pages` directory
//!   (`<root>/pages/` or `<root>/src/pages/`) is a route. Its default export
//!   is the page, or the request handler under `pages/api/`, and a page's
//!   data functions are those three. `_app` (with `reportWebVitals`),
//!   `_document` and `_error` at the top of `pages` are loaded too.
//! - **Root files**: `middleware` (12+; its `middleware` or default export),
//!   `proxy` (16+, which renamed middleware; its `proxy` or default export)
//!   and `instrumentation` (15+; `register` and `onRequestError`), at the
//!   root or in `src/`.
//!
//! What this module records is **a possibility, never a fact**: a project
//! can use one router only, or a `next.config` that changes what is
//! served, and the framework version is a property of the project, not of
//! the file. So the hint is attached only to an exported declaration with a
//! convention name in a convention file, and it carries the requirement that
//! `<root>/package.json` declare `next` at the convention's major; the index
//! evaluates that when the hint is shown. The root is always the path prefix
//! before `app/` or `pages/` (or `src/…`), never a guess about an enclosing
//! project.
//!
//! Deliberately unmarked, so a hint never over-claims: files in a private
//! folder (`_name`) or with a private name under `pages`, metadata files
//! (`icon`, `sitemap`, `opengraph-image`), `.mjs`/`.cjs` files, re-exports
//! (`export { GET }`), a `pages` directory inside an `app` one, custom
//! `pageExtensions`, and a page's `getInitialProps` (a property, not an
//! export).

use mct_core::{EntryPointHint, PackageRequirement, SymbolKind, SymbolRecord};
use tree_sitter::Node;

const FRAMEWORK: &str = "next.js";
const PACKAGE: &str = "next";
const EXTENSIONS: &[&str] = &["js", "jsx", "ts", "tsx"];
const ROUTE_HANDLERS: &[&str] = &["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
/// The data functions of a Pages Router page.
const PAGE_DATA: &[&str] = &["getStaticProps", "getStaticPaths", "getServerSideProps"];

/// A file Next.js reads by name, and what it reads from it.
#[derive(Debug)]
struct Convention<'a> {
    /// The application root: `apps/web/` for `apps/web/src/app/page.tsx`.
    root: String,
    file: &'a str,
    rule: &'static str,
    /// The first `next` major that reads the file.
    min_major: u32,
    /// Whether the default export is read.
    default: bool,
    /// The named exports read.
    named: &'static [&'static str],
    /// Where the file is, for the evidence (`" under app/"`).
    place: &'static str,
    /// What the hint depends on, for the evidence.
    depends: &'static str,
}

/// The folders, file name and stem of `path`, when its extension is one
/// Next.js reads.
fn split(path: &str) -> Option<(Vec<&str>, &str, &str)> {
    let mut folders: Vec<&str> = path.split('/').collect();
    let file = folders.pop()?;
    let (stem, extension) = file.rsplit_once('.')?;
    EXTENSIONS
        .contains(&extension)
        .then_some((folders, file, stem))
}

/// The root of a directory at `folders[at]`: the prefix before it, or
/// before its `src` parent.
fn root_before(folders: &[&str], at: usize) -> String {
    let len = if at > 0 && folders[at - 1] == "src" {
        at - 1
    } else {
        at
    };
    folders[..len]
        .iter()
        .map(|segment| format!("{segment}/"))
        .collect()
}

fn convention(path: &str) -> Option<Convention<'_>> {
    let (folders, file, stem) = split(path)?;
    app_router(&folders, file, stem)
        .or_else(|| pages_router(&folders, file, stem))
        .or_else(|| root_file(&folders, file, stem))
}

fn app_router<'a>(folders: &[&str], file: &'a str, stem: &str) -> Option<Convention<'a>> {
    let app = folders.iter().position(|segment| *segment == "app")?;
    if folders[app + 1..].iter().any(|s| s.starts_with('_')) {
        return None;
    }
    let named = app_exports(stem)?;
    Some(Convention {
        root: root_before(folders, app),
        file,
        rule: "app-router-file-convention",
        // The release that introduced the App Router.
        min_major: 13,
        default: stem != "route",
        named,
        place: " under app/",
        depends: "the project using the App Router for that directory",
    })
}

/// The named exports an App Router file `stem` is read for, besides its
/// default export (`None` when `stem` is no convention file).
fn app_exports(stem: &str) -> Option<&'static [&'static str]> {
    match stem {
        "page" | "layout" => Some(&[
            "generateStaticParams",
            "generateMetadata",
            "generateViewport",
        ]),
        "route" => Some(&[
            "GET",
            "HEAD",
            "POST",
            "PUT",
            "PATCH",
            "DELETE",
            "OPTIONS",
            "generateStaticParams",
        ]),
        "template" | "loading" | "error" | "global-error" | "not-found" | "default" => Some(&[]),
        _ => None,
    }
}

fn pages_router<'a>(folders: &[&str], file: &'a str, stem: &str) -> Option<Convention<'a>> {
    let pages = folders.iter().position(|segment| *segment == "pages")?;
    let inside = &folders[pages + 1..];
    if folders[..pages].contains(&"app") || inside.iter().any(|s| s.starts_with('_')) {
        return None;
    }
    let named: &'static [&'static str] = match stem {
        "_app" if inside.is_empty() => &["reportWebVitals"],
        "_document" | "_error" if inside.is_empty() => &[],
        _ if stem.starts_with('_') => return None,
        _ if inside.first() == Some(&"api") => &[],
        _ => PAGE_DATA,
    };
    Some(Convention {
        root: root_before(folders, pages),
        file,
        rule: "pages-router-file-convention",
        min_major: 9,
        default: true,
        named,
        place: " under pages/",
        depends: "the project using the Pages Router for that directory",
    })
}

fn root_file<'a>(folders: &[&str], file: &'a str, stem: &str) -> Option<Convention<'a>> {
    let (rule, min_major, default, named, depends): (_, _, _, &'static [&'static str], _) =
        match stem {
            "middleware" => (
                "middleware-file-convention",
                12,
                true,
                &["middleware"],
                "Next.js running the file as middleware",
            ),
            "proxy" => (
                "proxy-file-convention",
                16,
                true,
                &["proxy"],
                "Next.js running the file as its proxy",
            ),
            "instrumentation" => (
                "instrumentation-file-convention",
                15,
                false,
                &["register", "onRequestError"],
                "Next.js loading the file for instrumentation",
            ),
            _ => return None,
        };
    Some(Convention {
        root: root_before(folders, folders.len()),
        file,
        rule,
        min_major,
        default,
        named,
        place: "",
        depends,
    })
}

/// The hints for the exported declarations of `root` (a `program`) that
/// Next.js may load from `path`, against the `symbols` parsed from it.
pub(crate) fn hints(
    path: &str,
    root: Node,
    source: &str,
    symbols: &[SymbolRecord],
) -> Vec<EntryPointHint> {
    let Some(convention) = convention(path) else {
        return Vec::new();
    };
    let Convention { file, place, .. } = convention;
    let mut out = Vec::new();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let Some(declaration) = statement.child_by_field_name("declaration") else {
            continue;
        };
        let is_default = has_default_keyword(statement);
        for name in declared_names(declaration, source) {
            let export = if is_default { "default" } else { name.0 };
            let read = if is_default {
                convention.default
            } else {
                convention.named.contains(&export)
            };
            if !read {
                continue;
            }
            // A default export may be a class (`class MyDocument extends
            // Document`); a named one is always a function.
            let Some(symbol) = symbols.iter().find(|s| {
                s.parent.is_none()
                    && (s.kind == SymbolKind::Function
                        || (is_default && s.kind == SymbolKind::Class))
                    && s.name == name.0
                    && s.location.line == name.1
            }) else {
                continue;
            };
            let evidence = if is_default {
                format!("default export of {file}{place}")
            } else if ROUTE_HANDLERS.contains(&export) {
                format!("{export} route handler exported from {file}{place}")
            } else {
                format!("{export} exported from {file}{place}")
            };
            out.push(EntryPointHint {
                symbol: symbol.id,
                framework: FRAMEWORK.to_string(),
                rule: convention.rule.to_string(),
                evidence: format!("{evidence}; depends on {}", convention.depends),
                requires: Some(PackageRequirement {
                    manifest_path: format!("{}package.json", convention.root),
                    package: PACKAGE.to_string(),
                    min_major: convention.min_major,
                }),
            });
        }
    }
    out
}

fn has_default_keyword(statement: Node) -> bool {
    let mut cursor = statement.walk();
    let found = statement
        .children(&mut cursor)
        .any(|child| child.kind() == "default");
    found
}

/// `(name, 1-based line)` of each function or class a declaration
/// declares: a function or class declaration, or a `const` bound to an
/// arrow or function expression.
fn declared_names<'s>(declaration: Node, source: &'s str) -> Vec<(&'s str, u32)> {
    let name_of = |node: Node| {
        source
            .get(node.byte_range())
            .map(|name| (name, node.start_position().row as u32 + 1))
    };
    match declaration.kind() {
        "function_declaration" | "generator_function_declaration" | "class_declaration" => {
            declaration
                .child_by_field_name("name")
                .and_then(name_of)
                .into_iter()
                .collect()
        }
        "lexical_declaration" | "variable_declaration" => {
            let mut cursor = declaration.walk();
            let names = declaration
                .named_children(&mut cursor)
                .filter(|d| d.kind() == "variable_declarator")
                .filter(|d| {
                    d.child_by_field_name("value").is_some_and(|v| {
                        matches!(v.kind(), "arrow_function" | "function_expression")
                    })
                })
                .filter_map(|d| d.child_by_field_name("name"))
                .filter(|n| n.kind() == "identifier")
                .filter_map(name_of)
                .collect();
            names
        }
        _ => Vec::new(),
    }
}
