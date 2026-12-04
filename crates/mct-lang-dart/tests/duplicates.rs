//! Duplicate analysis over Dart through the real index: the real
//! `DartParser` symbols and `DartTokenSource` tokens in the shared
//! `mct-index` engine.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use mct_core::{LanguageRegistry, TokenSourceRegistry};
use mct_index::{find_duplicate_groups, DuplicateOptions, DuplicateReport, ExcludeSet, Index};
use mct_lang_dart::{DartParser, DartTokenSource};

struct Project {
    root: PathBuf,
    index: Index,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "mct-dart-duplicates-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for (path, contents) in files {
            fs::write(root.join(path), contents).unwrap();
        }
        let mut registry = LanguageRegistry::new();
        registry.register(Arc::new(DartParser));
        let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
        index.reindex(&registry, false).unwrap();
        Self { root, index }
    }

    fn report(&self) -> DuplicateReport {
        let mut sources = TokenSourceRegistry::new();
        sources.register(Arc::new(DartTokenSource));
        find_duplicate_groups(
            &self.index,
            &sources,
            DuplicateOptions {
                min_lines: 4,
                min_tokens: 20,
                ..DuplicateOptions::default()
            },
        )
        .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn total(name: &str, factor: &str) -> String {
    format!(
        "double {name}(List<Item> items) {{\n  var sum = 0.0;\n  for (final item in items) {{\n    sum += item.price * {factor};\n  }}\n  return sum;\n}}\n"
    )
}

fn members(report: &DuplicateReport) -> Vec<Vec<(String, String)>> {
    report
        .groups
        .iter()
        .map(|group| {
            let mut members: Vec<_> = group
                .members
                .iter()
                .map(|m| (m.path.clone(), m.symbol_name.clone()))
                .collect();
            members.sort();
            members
        })
        .collect()
}

#[test]
fn dart_is_a_supported_language() {
    let project = Project::new(&[("a.dart", &total("a", "2"))]);
    assert_eq!(project.report().supported_languages, vec!["dart"]);
}

#[test]
fn the_same_method_body_in_two_files_is_one_group() {
    let project = Project::new(&[
        ("a.dart", &total("order_total", "2")),
        ("b.dart", &total("cart_total", "3")),
    ]);
    assert_eq!(
        members(&project.report()),
        [[
            ("a.dart".to_string(), "order_total".to_string()),
            ("b.dart".to_string(), "cart_total".to_string()),
        ]]
    );
}

#[test]
fn different_bodies_form_no_group() {
    let project = Project::new(&[
        ("a.dart", &total("order_total", "2")),
        (
            "b.dart",
            "int greet(String name) {\n  final message = 'hi ' + name;\n  print(message);\n  return message.length;\n}\n",
        ),
    ]);
    assert!(project.report().groups.is_empty());
}
