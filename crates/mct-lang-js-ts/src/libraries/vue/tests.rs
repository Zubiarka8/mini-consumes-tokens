#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, SymbolKind};

use super::*;
use crate::JsTsParser;

fn parse(relative_path: &str, src: &str) -> ParsedFile {
    mct_corpus::parse_source(&JsTsParser, relative_path, "JS/TS", src)
}

/// `(to_name, line, column)` of each relation of `kind`, in order.
fn relations(parsed: &ParsedFile, kind: RelationKind) -> Vec<(String, u32, u32)> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| (r.to_name.clone(), r.location.line, r.location.column))
        .collect()
}

fn target(parsed: &ParsedFile, kind: RelationKind, name: &str) -> mct_core::RelationTarget {
    let index = parsed
        .relations
        .iter()
        .position(|r| r.kind == kind && r.to_name == name)
        .unwrap_or_else(|| panic!("no {kind:?} {name}"));
    parsed
        .relation_targets
        .iter()
        .find(|t| t.relation == index)
        .cloned()
        .unwrap_or_else(|| panic!("no target for {kind:?} {name}"))
}

const COUNTER: &str = r#"<script setup lang="ts">
import { ref } from 'vue';
import MyButton from './MyButton.vue';
const props = defineProps<{ title: string }>();
const count = ref(0);
function increment() { count.value++; }
function unused() {}
</script>

<template>
  <!-- <Hidden /> {{ unused }} -->
  <h1 :class="{ active: count > 0 }">{{ props.title }} {{ count }}</h1>
  <MyButton @click="increment" />
  <user-card v-for="u in users" :key="u.id" :user="u" />
  <Transition><p v-if="count">unused</p></Transition>
</template>

<style scoped>
.unused { color: red; }
</style>
"#;

#[test]
fn script_blocks_are_found_with_their_language() {
    let found = scripts(COUNTER);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lang, Some("ts"));
    assert!(COUNTER[found[0].body.clone()].starts_with("\nimport { ref }"));

    let two = "<script>\nexport default {};\n</script>\n<script setup lang='tsx'>\nconst a = 1;\n</script>\n<style>\n<script>x</script>\n</style>\n";
    let found = scripts(two);
    assert_eq!(found.len(), 2, "a <script> inside <style> is text");
    assert_eq!(found[0].lang, None);
    assert_eq!(found[1].lang, Some("tsx"));
    // `xlang` is not `lang`.
    assert_eq!(crate::template::lang(" xlang=\"ts\""), None);
}

#[test]
fn only_the_scripts_are_code_and_lines_stay_the_files() {
    let masked = scripts_only(COUNTER, &scripts(COUNTER));
    assert_eq!(masked.len(), COUNTER.len());
    let lines: Vec<&str> = masked.lines().collect();
    assert_eq!(lines[0].trim(), "");
    assert_eq!(lines[1], "import { ref } from 'vue';");
    assert!(!masked.contains("MyButton @click"));
    assert!(!masked.contains("color"));
}

#[test]
fn component_tags_are_pascal_member_or_kebab_case() {
    let tags: Vec<(String, u32, u32)> = template_components(COUNTER)
        .into_iter()
        .map(|(name, loc)| (name, loc.line, loc.column))
        .collect();
    assert_eq!(
        tags,
        [
            ("MyButton".to_string(), 13, 4),
            ("UserCard".to_string(), 14, 4),
        ],
        "no HTML element, comment, built-in or script"
    );
    assert_eq!(component("Form.Item").as_deref(), Some("Form.Item"));
    assert_eq!(component("keep-alive"), None);
    assert_eq!(component("router-view").as_deref(), Some("RouterView"));
}

#[test]
fn template_expressions_name_values_but_no_member_or_key() {
    let names: Vec<String> = template_names(COUNTER)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    // A keyword (`in`) is kept: no declaration can have its name.
    assert_eq!(
        names,
        [
            "count",
            "props",
            "count",
            "increment",
            "u",
            "in",
            "users",
            "u",
            "u",
            "count"
        ],
        "{names:?}"
    );
    let strings = "<p :title=\"'count' + `x${y}`\" @click='go(\"a\")'>{{ n.count }}</p>";
    let names: Vec<String> = template_names(strings)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["go", "n"]);
}

#[test]
fn a_component_is_its_scripts_plus_what_its_template_uses() {
    let parsed = parse("src/Counter.vue", COUNTER);

    let module = parsed
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Module)
        .unwrap();
    assert_eq!(module.name, "Counter");
    assert_eq!((module.location.line, module.location.column), (1, 1));
    let increment = parsed
        .symbols
        .iter()
        .find(|s| s.name == "increment")
        .unwrap();
    assert_eq!(increment.location.line, 6);

    assert_eq!(
        relations(&parsed, RelationKind::Renders),
        [
            ("MyButton".to_string(), 13, 4),
            ("UserCard".to_string(), 14, 4),
        ]
    );
    // The template hands `count`, `props` and `increment` their uses;
    // `unused`, named only in a comment, text and CSS, gets none.
    let referenced: Vec<String> = relations(&parsed, RelationKind::References)
        .into_iter()
        .filter(|(_, line, _)| *line > 8)
        .map(|(name, ..)| name)
        .collect();
    assert_eq!(
        referenced,
        ["count", "props", "count", "increment", "count"],
        "{referenced:?}"
    );
    let increment_use = target(&parsed, RelationKind::References, "increment");
    assert_eq!(increment_use.path.as_deref(), Some("src/Counter.vue"));

    // The import of a component names its file.
    let import = target(&parsed, RelationKind::Imports, "MyButton");
    assert_eq!(import.path.as_deref(), Some("src/MyButton.vue"));
    // A compiler macro is Vue's, never a same-named function elsewhere.
    assert!(target(&parsed, RelationKind::Calls, "defineProps").external);
}

#[test]
fn a_file_that_binds_a_macro_name_keeps_it() {
    let parsed = parse(
        "Own.vue",
        "<script>\nfunction defineProps() {}\nexport default { setup() { defineProps(); } };\n</script>\n",
    );
    let call = parsed
        .relations
        .iter()
        .position(|r| r.kind == RelationKind::Calls && r.to_name == "defineProps")
        .unwrap();
    assert!(!parsed
        .relation_targets
        .iter()
        .any(|t| t.relation == call && t.external));
}

#[test]
fn a_jsx_script_is_parsed_as_tsx() {
    let parsed = parse(
        "Render.vue",
        "<script lang=\"tsx\">\nexport default { render() { return <Card title=\"x\" />; } };\n</script>\n",
    );
    assert!(relations(&parsed, RelationKind::Renders)
        .iter()
        .any(|(name, line, _)| name == "Card" && *line == 2));
}
