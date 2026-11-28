//! The "possible entry point" hint for exports Astro loads by file
//! convention (`src/astro.rs`), and the client scripts of a `.astro` page.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile};
use mct_lang_js_ts::JsTsParser;

fn parse(path: &str, src: &str) -> ParsedFile {
    JsTsParser
        .parse(&SourceFile {
            relative_path: path.to_string(),
            contents: src.to_string(),
        })
        .expect("valid source should parse")
}

/// `(symbol, rule, min_major, manifest)` of every Astro hint, in order.
fn astro_hints(path: &str, src: &str) -> Vec<(String, String, u32, String)> {
    let parsed = parse(path, src);
    parsed
        .entry_points
        .iter()
        .filter(|hint| hint.framework == "astro")
        .map(|hint| {
            let symbol = parsed.symbols.iter().find(|s| s.id == hint.symbol).unwrap();
            let requires = hint.requires.as_ref().unwrap();
            assert_eq!(requires.package, "astro");
            assert!(hint.evidence.contains("srcDir"), "{}", hint.evidence);
            (
                symbol.name.clone(),
                hint.rule.clone(),
                requires.min_major,
                requires.manifest_path.clone(),
            )
        })
        .collect()
}

fn row(name: &str, rule: &str, major: u32, manifest: &str) -> (String, String, u32, String) {
    (
        name.to_string(),
        rule.to_string(),
        major,
        manifest.to_string(),
    )
}

#[test]
fn a_page_s_get_static_paths_is_a_possible_entry_point() {
    let page = "---\nexport async function getStaticPaths() {\n  return [];\n}\n\
                export function helper() {}\nconst { slug } = Astro.params;\n---\n<h1>{slug}</h1>\n";
    assert_eq!(
        astro_hints("src/pages/blog/[slug].astro", page),
        [row(
            "getStaticPaths",
            "astro-page-convention",
            1,
            "package.json"
        )]
    );
    // The same component outside `src/pages/` is no route.
    assert!(astro_hints("src/components/Post.astro", page).is_empty());
    assert!(astro_hints("src/pages/_draft.astro", page).is_empty());
}

#[test]
fn endpoint_handlers_and_middleware_are_possible_entry_points() {
    let endpoint = "export const GET = async () => new Response('ok');\n\
                    export async function POST({ request }) { return new Response(); }\n\
                    export function get() {}\nfunction DELETE() {}\n";
    assert_eq!(
        astro_hints("apps/site/src/pages/api/feed.ts", endpoint),
        [
            row(
                "GET",
                "astro-endpoint-convention",
                3,
                "apps/site/package.json"
            ),
            row(
                "POST",
                "astro-endpoint-convention",
                3,
                "apps/site/package.json"
            ),
        ],
        "a lowercase handler and an unexported one are left alone"
    );
    let middleware = "export const onRequest = async (context, next) => next();\n";
    for path in ["src/middleware.ts", "src/middleware/index.js"] {
        assert_eq!(
            astro_hints(path, middleware),
            [row(
                "onRequest",
                "astro-middleware-convention",
                3,
                "package.json"
            )],
            "{path}"
        );
    }
    assert!(astro_hints("src/middleware/auth.ts", middleware).is_empty());
}

#[test]
fn a_client_script_is_parsed_at_the_file_s_lines() {
    let page = "---\nimport Layout from '../layouts/Layout.astro';\n---\n<Layout>\n  <button id=\"go\">Go</button>\n</Layout>\n\
                <script>\n  import { track } from '../lib/track';\n  function onClick() { track('go'); }\n  \
                document.getElementById('go')?.addEventListener('click', onClick);\n</script>\n\
                <script type=\"application/ld+json\">{ \"@type\": \"WebPage\" }</script>\n";
    let parsed = parse("src/pages/index.astro", page);
    let on_click = parsed.symbols.iter().find(|s| s.name == "onClick").unwrap();
    assert_eq!(on_click.location.line, 9);
    assert!(parsed
        .relations
        .iter()
        .any(|r| r.kind == RelationKind::Imports && r.location.line == 8));
    assert!(parsed
        .relations
        .iter()
        .any(|r| r.kind == RelationKind::Calls && r.to_name == "track" && r.from == on_click.id));
    // The JSON-LD script is data.
    assert!(!parsed.symbols.iter().any(|s| s.location.line == 12));
}
