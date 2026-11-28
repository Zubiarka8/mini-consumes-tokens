#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, SymbolKind};

use super::*;
use crate::JsTsParser;

fn parse(relative_path: &str, src: &str) -> ParsedFile {
    mct_corpus::parse_source(&JsTsParser, relative_path, "JS/TS", src)
}

/// `(from, to_name, path, language, line)` of each import pinned to a
/// language other than the file's own.
fn resource_imports(parsed: &ParsedFile) -> Vec<(String, String, String, String, u32)> {
    parsed
        .relation_targets
        .iter()
        .filter(|t| t.language.is_some())
        .map(|t| {
            let relation = &parsed.relations[t.relation];
            assert_eq!(relation.kind, RelationKind::Imports);
            assert_eq!(t.kind, Some(SymbolKind::Module));
            let from = parsed
                .symbols
                .iter()
                .find(|s| s.id == relation.from)
                .unwrap();
            (
                from.name.clone(),
                relation.to_name.clone(),
                t.path.clone().unwrap(),
                t.language.clone().unwrap(),
                relation.location.line,
            )
        })
        .collect()
}

fn row(
    from: &str,
    to: &str,
    path: &str,
    language: &str,
    line: u32,
) -> (String, String, String, String, u32) {
    (
        from.to_string(),
        to.to_string(),
        path.to_string(),
        language.to_string(),
        line,
    )
}

const HERO: &str = "import { Component } from '@angular/core';\n\
@Component({\n\
  selector: 'app-hero',\n\
  templateUrl: './hero.component.html',\n\
  styleUrls: ['./hero.component.css', '../shared/theme.css', './hero.component.scss'],\n\
})\n\
export class HeroComponent {}\n";

#[test]
fn a_component_imports_its_template_and_stylesheets() {
    let parsed = parse("src/app/hero/hero.component.ts", HERO);
    assert_eq!(
        resource_imports(&parsed),
        [
            row(
                "HeroComponent",
                "hero.component",
                "src/app/hero/hero.component.html",
                "html",
                4
            ),
            row(
                "HeroComponent",
                "hero.component",
                "src/app/hero/hero.component.css",
                "css",
                5
            ),
            row(
                "HeroComponent",
                "theme",
                "src/app/shared/theme.css",
                "css",
                5
            ),
        ],
        "a Sass sheet has no parser, so no relation"
    );
}

#[test]
fn a_single_style_url_and_a_bare_relative_url_are_read() {
    let parsed = parse(
        "src/app/app.component.ts",
        "import { Component as Ng } from '@angular/core';\n\
         @Ng({ templateUrl: 'app.component.html', styleUrl: './app.component.css' })\n\
         class AppComponent {}\n",
    );
    assert_eq!(
        resource_imports(&parsed),
        [
            row(
                "AppComponent",
                "app.component",
                "src/app/app.component.html",
                "html",
                2
            ),
            row(
                "AppComponent",
                "app.component",
                "src/app/app.component.css",
                "css",
                2
            ),
        ]
    );
}

#[test]
fn a_component_decorator_from_elsewhere_loads_nothing() {
    for src in [
        // Not Angular's `Component`.
        "import { Component } from './my-decorators';\n\
         @Component({ templateUrl: './x.html' })\nclass X {}\n",
        // Not imported at all.
        "@Component({ templateUrl: './x.html' })\nclass X {}\n",
        // A computed URL.
        "import { Component } from '@angular/core';\n\
         const base = './x';\n\
         @Component({ templateUrl: `${base}.html` })\nclass X {}\n",
    ] {
        assert!(
            resource_imports(&parse("src/x.ts", src)).is_empty(),
            "{src}"
        );
    }
}

#[test]
fn only_parsed_file_types_are_linked() {
    assert_eq!(
        linked_module("src/a/b.component.html"),
        Some(("b.component".to_string(), "html"))
    );
    assert_eq!(linked_module("src/a/b.css"), Some(("b".to_string(), "css")));
    assert_eq!(linked_module("src/a/b.scss"), None);
    assert_eq!(linked_module("src/a/b"), None);
}
