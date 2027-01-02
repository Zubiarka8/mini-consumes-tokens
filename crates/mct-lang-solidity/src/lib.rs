//! `LanguageParser` implementation for Solidity, via `tree-sitter-solidity`.
//!
//! - `contract` (`abstract` included) and `library` are a `Class`,
//!   `interface` an `Interface`, `struct` a `Struct`, `enum` an `Enum` with
//!   `Constant` values, and `type T is uint256` a `TypeAlias`. A `Module` is
//!   always a file, so a library and its file are told apart.
//! - Functions, modifiers, the constructor, `fallback`/`receive`, events and
//!   errors are `Method`s of their contract (or `Function`s at file scope).
//!   State variables are `Field`s, or `Constant`s when `constant` or
//!   `immutable`; struct
//!   members are `Field`s of the struct; file-level `constant`s are
//!   `Constant`s. Every callable, event and error has details (ADR-034):
//!   its header, parameters with their type and data location, the
//!   `returns (…)` type and the visibility. A callable's parameters,
//!   named return values and locals (declarations, tuple declarations,
//!   `try … returns (…)` and `catch (…)` variables, and what an `assembly`
//!   block binds) are `Variable`s of it.
//! - `contract A is B, C` gives `Extends` for each name, and `is B(x)` a
//!   call of `B`'s constructor. `import "./a/B.sol"` is an `Imports` of the
//!   module `B`: a relative path pinned to its file, a package path
//!   (`@oz/contracts/access/Ownable.sol`) scoped to its directory. Each name
//!   of `import {A as B}` is a reference to `A`, and `B` means `A` in the file.
//! - A call records a `Calls` relation to the function name (`a.f()` calls
//!   `f`); `new T()` calls `T`; `emit E(…)` and `revert E(…)` call `E`; a
//!   modifier or base constructor invoked in a function header is a call.
//! - Every other use of a type, a state variable, a constant, or a function,
//!   event or error as a value is a `References`, `using … for` and
//!   `override(…)` included. [`scope`] says what the file proves about the
//!   target. A member of a value (`s.field`) is not recorded: its type is not
//!   known here.
//! - String text is collected for exact-text search, and
//!   [`SolidityTokenSource`] feeds `duplicates`.

mod details;
mod literals;
mod scope;
mod tokens;

pub use tokens::SolidityTokenSource;

use std::collections::{HashMap, HashSet};

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId,
    SymbolKind, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{
    location, module_location, module_name, parse_tree, LocalGrammar, ParseBuilder,
};
use tree_sitter::Node;

use scope::{import_bindings, last_segment, Scope, Typed, Use, NUMBER};

pub struct SolidityParser;

impl LanguageParser for SolidityParser {
    fn language_id(&self) -> &'static str {
        "solidity"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["sol"]
    }

    /// A `library` is a class in the index, as a contract is, but has no
    /// instances: its functions are what the file offers.
    fn class_is_namespace(&self, name: &str, line: &str) -> bool {
        let words: Vec<_> = line
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
            .filter(|word| !word.is_empty())
            .collect();
        words.windows(2).any(|pair| pair == ["library", name])
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let tree = parse_tree(&tree_sitter_solidity::LANGUAGE.into(), file)?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
            path: &file.relative_path,
            scope: Scope::of(root, &file.contents, &file.relative_path),
            bound: HashMap::new(),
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
        let mut parsed = walker.out.finish();
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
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
    /// The file's path, which relative imports resolve against.
    path: &'a str,
    scope: Scope<'a>,
    /// What the callable being read binds: parameters, named return values
    /// and locals, with their type when it is written and the same for every
    /// binding of the name. Such a name is no use of a declaration.
    bound: HashMap<String, Option<Typed>>,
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
            "library_declaration" => self.container(node, ctx, SymbolKind::Class, depth),
            "struct_declaration" => self.structure(node, ctx, depth),
            "enum_declaration" => self.enumeration(node, ctx),
            "user_defined_type_definition" => {
                self.named(node, SymbolKind::TypeAlias, ctx);
            }
            "constant_variable_declaration" => {
                self.named(node, SymbolKind::Constant, ctx);
                self.visit_children(node, ctx, depth);
            }
            "state_variable_declaration" => self.state_variable(node, ctx, depth),
            "function_definition" | "modifier_definition" => self.function(node, ctx, depth),
            "constructor_definition" => self.function_named(node, "constructor", ctx, depth),
            "fallback_receive_definition" => {
                self.function_named(node, fallback_or_receive(node, self.source), ctx, depth);
            }
            "event_definition" | "error_declaration" => {
                if let Some(id) = self.named(node, callable_kind(ctx), ctx) {
                    self.out
                        .push_detail(details::callable_detail(node, id, self.source));
                    self.visit_children(node, Ctx { owner: id, ..ctx }, depth);
                }
            }
            "call_expression" => self.call(node, ctx, depth),
            "modifier_invocation" => self.modifier(node, ctx, depth),
            "emit_statement" => self.emit(node, ctx, depth),
            "revert_statement" => self.revert(node, ctx, depth),
            "new_expression" => self.construction(node, ctx, depth),
            "expression" => match node.named_child(0) {
                Some(name) if name.kind() == "identifier" => self.value(name, ctx),
                _ => self.visit_children(node, ctx, depth),
            },
            "member_expression" => self.member(node, ctx, depth),
            "user_defined_type" | "type_alias" => {
                self.type_path(node, RelationKind::References, ctx)
            }
            "yul_path" => self.yul_path(node, ctx),
            _ => self.visit_children(node, ctx, depth),
        }
    }

    fn import(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let Some(source) = node.child_by_field_name("source") else {
            return;
        };
        let path = self.text(source).trim_matches(['"', '\'']);
        let (name, target) = import_target(self.path, path);
        if name.is_empty() {
            return;
        }
        self.relate(RelationKind::Imports, &name, node, target, ctx);
        // The path names the file that exports the name, which may not be the
        // one that declares it, so it is no evidence for the name.
        for (original, _) in import_bindings(node, self.source) {
            if let Some(original) = original {
                let target = RelationTarget {
                    top_level: true,
                    ..Default::default()
                };
                self.relate(RelationKind::References, original, node, target, ctx);
            }
        }
    }

    fn relate(
        &mut self,
        kind: RelationKind,
        name: &str,
        at: Node,
        target: RelationTarget,
        ctx: Ctx<'a>,
    ) {
        let relation = self.out.relation_count();
        self.out
            .push_relation(ctx.owner, kind, name.to_string(), location(at));
        if self.out.relation_count() > relation && target != RelationTarget::default() {
            self.out.push_target(RelationTarget { relation, ..target });
        }
    }

    /// Relates to the bare `name`.
    fn bare(&mut self, kind: RelationKind, name: Node<'a>, at: Node, used: Use, ctx: Ctx<'a>) {
        let name = self.text(name);
        let target = self.scope.evidence(name, ctx.parent, used);
        self.relate(kind, self.scope.original(name, ctx.parent), at, target, ctx);
    }

    fn value(&mut self, name: Node<'a>, ctx: Ctx<'a>) {
        let text = self.text(name);
        if !self.bound.contains_key(text) && !BUILT_INS.contains(&text) {
            self.bare(RelationKind::References, name, name, Use::Value, ctx);
        }
    }

    /// `T`, `C.T` and `L.C.T`, `L` being a whole imported file.
    fn type_path(&mut self, node: Node<'a>, kind: RelationKind, ctx: Ctx<'a>) {
        let mut cursor = node.walk();
        let mut path: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "identifier")
            .collect();
        if path.first().is_some_and(|first| {
            let first = self.text(*first);
            self.bound.contains_key(first) || BUILT_INS.contains(&first)
        }) {
            return;
        }
        let in_namespace =
            path.len() > 1 && self.scope.is_namespace(self.text(path[0]), ctx.parent);
        if in_namespace {
            path.remove(0);
        }
        for (i, name) in path.iter().enumerate() {
            let kind = if i + 1 == path.len() {
                kind
            } else {
                RelationKind::References
            };
            if i > 0 {
                let owner = self.text(path[i - 1]);
                // Only the first name of a path can be an alias.
                let owner = if i == 1 && !in_namespace {
                    self.scope.original(owner, ctx.parent)
                } else {
                    owner
                };
                let target = qualified(owner);
                self.relate(kind, self.text(*name), *name, target, ctx);
            } else if in_namespace {
                let target = RelationTarget {
                    top_level: true,
                    ..Default::default()
                };
                self.relate(kind, self.text(*name), *name, target, ctx);
            } else {
                self.bare(kind, *name, *name, Use::Type, ctx);
            }
        }
    }

    /// What `object.property` proves about `property`, if anything.
    fn receiver(
        &self,
        object: Node<'a>,
        property: &str,
        used: Use,
        ctx: Ctx<'a>,
    ) -> Option<RelationTarget> {
        let object = unwrap_expression(object);
        let name = self.text(object);
        match object.kind() {
            "identifier" if self.bound.contains_key(name) => None,
            "identifier" if name == "this" => {
                let used = match used {
                    Use::Call(arguments) => Use::ExternalCall(arguments),
                    other => other,
                };
                Some(self.scope.evidence(property, ctx.parent, used))
            }
            "identifier" if name == "super" => {
                self.scope.only_base(ctx.parent, used).map(qualified)
            }
            // `abi.encode(…)`
            "identifier" if name == "abi" => Some(RelationTarget {
                external: true,
                ..Default::default()
            }),
            "identifier" if self.scope.is_namespace(name, ctx.parent) => Some(RelationTarget {
                top_level: true,
                ..Default::default()
            }),
            // `T.member` is always declared in `T` itself: the compiler does
            // not look in its bases.
            "identifier" if self.scope.is_type(name, ctx.parent) => {
                Some(qualified(self.scope.original(name, ctx.parent)))
            }
            // `State.Done`, `State` being an inherited enum: by convention
            // only types start with a capital.
            "identifier"
                if matches!(used, Use::Value)
                    && name.starts_with(char::is_uppercase)
                    && !self.scope.is_member(name, ctx.parent) =>
            {
                Some(qualified(name))
            }
            // `L.C.f`, `L` being a whole imported file, and `C.State.Done`.
            "member_expression" => {
                let owner = unwrap_expression(object.child_by_field_name("object")?);
                let owner = self.text(owner);
                let inner = self.text(object.child_by_field_name("property")?);
                if self.bound.contains_key(owner) {
                    return None;
                }
                let holds_members = self.scope.is_namespace(owner, ctx.parent)
                    || (matches!(used, Use::Value) && self.scope.is_type(owner, ctx.parent));
                holds_members.then(|| qualified(inner))
            }
            _ => None,
        }
    }

    /// `object.property` read as a value.
    fn member(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let (Some(object), Some(property)) = (
            node.child_by_field_name("object"),
            node.child_by_field_name("property"),
        ) else {
            return;
        };
        let name = self.text(property);
        // `Error.selector` and `f.selector` are built in.
        if name != "selector" {
            if let Some(target) = self.receiver(object, name, Use::Value, ctx) {
                self.relate(RelationKind::References, name, property, target, ctx);
            }
        }
        self.object(object, ctx, depth);
    }

    fn object(&mut self, object: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if object.kind() == "identifier" {
            if !self.scope.is_namespace(self.text(object), ctx.parent) {
                self.value(object, ctx);
            }
        } else {
            self.visit(object, ctx, depth + 1);
        }
    }

    /// `X_SLOT` in an `assembly` block, or `x` of `x.slot`. Only a name this
    /// file declares or imports: another one may be bound by the block.
    fn yul_path(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        if let Some(name) = node.named_child(0) {
            let text = self.text(name);
            if !self.bound.contains_key(text) && self.scope.knows(text, ctx.parent) {
                self.bare(RelationKind::References, name, name, Use::Value, ctx);
            }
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
        let inside = Ctx {
            owner: id,
            parent: Some(name),
        };
        let mut cursor = node.walk();
        let parents: Vec<Node<'a>> = node
            .children(&mut cursor)
            .filter(|child| child.kind() == "inheritance_specifier")
            .collect();
        for parent in parents {
            let Some(ancestor) = parent.child_by_field_name("ancestor") else {
                continue;
            };
            let base = last_segment(self.text(ancestor));
            let target = RelationTarget {
                // An interface extends interfaces only.
                kind: (kind == SymbolKind::Interface).then_some(SymbolKind::Interface),
                // A base is looked up in the file, not in the contract.
                ..self.scope.evidence(base, None, Use::Type)
            };
            let base = self.scope.original(base, None);
            // `is Base(1)` runs `Base`'s constructor.
            if parent.child_by_field_name("ancestor_arguments").is_some() {
                self.relate(RelationKind::Calls, base, parent, target.clone(), inside);
                let mut cursor = parent.walk();
                let arguments: Vec<Node<'a>> = parent
                    .named_children(&mut cursor)
                    .filter(|child| child.kind() == "call_argument")
                    .collect();
                for argument in arguments {
                    self.visit(argument, inside, depth + 1);
                }
            }
            self.relate(RelationKind::Extends, base, parent, target, inside);
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_children(body, inside, depth + 1);
        }
    }

    fn structure(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Struct, node, ctx);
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
            self.visit_children(member, Ctx { owner: id, ..ctx }, depth + 1);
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
        self.out
            .push_detail(details::callable_detail(node, id, self.source));
        let parameters = details::parameter_nodes(node);
        self.out.push_parameters(&parameters, self.source, id);
        if let Some(returns) = node.child_by_field_name("return_type") {
            for value in details::parameter_nodes(returns) {
                if let Some(value) = value.child_by_field_name("name") {
                    self.out.push_symbol(
                        self.text(value).to_string(),
                        SymbolKind::Variable,
                        location(value),
                        Some(name.to_string()),
                    );
                }
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.out
                .push_locals(body, self.source, &LOCALS, id, &HashSet::new());
        }
        // A callable declares nothing but its bindings.
        self.bound = self
            .out
            .symbols()
            .iter()
            .rev()
            .take_while(|symbol| symbol.id > id)
            .map(|symbol| (symbol.name.clone(), None))
            .collect();
        self.type_bindings(node);
        // Modifiers and base constructors in the header, then the body.
        self.visit_children(node, Ctx { owner: id, ..ctx }, depth);
        self.bound.clear();
    }

    /// Gives each name in `bound` the type its declarations in `callable`
    /// write, if they all write the same one.
    fn type_bindings(&mut self, callable: Node<'a>) {
        let mut mixed = HashSet::new();
        let mut pending = vec![callable];
        while let Some(node) = pending.pop() {
            let mut cursor = node.walk();
            pending.extend(node.named_children(&mut cursor));
            if !matches!(node.kind(), "parameter" | "variable_declaration") {
                continue;
            }
            let Some(name) = node.child_by_field_name("name").map(|n| self.text(n)) else {
                continue;
            };
            let typed = Typed::of(node, self.source);
            if let Some(known) = self.bound.get_mut(name) {
                if known.is_some() && *known != typed {
                    mixed.insert(name);
                }
                *known = typed;
            }
        }
        for name in mixed {
            self.bound.insert(name.to_string(), None);
        }
    }

    /// The type of each argument of a call, `None` when the expression does
    /// not show it.
    fn argument_types(&self, call: Node<'a>, ctx: Ctx<'a>) -> Vec<Option<Typed>> {
        let mut cursor = call.walk();
        let mut types = Vec::new();
        for argument in call.named_children(&mut cursor) {
            if argument.kind() != "call_argument" {
                continue;
            }
            let mut inner = argument.walk();
            let named = argument
                .named_children(&mut inner)
                .filter(|child| child.kind() == "call_struct_argument")
                .count();
            if named > 0 {
                types.extend((0..named).map(|_| None));
            } else {
                types.push(
                    argument
                        .named_child(0)
                        .and_then(|value| self.type_of(value, ctx)),
                );
            }
        }
        types
    }

    fn type_of(&self, value: Node<'a>, ctx: Ctx<'a>) -> Option<Typed> {
        let value = unwrap_expression(value);
        let text = self.text(value);
        let written = match value.kind() {
            "identifier" => {
                return match self.bound.get(text) {
                    Some(typed) => typed.clone(),
                    None => self.scope.variable_type(text, ctx.parent),
                }
            }
            "number_literal" if text.bytes().all(|b| b.is_ascii_digit() || b == b'_') => NUMBER,
            "boolean_literal" => "bool",
            "member_expression" if !self.bound.contains_key("msg") => match text {
                "msg.sender" => "address",
                "msg.value" => "uint256",
                _ => return None,
            },
            // `address(x)`, `uint256(x)`
            "type_cast_expression" => self.text(value.named_child(0)?),
            _ => return None,
        };
        Some(Typed::new(written, ""))
    }

    fn call(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(function) = node.child_by_field_name("function") {
            let arguments = self.argument_types(node, ctx);
            self.callee(function, node, Use::Call(&arguments), ctx, depth);
        }
        self.arguments(node, ctx, depth);
    }

    fn arguments(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let arguments: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| matches!(child.kind(), "call_argument" | "revert_arguments"))
            .collect();
        for argument in arguments {
            self.visit_children(argument, ctx, depth + 1);
        }
    }

    /// `f`, `a.f` and `a.b.f` all name `f`, with or without options
    /// (`a.f{value: 1}`).
    fn callee(&mut self, function: Node<'a>, at: Node<'a>, used: Use, ctx: Ctx<'a>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        let target = unwrap_expression(function);
        match target.kind() {
            // A variable of function type is called, not a declaration.
            "identifier" if self.bound.contains_key(self.text(target)) => {}
            "identifier" => self.bare(RelationKind::Calls, target, at, used, ctx),
            "struct_expression" => {
                let mut cursor = target.walk();
                let options: Vec<Node<'a>> = target
                    .named_children(&mut cursor)
                    .filter(|child| child.kind() == "struct_field_assignment")
                    .collect();
                if let Some(function) = target.child_by_field_name("type") {
                    self.callee(function, at, used, ctx, depth + 1);
                }
                for option in options {
                    self.visit_children(option, ctx, depth + 1);
                }
            }
            "member_expression" => {
                let (Some(object), Some(property)) = (
                    target.child_by_field_name("object"),
                    target.child_by_field_name("property"),
                ) else {
                    return;
                };
                let name = self.text(property);
                // The grammar reads `new L.C()` as `(new L).C()`, `L` being a
                // whole imported file.
                if unwrap_expression(object).kind() == "new_expression" {
                    let class = RelationTarget {
                        top_level: true,
                        ..Default::default()
                    };
                    self.relate(RelationKind::Calls, name, at, class, ctx);
                    return;
                }
                let target = self.receiver(object, name, used, ctx).unwrap_or_default();
                self.relate(RelationKind::Calls, name, at, target, ctx);
                self.object(object, ctx, depth);
            }
            _ => self.visit(target, ctx, depth + 1),
        }
    }

    /// `onlyOwner`, `Base(o)` or `Base.onlyOwner` in a function header calls
    /// that modifier or base constructor.
    fn modifier(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let path: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "identifier")
            .collect();
        match path.as_slice() {
            [] => {}
            [name] => {
                self.bare(RelationKind::Calls, *name, node, Use::Once, ctx);
            }
            [.., owner, name] => {
                let owner = self.text(*owner);
                let target = if self.scope.is_namespace(owner, ctx.parent) {
                    RelationTarget::default()
                } else {
                    qualified(self.scope.original(owner, ctx.parent))
                };
                self.relate(RelationKind::Calls, self.text(*name), node, target, ctx);
            }
        }
        self.arguments(node, ctx, depth);
    }

    fn emit(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("name") {
            let arguments = self.argument_types(node, ctx);
            self.callee(name, node, Use::Call(&arguments), ctx, depth);
        }
        self.arguments(node, ctx, depth);
    }

    fn revert(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(error) = node.child_by_field_name("error") {
            // An error has no overloads.
            self.callee(error, node, Use::Once, ctx, depth);
        }
        self.arguments(node, ctx, depth);
    }

    /// `new T(…)` calls the constructor of `T`; `new T[](n)` calls nothing.
    fn construction(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("name") {
            match name.named_child(0) {
                Some(class) if class.kind() == "user_defined_type" => {
                    self.type_path(class, RelationKind::Calls, ctx);
                }
                _ => self.visit(name, ctx, depth + 1),
            }
        }
        self.arguments(node, ctx, depth);
    }
}

/// Names the language defines that no declaration stands for.
const BUILT_INS: &[&str] = &["this", "super", "msg", "block", "tx", "abi", "now", "_"];

fn qualified(owner: &str) -> RelationTarget {
    RelationTarget {
        qualifier: Some(owner.to_string()),
        ..Default::default()
    }
}

/// `fallback` or `receive`, as the definition's first keyword says.
pub(crate) fn fallback_or_receive<'s>(node: Node, source: &'s str) -> &'s str {
    let first = node
        .child(0)
        .and_then(|c| c.utf8_text(source.as_bytes()).ok());
    if first == Some("receive") {
        "receive"
    } else {
        "fallback"
    }
}

/// Local bindings of a Solidity body. Solidity has no nested functions, so
/// nothing in a body opens a scope of its own.
const LOCALS: LocalGrammar = LocalGrammar {
    opens_scope: |_| false,
    names: local_names,
};

fn local_names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        // `uint256 x = 1;` and each named slot of `(uint256 a, , bool b) = f();`.
        "variable_declaration" => out.extend(node.child_by_field_name("name")),
        // `try f() returns (uint256 v)` and `catch Error(string memory reason)`.
        "try_statement" | "catch_clause" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "parameter" {
                    out.extend(child.child_by_field_name("name"));
                }
            }
        }
        // `let a, b := f()` in an `assembly` block.
        "yul_variable_declaration" => {
            let mut cursor = node.walk();
            out.extend(
                node.children_by_field_name("left", &mut cursor)
                    .filter(|child| child.kind() == "yul_identifier"),
            );
        }
        // The parameters and results of a function in an `assembly` block,
        // after its name.
        "yul_function_definition" => {
            let mut cursor = node.walk();
            out.extend(
                node.named_children(&mut cursor)
                    .filter(|child| child.kind() == "yul_identifier")
                    .skip(1),
            );
        }
        _ => {}
    }
}

/// The module an import path names, and the evidence that pins it: a
/// relative path resolves against the importing file; any other path is a
/// package's (`@openzeppelin/contracts/access/Ownable.sol`), scoped to the
/// directory that holds the file.
fn import_target(from: &str, path: &str) -> (String, RelationTarget) {
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = file.strip_suffix(".sol").unwrap_or(file).to_string();
    let module = Some(SymbolKind::Module);
    if path.starts_with("./") || path.starts_with("../") {
        let target = RelationTarget {
            path: mct_core::resolve_reference_path(from, path),
            kind: module,
            ..Default::default()
        };
        return (name, target);
    }
    let segments: Vec<&str> = path.split('/').collect();
    let directory = (segments.len() >= 2).then(|| segments[segments.len() - 2]);
    let target = RelationTarget {
        module: directory.map(str::to_string),
        kind: module,
        ..Default::default()
    };
    (name, target)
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
