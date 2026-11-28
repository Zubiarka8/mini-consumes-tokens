//! A Vue single-file component in the index: its template's tags render
//! the components they name, and a `<script setup>` binding its template
//! reads is used, not dead.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::{find_dead_code_candidates, Index};
use mct_lang_js_ts::JsTsParser;

const FILES: &[(&str, &str)] = &[
    (
        "src/components/MyButton.vue",
        "<script setup>\ndefineEmits(['press']);\n</script>\n<template><button @click=\"$emit('press')\"><slot /></button></template>\n",
    ),
    (
        "src/App.vue",
        "<script setup lang=\"ts\">\nimport { ref } from 'vue';\n\
         import MyButton from './components/MyButton.vue';\n\
         const count = ref(0);\nfunction increment() { count.value++; }\nfunction forgotten() {}\n\
         </script>\n\n<template>\n  <MyButton @click=\"increment\">{{ count }}</MyButton>\n\
         \x20 <my-button />\n</template>\n",
    ),
];

fn indexed() -> Index {
    let root = std::env::temp_dir().join(format!("mct-vue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, contents) in FILES {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    }
    mct_corpus::open_indexed(&root, Arc::new(JsTsParser), FILES.len(), "vue fixture")
}

#[test]
fn a_template_tag_renders_the_component_file_it_imports() {
    let index = indexed();
    let mut rows: Vec<String> = index
        .find_references("MyButton")
        .unwrap()
        .into_iter()
        .filter(|hit| hit.kind == "renders")
        .map(|hit| {
            let target = hit
                .target_id
                .map(|id| {
                    index.symbols_by_ids(&[id]).unwrap()[0]
                        .relative_path
                        .clone()
                })
                .unwrap_or_default();
            format!(
                "{}:{} {} {target}",
                hit.relative_path,
                hit.line,
                hit.resolution.as_str()
            )
        })
        .collect();
    rows.sort();
    // `<my-button>` is the same component as `<MyButton>`.
    assert_eq!(
        rows,
        [
            "src/App.vue:10 resolved src/components/MyButton.vue",
            "src/App.vue:11 resolved src/components/MyButton.vue",
        ]
    );
}

#[test]
fn a_binding_the_template_reads_is_not_dead() {
    let index = indexed();
    let dead: Vec<String> = find_dead_code_candidates(&index, None, None)
        .unwrap()
        .into_iter()
        .map(|e| format!("{}:{}", e.relative_path, e.name))
        .collect();
    assert!(
        dead.contains(&"src/App.vue:forgotten".to_string()),
        "{dead:?}"
    );
    for used in ["increment", "count"] {
        assert!(
            !dead.contains(&format!("src/App.vue:{used}")),
            "{used} is read by the template: {dead:?}"
        );
    }
    let callers = index.find_references("increment").unwrap();
    assert!(
        callers
            .iter()
            .any(|hit| hit.line == 10 && hit.resolution.as_str() == "resolved"),
        "{callers:?}"
    );
}
