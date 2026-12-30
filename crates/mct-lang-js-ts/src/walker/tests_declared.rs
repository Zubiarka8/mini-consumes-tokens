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
//! wrapper (`it("adds", withDb(() => {}))`), and a title that is neither a
//! string nor a template (`it(name, …)`, `it("a" + b, …)`). A template keeps
//! its `${…}` as written.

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
        let Some(test) =
            declared_test(call, self.source).filter(|test| self.globals.is_foreign(test.runner))
        else {
            return false;
        };
        let callback = test.callback;
        let mut cursor = arguments.walk();
        for argument in arguments.named_children(&mut cursor) {
            if argument.id() != callback.id() {
                self.visit(argument, owner, type_name, depth + 1);
            }
        }
        let parent = self.enclosing_function(owner);
        let id = self.push_symbol(test.name(), SymbolKind::Function, location(call), parent);
        self.details.push(details::function_detail(
            callback,
            callback,
            id,
            self.source,
        ));
        self.join_points.push(JoinPoint::test_declares(
            id,
            format!("{}()", test.runner),
            location(call),
        ));
        self.push_parameters(callback, id);
        self.visit_function_like_body(callback, id, depth);
        true
    }
}

/// A call that has the form of a test, whoever declares its runner.
pub(crate) struct DeclaredTest<'t, 's> {
    runner: &'s str,
    title: String,
    callback: Node<'t>,
}

impl DeclaredTest<'_, '_> {
    /// The name of the test's symbol.
    pub(crate) fn name(&self) -> String {
        format!("{} {}", self.runner, self.title)
    }
}

/// The test `call` declares, if it has the form of one.
pub(crate) fn declared_test<'t, 's>(
    call: Node<'t>,
    source: &'s str,
) -> Option<DeclaredTest<'t, 's>> {
    let runner = runner(call.child_by_field_name("function")?, source)?;
    let arguments = call.child_by_field_name("arguments")?;
    let title = title(arguments.named_child(0)?, source)?;
    let mut cursor = arguments.walk();
    let callback = arguments
        .named_children(&mut cursor)
        .find(|n| matches!(n.kind(), "arrow_function" | "function_expression"))?;
    Some(DeclaredTest {
        runner,
        title,
        callback,
    })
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

/// The title on one line, a template with its `${…}` as written, or `None`
/// when it is empty or any other expression.
fn title(node: Node, source: &str) -> Option<String> {
    if !matches!(node.kind(), "string" | "template_string") {
        return None;
    }
    let written = text(node, source).trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    let line = written.split_whitespace().collect::<Vec<_>>().join(" ");
    let title: String = line.chars().take(MAX_TITLE).collect();
    (!title.is_empty()).then_some(title)
}
