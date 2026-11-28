//! A method of the enclosing class used as a value through the method's own
//! receiver (`connect(self.on_save)`, `command=self.on_go`,
//! `handler = self.on_save`, `return self.on_save`) is a use of it: a
//! `references` relation qualified by the class. An inherited method, a
//! plain field, another object's attribute and a rebound receiver record
//! nothing, because the syntax proves no target.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind};
use mct_lang_python::PythonParser;

const SOURCE: &str = r#"class Base:
    def close(self):
        pass


class Editor(Base):
    def __init__(self, button, other):
        self.title = "draft"
        button.clicked.connect(self.on_save)
        button.configure(command=self.on_reset)
        handler = self.on_save
        callbacks = {"save": self.on_save, "items": [self.on_reset]}
        button.connect(self.close)
        button.connect(self.title)
        button.connect(other.on_save)

    def on_save(self):
        return self.on_reset

    def on_reset(self):
        pass

    def rebound(self, button):
        self = button
        button.connect(self.on_save)

    @staticmethod
    def helper(button, self):
        button.connect(self.on_save)


def on_save():
    pass
"#;

/// `(owner, target, qualifier, line)` of every `references` relation to a
/// name of interest.
fn references(parsed: &ParsedFile) -> Vec<(String, String, Option<String>, u32)> {
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == RelationKind::References)
        .filter(|(_, r)| ["on_save", "on_reset", "close", "title"].contains(&r.to_name.as_str()))
        .map(|(i, r)| {
            let owner = parsed.symbols.iter().find(|s| s.id == r.from).unwrap();
            let qualifier = parsed
                .relation_targets
                .iter()
                .find(|t| t.relation == i)
                .and_then(|t| t.qualifier.clone());
            (
                owner.name.clone(),
                r.to_name.clone(),
                qualifier,
                r.location.line,
            )
        })
        .collect()
}

#[test]
fn bound_methods_used_as_values_reference_their_class_method() {
    let parsed = mct_corpus::parse_source(&PythonParser, "app/editor.py", "Python", SOURCE);
    let editor = Some("Editor".to_string());
    let refs = references(&parsed);
    assert_eq!(
        refs,
        vec![
            (
                "__init__".to_string(),
                "on_save".to_string(),
                editor.clone(),
                9
            ),
            (
                "__init__".to_string(),
                "on_reset".to_string(),
                editor.clone(),
                10
            ),
            (
                "__init__".to_string(),
                "on_save".to_string(),
                editor.clone(),
                11
            ),
            (
                "__init__".to_string(),
                "on_save".to_string(),
                editor.clone(),
                12
            ),
            (
                "__init__".to_string(),
                "on_reset".to_string(),
                editor.clone(),
                12
            ),
            ("on_save".to_string(), "on_reset".to_string(), editor, 18),
        ]
    );
}
