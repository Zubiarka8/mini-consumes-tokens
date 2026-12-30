//! Tests declared by a call: `test("adds", () => {})` and
//! `it("adds", function () {})` of Jest, Vitest, Mocha, Playwright, Bun and
//! `node:test`, with their modifiers (`it.only`, `test.each(…)("…", f)`).
//!
//! The callback becomes a `Function` named after the call and its title
//! (`test adds`): a name no identifier can have, so a test titled `add` is
//! never the target of `add()`. It owns the calls of its body, which is what
//! lets `find_tests` reach it. `describe` groups tests and declares none.
//!
//! Not read: a callback passed by name (`it("adds", check)`) or built by a
//! wrapper (`it("adds", withDb(() => {}))`), and a title that is no literal.

use super::{details, text, Walker};
use mct_core::{JoinPoint, SymbolId, SymbolKind};
use mct_tree_sitter::location;
use tree_sitter::Node;

/// Longest title kept in a name, in characters.
const MAX_TITLE: usize = 120;

const MODIFIERS: [&str; 10] = [
    "concurrent",
    "each",
    "failing",
    "fails",
    "for",
    "only",
    "runIf",
    "sequential",
    "skip",
    "skipIf",
];

impl Walker<'_> {
    /// Walks the arguments of `call` when it declares a test, recording the
    /// test, and returns whether it does.
    pub(super) fn visit_test_case(
        &mut self,
        call: Node,
        arguments: Node,
        owner: SymbolId,
        type_name: Option<&str>,
        depth: u32,
    ) -> bool {
        let Some(runner) = call
            .child_by_field_name("function")
            .and_then(|f| runner(f, self.source))
            .filter(|name| self.globals.is_foreign(name))
        else {
            return false;
        };
        let mut cursor = arguments.walk();
        let list: Vec<Node> = arguments.named_children(&mut cursor).collect();
        let Some(title) = list.first().and_then(|n| title(*n, self.source)) else {
            return false;
        };
        let Some(callback) = list
            .iter()
            .find(|n| matches!(n.kind(), "arrow_function" | "function_expression"))
        else {
            return false;
        };
        for argument in list.iter().filter(|n| n.id() != callback.id()) {
            self.visit(*argument, owner, type_name, depth + 1);
        }
        let parent = self.enclosing_function(owner);
        let id = self.push_symbol(
            format!("{runner} {title}"),
            SymbolKind::Function,
            location(call),
            parent,
        );
        self.details.push(details::function_detail(
            *callback,
            *callback,
            id,
            self.source,
        ));
        self.join_points.push(JoinPoint::test_declares(
            id,
            format!("{runner}()"),
            location(call),
        ));
        self.push_parameters(*callback, id);
        self.visit_function_like_body(*callback, id, depth);
        true
    }
}

/// `test` or `it` when `callee` is it, alone or behind modifiers.
fn runner<'a>(callee: Node, source: &'a str) -> Option<&'a str> {
    let mut node = callee;
    loop {
        node = match node.kind() {
            "identifier" => {
                let name = text(node, source);
                return matches!(name, "test" | "it").then_some(name);
            }
            "member_expression" => {
                let modifier = text(node.child_by_field_name("property")?, source);
                if !MODIFIERS.contains(&modifier) {
                    return None;
                }
                node.child_by_field_name("object")?
            }
            // `test.each(table)("…", f)`; a bare `test(…)(…)` is no test.
            "call_expression" => node
                .child_by_field_name("function")
                .filter(|f| f.kind() == "member_expression")?,
            _ => return None,
        }
    }
}

/// A literal title on one line, or `None` when it is empty or computed.
fn title(node: Node, source: &str) -> Option<String> {
    if !matches!(node.kind(), "string" | "template_string") {
        return None;
    }
    let written = text(node, source).trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    let line = written.split_whitespace().collect::<Vec<_>>().join(" ");
    let title: String = line.chars().take(MAX_TITLE).collect();
    (!title.is_empty()).then_some(title)
}
