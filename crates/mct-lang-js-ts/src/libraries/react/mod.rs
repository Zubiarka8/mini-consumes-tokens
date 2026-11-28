//! React-style JSX/TSX logic and component-render coverage.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, SymbolKind};

use crate::JsTsParser;

fn parse(relative_path: &str, src: &str) -> mct_core::ParsedFile {
    mct_corpus::parse_source(&JsTsParser, relative_path, "JS/TS", src)
}

#[test]
fn tsx_component_logic_is_indexed_without_structuring_jsx() {
    let parsed = parse(
        "Widget.tsx",
        "function useCount(): number {\n    return 1;\n}\n\nexport function Widget() {\n    const count = useCount();\n    return (\n        <div>\n            <button onClick={() => useCount()}>{count}</button>\n        </div>\n    );\n}\n",
    );
    // "Widget" is ambiguous by name alone: the file-level module
    // pseudo-symbol (named after Widget.tsx) collides with the exported
    // component of the same name — disambiguate by kind, same as the Java
    // plugin's `Calculator`/`Calculator.java` test.
    assert!(parsed
        .symbols
        .iter()
        .any(|s| s.name == "Widget" && s.kind == SymbolKind::Function));

    // Intrinsic elements are neither symbols nor relations (`Renders` is for
    // components only); the logic embedded in the component (the hook call
    // from the render body, and the one inside the onClick handler) shows up
    // as Calls.
    let use_count_calls = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls && r.to_name == "useCount")
        .count();
    assert_eq!(
        use_count_calls, 2,
        "one call in the component body, one inside the JSX event handler"
    );
}

#[test]
fn jsx_component_uses_are_renders_with_precise_ownership() {
    for path in ["App.jsx", "App.tsx"] {
        let parsed = parse(
            path,
            r#"function Child() { return <span />; }
function App() {
    return <section><Child onClick={() => track()}><Child /></Child></section>;
}
class Screen { render() { return <Child />; } }
const Root = <Child />;
"#,
        );
        let renders: Vec<_> = parsed
            .relations
            .iter()
            .filter(|r| r.kind == RelationKind::Renders && r.to_name == "Child")
            .collect();
        assert_eq!(renders.len(), 4, "opening/self-closing tags only: {path}");
        let owners: Vec<_> = renders
            .iter()
            .map(|r| {
                parsed
                    .symbols
                    .iter()
                    .find(|s| s.id == r.from)
                    .unwrap()
                    .name
                    .as_str()
            })
            .collect();
        assert_eq!(owners, ["App", "App", "render", "App"], "{path}");
        assert_eq!(renders[0].location.line, 3);
        assert!(!parsed
            .relations
            .iter()
            .any(|r| r.kind == RelationKind::References && r.to_name == "Child"));
        assert!(parsed
            .relations
            .iter()
            .any(|r| r.kind == RelationKind::Calls && r.to_name == "track"));
        assert!(!parsed
            .relations
            .iter()
            .any(|r| r.kind == RelationKind::Calls && r.to_name == "Child"));
        assert!(!parsed
            .relations
            .iter()
            .any(|r| ["section", "span"].contains(&r.to_name.as_str())));
    }
}

#[test]
fn jsx_member_names_stay_qualified_and_intrinsics_are_excluded() {
    let parsed = parse(
        "View.tsx",
        r#"const View = () => <><UI.Button /><ui.Panel></ui.Panel><_Internal /><$Button /><my-widget /><svg:path /></>;"#,
    );
    let renders: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Renders)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(renders, ["UI.Button", "ui.Panel", "_Internal", "$Button"]);
}
