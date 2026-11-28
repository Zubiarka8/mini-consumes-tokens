//! Astro components (`.astro`): a frontmatter of TypeScript between two
//! `---` fence lines, then an HTML-like template.
//!
//! The frontmatter and the template's `<script>` bodies (client scripts,
//! which Astro processes as TypeScript) are parsed by the TypeScript grammar
//! over the file with every other byte blanked ([`code_only`]), so their
//! symbols, imports and calls keep the file's own lines and columns. A
//! `<script type="…">` other than a JavaScript one (`application/ld+json`,
//! `text/partytown` is kept) holds data, not code, and stays blank. The
//! template is not
//! parsed: [`template_components`] scans it for component tags, a name
//! starting with an uppercase letter (`<Card>`) or a member name
//! (`<UI.Card>`), which the parser records as `Renders` relations from the
//! file's module symbol. Lowercase tags are HTML elements. `<script>` and
//! `<style>` bodies and HTML comments are skipped; a tag inside a `{…}`
//! expression is a render too (`{items.map((i) => <Item />)}`).
//!
//! Astro loads some exports by file convention, so [`hints`] marks them as
//! possible entry points (ADR-027) when `<root>/package.json` declares
//! `astro`:
//!
//! - `getStaticPaths` of a page or endpoint under `src/pages/` (1+);
//! - the `GET`, `POST`, `PUT`, `PATCH`, `DELETE` and `ALL` handlers of a
//!   `.js`/`.ts` endpoint under `src/pages/` (3+, which made them
//!   uppercase);
//! - `onRequest` of `src/middleware.{js,ts}` or `src/middleware/index.{js,ts}`
//!   (3+).
//!
//! A file or folder whose name starts with `_` under `src/pages/` is no
//! route, so it gets no hint. A project that moves `srcDir` gets none either.

use mct_core::{EntryPointHint, Location, PackageRequirement, SymbolRecord};
use tree_sitter::Node;

use crate::template;

const FRAMEWORK: &str = "astro";
const PACKAGE: &str = "astro";
/// The request handlers of an endpoint, Astro 3+.
const ENDPOINT_HANDLERS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "ALL"];
/// The `type`s of a `<script>` that holds JavaScript.
const SCRIPT_TYPES: &[&str] = &[
    "module",
    "text/javascript",
    "application/javascript",
    "text/partytown",
];

/// The byte range of the frontmatter's body: from the line after an
/// opening `---` that is the file's first non-blank line, to the start of
/// the next `---` line. `None` when the file has no closed frontmatter.
fn frontmatter(contents: &str) -> Option<(usize, usize)> {
    let mut offset = 0;
    let mut body_start = None;
    for line in contents.split_inclusive('\n') {
        let fence = line.trim_end() == "---";
        match body_start {
            None if fence => body_start = Some(offset + line.len()),
            None if !line.trim().is_empty() => return None,
            Some(start) if fence => return Some((start, offset)),
            _ => {}
        }
        offset += line.len();
    }
    None
}

/// Where the template starts: past the frontmatter's closing fence line,
/// or the file's start without a frontmatter.
fn template_start(contents: &str) -> usize {
    frontmatter(contents).map_or(0, |(_, end)| {
        contents[end..]
            .find('\n')
            .map_or(contents.len(), |n| end + n + 1)
    })
}

/// `contents` with everything but the frontmatter body and the template's
/// JavaScript `<script>` bodies blanked, keeping every line break: the
/// TypeScript a `.astro` file declares.
pub(crate) fn code_only(contents: &str) -> String {
    let start = template_start(contents);
    let mut keep: Vec<_> = frontmatter(contents)
        .map(|(start, end)| start..end)
        .into_iter()
        .collect();
    keep.extend(
        template::scripts(&contents[start..])
            .into_iter()
            .filter(|script| {
                script
                    .kind
                    .is_none_or(|kind| SCRIPT_TYPES.iter().any(|t| kind.eq_ignore_ascii_case(t)))
            })
            .map(|script| script.body.start + start..script.body.end + start),
    );
    mct_tree_sitter::mask(contents, &keep)
}

/// Each component tag of the template, in order: its name and where it is.
pub(crate) fn template_components(contents: &str) -> Vec<(String, Location)> {
    template::component_tags(
        contents,
        template_start(contents),
        template::pascal_or_member,
    )
}

/// The Astro convention `path` follows: its rule, the first `astro` major
/// that reads it, the exports read, the project root and where it is.
fn convention(path: &str) -> Option<(&'static str, u32, &'static [&'static str], String)> {
    let (folders, file) = path.rsplit_once('/').map_or(("", path), |(f, n)| (f, n));
    let (stem, extension) = file.rsplit_once('.')?;
    let folders: Vec<&str> = folders.split('/').filter(|s| !s.is_empty()).collect();
    let script = matches!(extension, "js" | "ts");
    if let Some(src) = folders.windows(2).position(|pair| pair == ["src", "pages"]) {
        let inside = &folders[src + 2..];
        if stem.starts_with('_') || inside.iter().any(|f| f.starts_with('_')) {
            return None;
        }
        let root = root_of(&folders[..src]);
        return match extension {
            "astro" => Some(("astro-page-convention", 1, &["getStaticPaths"], root)),
            _ if script => Some((
                "astro-endpoint-convention",
                3,
                &[
                    "GET",
                    "POST",
                    "PUT",
                    "PATCH",
                    "DELETE",
                    "ALL",
                    "getStaticPaths",
                ],
                root,
            )),
            _ => None,
        };
    }
    let middleware = match folders.as_slice() {
        [.., "src"] => stem == "middleware",
        [.., "src", "middleware"] => stem == "index",
        _ => false,
    };
    if !(script && middleware) {
        return None;
    }
    let src = folders.iter().rposition(|f| *f == "src")?;
    Some((
        "astro-middleware-convention",
        3,
        &["onRequest"],
        root_of(&folders[..src]),
    ))
}

fn root_of(folders: &[&str]) -> String {
    folders.iter().map(|f| format!("{f}/")).collect()
}

/// The hints for the exports of `root` (a `program`) that Astro may load
/// from `path`, against the `symbols` parsed from it.
pub(crate) fn hints(
    path: &str,
    root: Node,
    source: &str,
    symbols: &[SymbolRecord],
) -> Vec<EntryPointHint> {
    let Some((rule, min_major, named, project)) = convention(path) else {
        return Vec::new();
    };
    let file = path.rsplit('/').next().unwrap_or(path);
    crate::convention_exports::exports(root, source)
        .into_iter()
        .filter(|export| !export.default && named.contains(&export.name))
        .filter_map(|export| {
            let symbol = export.symbol(symbols)?;
            let name = export.name;
            // `getStaticPaths` came with Astro 1; the uppercase handlers
            // and `onRequest` with Astro 3.
            let min_major = if name == "getStaticPaths" {
                1
            } else {
                min_major
            };
            let what = if ENDPOINT_HANDLERS.contains(&name) {
                format!("{name} endpoint handler exported from {file} under src/pages/")
            } else if name == "onRequest" {
                format!("onRequest exported from the {file} middleware")
            } else {
                format!("{name} exported from {file} under src/pages/")
            };
            Some(EntryPointHint {
                symbol: symbol.id,
                framework: FRAMEWORK.to_string(),
                rule: rule.to_string(),
                evidence: format!("{what}; depends on the project keeping Astro's default srcDir"),
                requires: Some(PackageRequirement {
                    manifest_path: format!("{project}package.json"),
                    package: PACKAGE.to_string(),
                    min_major,
                }),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "---\nimport Card from './Card.astro';\nconst title = 'Hi';\n---\n\
<!-- <Hidden /> -->\n<Layout title={title}>\n  <h1>{title}</h1>\n  <UI.Button />\n\
  {items.map((i) => <Card item={i} />)}\n</Layout>\n<script>const x = <Nope />;</script>\n";

    #[test]
    fn the_frontmatter_keeps_its_lines_and_the_rest_is_blank() {
        let masked = code_only(PAGE);
        assert_eq!(masked.len(), PAGE.len());
        let lines: Vec<&str> = masked.lines().collect();
        assert_eq!(lines[0].trim(), "");
        assert_eq!(lines[1], "import Card from './Card.astro';");
        assert_eq!(lines[3].trim(), "");
        assert!(!masked.contains("Layout"));
        // The client script is code too.
        assert!(masked.contains("const x = <Nope />;"));
        // No frontmatter: nothing is TypeScript.
        assert_eq!(code_only("<p>hi</p>\n").trim(), "");
        // An unclosed fence is not a frontmatter.
        assert_eq!(code_only("---\nconst a = 1;\n").trim(), "");
    }

    #[test]
    fn component_tags_are_found_with_their_place() {
        let tags: Vec<(String, u32, u32)> = template_components(PAGE)
            .into_iter()
            .map(|(name, loc)| (name, loc.line, loc.column))
            .collect();
        assert_eq!(
            tags,
            [
                ("Layout".to_string(), 6, 2),
                ("UI.Button".to_string(), 8, 4),
                // The `\` continuation drops the line's indent.
                ("Card".to_string(), 9, 20),
            ]
        );
    }

    #[test]
    fn a_data_script_stays_blank_and_a_module_script_is_code() {
        let page = "<p>hi</p>\n<script type=\"application/ld+json\">{\"a\": 1}</script>\n\
<script type=\"module\">import { go } from './go';\ngo();</script>\n";
        let masked = code_only(page);
        assert!(!masked.contains("\"a\""));
        assert!(masked.contains("import { go } from './go';"));
        assert_eq!(masked.lines().count(), page.lines().count());
    }

    #[test]
    fn conventions_are_read_from_the_path() {
        let rule = |path| convention(path).map(|(rule, major, _, root)| (rule, major, root));
        assert_eq!(
            rule("src/pages/blog/[slug].astro"),
            Some(("astro-page-convention", 1, String::new()))
        );
        assert_eq!(
            rule("apps/site/src/pages/api/feed.ts"),
            Some(("astro-endpoint-convention", 3, "apps/site/".to_string()))
        );
        assert_eq!(
            rule("src/middleware.ts"),
            Some(("astro-middleware-convention", 3, String::new()))
        );
        assert_eq!(
            rule("web/src/middleware/index.js"),
            Some(("astro-middleware-convention", 3, "web/".to_string()))
        );
        for none in [
            "src/pages/_draft.astro",
            "src/pages/_parts/card.astro",
            "src/pages/notes.md",
            "src/components/Card.astro",
            "src/middleware/auth.ts",
            "middleware.ts",
        ] {
            assert_eq!(rule(none), None, "{none}");
        }
    }
}
