//! `LanguageParser` implementation for Solidity, via `tree-sitter-solidity`.
//!
//! - `contract` (`abstract` included) is a `Class`, `interface` an
//!   `Interface`, `library` a `Module`, `struct` a `Struct`, `enum` an `Enum`
//!   with `Constant` values, and `type T is uint256` a `TypeAlias`.
//! - Functions, modifiers, the constructor, `fallback`/`receive`, events and
//!   errors are `Method`s of their contract (or `Function`s at file scope).
//!   State variables are `Field`s, or `Constant`s when `constant`; struct
//!   members are `Field`s of the struct; file-level `constant`s are
//!   `Constant`s. Locals and parameters are not symbols.
//! - `contract A is B, C` gives `Extends` for each name. `import` is an
//!   `Imports` of the path, without quotes.
//! - A call records a `Calls` relation to the function name (`a.f()` calls
//!   `f`); `new T()` calls `T`; `emit E(…)` and `revert E(…)` call `E`; a
//!   modifier or base constructor invoked in a function header is a call.

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
    MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{location, module_location, module_name, parse_tree, ParseBuilder};
use tree_sitter::Node;

pub struct SolidityParser;

impl LanguageParser for SolidityParser {
    fn language_id(&self) -> &'static str {
        "solidity"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["sol"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let tree = parse_tree(&tree_sitter_solidity::LANGUAGE.into(), file)?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
        };
        let module = walker.out.push_symbol(
            module_name(&file.relative_path, &[".sol"]),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        let ctx = Ctx {
            owner: module,
            parent: None,
        };
        walker.visit_children(root, ctx, 0);
        Ok(walker.out.finish())
    }
}

#[derive(Clone, Copy)]
struct Ctx<'s> {
    /// The enclosing function, type or file module: calls attach to it.
    owner: SymbolId,
    /// The contract, interface, library or struct whose members are listed.
    parent: Option<&'s str>,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn visit_children(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    fn visit(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "import_directive" => self.import(node, ctx),
            "contract_declaration" => self.container(node, ctx, SymbolKind::Class, depth),
            "interface_declaration" => self.container(node, ctx, SymbolKind::Interface, depth),
            "library_declaration" => self.container(node, ctx, SymbolKind::Module, depth),
            "struct_declaration" => self.structure(node, ctx),
            "enum_declaration" => self.enumeration(node, ctx),
            "user_defined_type_definition" => {
                self.named(node, SymbolKind::TypeAlias, ctx);
            }
            "constant_variable_declaration" => {
                self.named(node, SymbolKind::Constant, ctx);
            }
            "state_variable_declaration" => self.state_variable(node, ctx, depth),
            "function_definition" | "modifier_definition" => self.function(node, ctx, depth),
            "constructor_definition" => self.function_named(node, "constructor", ctx, depth),
            "fallback_receive_definition" => {
                let keyword = if node.child(0).is_some_and(|c| self.text(c) == "receive") {
                    "receive"
                } else {
                    "fallback"
                };
                self.function_named(node, keyword, ctx, depth);
            }
            "event_definition" | "error_declaration" => {
                self.named(node, callable_kind(ctx), ctx);
            }
            "call_expression" => self.call(node, ctx, depth),
            "modifier_invocation" => self.modifier(node, ctx, depth),
            "emit_statement" => self.emit(node, ctx, depth),
            "revert_statement" => self.revert(node, ctx, depth),
            "new_expression" => self.construction(node, ctx, depth),
            _ => self.visit_children(node, ctx, depth),
        }
    }

    fn import(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        if let Some(source) = node.child_by_field_name("source") {
            let path = self.text(source).trim_matches(['"', '\'']).to_string();
            self.out
                .push_relation(ctx.owner, RelationKind::Imports, path, location(node));
        }
    }

    /// Declares the node's `name` field as a symbol of `kind`.
    fn named(&mut self, node: Node<'a>, kind: SymbolKind, ctx: Ctx<'a>) -> Option<SymbolId> {
        let name = node.child_by_field_name("name")?;
        Some(self.declare(self.text(name), kind, node, ctx))
    }

    fn declare(&mut self, name: &str, kind: SymbolKind, node: Node, ctx: Ctx) -> SymbolId {
        self.out.push_symbol(
            name.to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        )
    }

    fn container(&mut self, node: Node<'a>, ctx: Ctx<'a>, kind: SymbolKind, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, kind, node, ctx);
        let mut cursor = node.walk();
        let parents: Vec<Node<'a>> = node
            .children(&mut cursor)
            .filter(|child| child.kind() == "inheritance_specifier")
            .collect();
        for parent in parents {
            if let Some(ancestor) = parent.child_by_field_name("ancestor") {
                let target = self.text(ancestor).rsplit('.').next().unwrap_or_default();
                self.out.push_relation(
                    id,
                    RelationKind::Extends,
                    target.trim().to_string(),
                    location(parent),
                );
            }
        }
        let inside = Ctx {
            owner: id,
            parent: Some(name),
        };
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_children(body, inside, depth + 1);
        }
    }

    fn structure(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        self.declare(name, SymbolKind::Struct, node, ctx);
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut cursor = body.walk();
        let members: Vec<Node<'a>> = body
            .named_children(&mut cursor)
            .filter(|member| member.kind() == "struct_member")
            .collect();
        for member in members {
            if let Some(field) = member.child_by_field_name("name") {
                self.out.push_symbol(
                    self.text(field).to_string(),
                    SymbolKind::Field,
                    location(member),
                    Some(name.to_string()),
                );
            }
        }
    }

    fn enumeration(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        self.declare(name, SymbolKind::Enum, node, ctx);
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut cursor = body.walk();
        let values: Vec<Node<'a>> = body
            .named_children(&mut cursor)
            .filter(|value| value.kind() == "enum_value")
            .collect();
        for value in values {
            self.out.push_symbol(
                self.text(value).to_string(),
                SymbolKind::Constant,
                location(value),
                Some(name.to_string()),
            );
        }
    }

    fn state_variable(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let constant = node
            .children(&mut cursor)
            .any(|child| matches!(child.kind(), "constant" | "immutable"));
        let kind = if constant {
            SymbolKind::Constant
        } else {
            SymbolKind::Field
        };
        self.named(node, kind, ctx);
        // `uint256 x = f();` calls `f` from the contract.
        self.visit_children(node, ctx, depth);
    }

    fn function(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        self.function_named(node, self.text(name), ctx, depth);
    }

    fn function_named(&mut self, node: Node<'a>, name: &str, ctx: Ctx<'a>, depth: u32) {
        let id = self.declare(name, callable_kind(ctx), node, ctx);
        let inside = Ctx { owner: id, ..ctx };
        // Modifiers and base constructors in the header, then the body.
        self.visit_children(node, inside, depth);
    }

    fn call(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(function) = node.child_by_field_name("function") {
            if let Some(name) = self.callee_name(function) {
                self.out.push_relation(
                    ctx.owner,
                    RelationKind::Calls,
                    name.to_string(),
                    location(node),
                );
            }
        }
        self.visit_children(node, ctx, depth);
    }

    /// `f`, `a.f` and `a.b.f` all name `f`; `new T` names `T`.
    fn callee_name(&self, function: Node<'a>) -> Option<&'a str> {
        let target = unwrap_expression(function);
        match target.kind() {
            "identifier" => Some(self.text(target)),
            "member_expression" => target.child_by_field_name("property").map(|n| self.text(n)),
            _ => None,
        }
    }

    /// `onlyOwner` or `Base(o)` in a function header calls that modifier or
    /// base constructor.
    fn modifier(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let name = {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|child| child.kind() == "identifier");
            found
        };
        if let Some(name) = name {
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                self.text(name).to_string(),
                location(node),
            );
        }
        self.visit_children(node, ctx, depth);
    }

    fn emit(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("name") {
            if let Some(name) = self.callee_name(name) {
                self.out.push_relation(
                    ctx.owner,
                    RelationKind::Calls,
                    name.to_string(),
                    location(node),
                );
            }
        }
        self.visit_children(node, ctx, depth);
    }

    fn revert(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(error) = node.child_by_field_name("error") {
            if let Some(name) = self.callee_name(error) {
                self.out.push_relation(
                    ctx.owner,
                    RelationKind::Calls,
                    name.to_string(),
                    location(node),
                );
            }
        }
        self.visit_children(node, ctx, depth);
    }

    /// `new T(…)` calls the constructor of `T`.
    fn construction(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("name") {
            let target = self
                .text(name)
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .trim();
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                target.to_string(),
                location(node),
            );
        }
        self.visit_children(node, ctx, depth);
    }
}

/// A function-like member in a container is a `Method`, one at file scope a
/// `Function`.
fn callable_kind(ctx: Ctx) -> SymbolKind {
    if ctx.parent.is_some() {
        SymbolKind::Method
    } else {
        SymbolKind::Function
    }
}

/// The grammar wraps operands in `expression` nodes; step through them.
fn unwrap_expression(node: Node) -> Node {
    let mut current = node;
    while current.kind() == "expression" || current.kind() == "parenthesized_expression" {
        match current.named_child(0) {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}
