//! Astro components (`.astro`): a frontmatter of TypeScript between two
//! `---` fence lines, then an HTML-like template.
//!
//! The frontmatter is parsed by the TypeScript grammar over the file with
//! every other byte blanked ([`frontmatter_only`]), so its symbols, imports
//! and calls keep the file's own lines and columns. The template is not
//! parsed: [`template_components`] scans it for component tags, a name
//! starting with an uppercase letter (`<Card>`) or a member name
//! (`<UI.Card>`), which the parser records as `Renders` relations from the
//! file's module symbol. Lowercase tags are HTML elements. `<script>` and
//! `<style>` bodies and HTML comments are skipped; a tag inside a `{…}`
//! expression is a render too (`{items.map((i) => <Item />)}`).

use mct_core::Location;

use crate::template;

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

/// `contents` with everything but the frontmatter body blanked, keeping
/// every line break: the TypeScript a `.astro` file declares.
pub(crate) fn frontmatter_only(contents: &str) -> String {
    let keep: Vec<_> = frontmatter(contents)
        .map(|(start, end)| start..end)
        .into_iter()
        .collect();
    mct_tree_sitter::mask(contents, &keep)
}

/// Each component tag of the template, in order: its name and where it is.
pub(crate) fn template_components(contents: &str) -> Vec<(String, Location)> {
    let start = frontmatter(contents).map_or(0, |(_, end)| {
        // Past the closing fence line.
        contents[end..]
            .find('\n')
            .map_or(contents.len(), |n| end + n + 1)
    });
    template::component_tags(contents, start, template::pascal_or_member)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "---\nimport Card from './Card.astro';\nconst title = 'Hi';\n---\n\
<!-- <Hidden /> -->\n<Layout title={title}>\n  <h1>{title}</h1>\n  <UI.Button />\n\
  {items.map((i) => <Card item={i} />)}\n</Layout>\n<script>const x = <Nope />;</script>\n";

    #[test]
    fn the_frontmatter_keeps_its_lines_and_the_rest_is_blank() {
        let masked = frontmatter_only(PAGE);
        assert_eq!(masked.len(), PAGE.len());
        let lines: Vec<&str> = masked.lines().collect();
        assert_eq!(lines[0].trim(), "");
        assert_eq!(lines[1], "import Card from './Card.astro';");
        assert_eq!(lines[3].trim(), "");
        assert!(!masked.contains("Layout"));
        // No frontmatter: nothing is TypeScript.
        assert_eq!(frontmatter_only("<p>hi</p>\n").trim(), "");
        // An unclosed fence is not a frontmatter.
        assert_eq!(frontmatter_only("---\nconst a = 1;\n").trim(), "");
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
}
