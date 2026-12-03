//! Literals worth an exact-text search: each run of an element's
//! own text and each UI text attribute (`Text`, `Content`, `ToolTip`,
//! `AutomationProperties.Name`, …). Names, bindings (`{Binding …}`) and
//! resources are not text.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_xaml::XamlParser;

const SOURCE: &str = r#"<Window x:Class="App.MainWindow"
        xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="Order history and returns">
  <StackPanel x:Name="Root">
    <TextBlock Text="No orders were found for this account" />
    <Button x:Name="SaveButton" Content="{Binding SaveLabel}" ToolTip="Save the current order &amp; close"
            AutomationProperties.Name="Save order button" />
    <TextBlock>Returns are accepted within thirty days</TextBlock>
  </StackPanel>
</Window>
"#;

#[test]
fn visible_text_is_literals() {
    let parsed = mct_corpus::parse_source(&XamlParser, "src/MainWindow.xaml", "XAML", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("Order history and returns", 4),
            ("No orders were found for this account", 6),
            ("Save the current order & close", 7),
            ("Save order button", 8),
            ("Returns are accepted within thirty days", 9),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_text() {
    let root = std::env::temp_dir().join(format!("mct-xaml-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/MainWindow.xaml"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(XamlParser));
    let hits: Vec<String> = index
        .search_literals("No orders were found", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(
        hits,
        ["src/MainWindow.xaml:6 Some((\"Root\", \"element\"))"]
    );
}
