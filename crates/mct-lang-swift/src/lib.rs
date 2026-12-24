//! `LanguageParser` implementation for Swift, via `tree-sitter-swift`.
//!
//! - `class`, `actor`, `struct`, `enum` and `protocol` declarations become
//!   `Class`, `Struct`, `Enum` and `Interface` symbols; an `extension` adds
//!   its members to the type it names and no symbol of its own.
//! - Functions in a type are `Method`s of it; `init`, `deinit` and
//!   `subscript` are methods named by their keyword. Stored properties are
//!   `Field`s, enum cases are `Constant`s, file-scope `let` and `var` are
//!   `Constant` and `Variable`, and `typealias` is a `TypeAlias`.
//!   Locals, parameters and nested functions are not symbols.
//! - The types after the colon of a declaration are `Implements` relations
//!   (Swift's syntax does not tell a superclass from a protocol), except
//!   for a protocol, whose parents are `Extends`.
//! - A call records a `Calls` relation to the called name; `a.b()` records
//!   `b`. The call is qualified by a type only on explicit evidence:
//!   `Type.b()`, `self.b()`, or a bare `b()` in a type that declares `b` in
//!   the same file. `import` records an `Imports` relation to the module path.

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId,
    SymbolKind, MAX_TRAVERSAL_DEPTH,
};
mod details;
mod literals;
mod locals;
pub mod tokens;

pub use tokens::SwiftTokenSource;

use mct_tree_sitter::{location, module_location, module_name, parse_tree, ParseBuilder};
use tree_sitter::Node;

pub struct SwiftParser;

impl LanguageParser for SwiftParser {
    fn language_id(&self) -> &'static str {
        "swift"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["swift"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let language = tree_sitter_swift::LANGUAGE.into();
        let tree = parse_tree(&language, file).or_else(|error| {
            // Only the tree comes from the masked text: offsets are unchanged
            // and every name is still read from the file itself.
            mask_leading_operators(&file.contents)
                .and_then(|contents| {
                    let relative_path = file.relative_path.clone();
                    parse_tree(
                        &language,
                        &SourceFile {
                            relative_path,
                            contents,
                        },
                    )
                    .ok()
                })
                .ok_or(error)
        })?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
            receivers: Vec::new(),
        };
        let module = walker.out.push_symbol(
            module_name(&file.relative_path, &[".swift"]),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        walker.visit_children(
            root,
            Ctx {
                owner: module,
                parent: None,
                local: false,
            },
            0,
        );
        let receivers = std::mem::take(&mut walker.receivers);
        let mut parsed = walker.out.finish();
        for (relation, qualifier, must_declare) in receivers {
            let name = &parsed.relations[relation].to_name;
            let declared = |s: &mct_core::SymbolRecord| {
                s.name == *name
                    && s.kind == SymbolKind::Method
                    && s.parent.as_deref() == Some(qualifier)
            };
            if !must_declare || parsed.symbols.iter().any(declared) {
                parsed.relation_targets.push(RelationTarget {
                    relation,
                    qualifier: Some(qualifier.to_string()),
                    ..Default::default()
                });
            }
        }
        parsed.literals = literals::collect(root, &file.contents);
        // Swift has no namespace in source: a nested type or a member
        // answers to `Outer.Inner.member`.
        mct_core::add_qualified_aliases(&mut parsed, "");
        Ok(parsed)
    }
}

#[derive(Clone, Copy)]
struct Ctx<'s> {
    /// The enclosing function, type or module: calls attach to it.
    owner: SymbolId,
    /// The type whose members are being listed.
    parent: Option<&'s str>,
    /// Inside a function body: declarations there are locals, not symbols.
    local: bool,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
    /// Calls with a receiver type: relation index, type name, and whether
    /// this file must declare the method in it for that to hold.
    receivers: Vec<(usize, &'a str, bool)>,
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
            "import_declaration" => self.import(node, ctx),
            "class_declaration" if !ctx.local => self.type_declaration(node, ctx, depth),
            "protocol_declaration" if !ctx.local => self.protocol(node, ctx, depth),
            "function_declaration" | "protocol_function_declaration" if !ctx.local => {
                self.function(node, ctx, depth);
            }
            "init_declaration" if !ctx.local => self.member(node, "init", ctx, depth),
            "deinit_declaration" if !ctx.local => self.member(node, "deinit", ctx, depth),
            "subscript_declaration" if !ctx.local => self.member(node, "subscript", ctx, depth),
            "property_declaration" | "protocol_property_declaration" if !ctx.local => {
                self.property(node, ctx, depth)
            }
            "typealias_declaration" if !ctx.local => self.type_alias(node, ctx, depth),
            // A type written in a signature, annotation or expression.
            "type_identifier" => self.out.push_relation(
                ctx.owner,
                RelationKind::References,
                self.text(node).to_string(),
                location(node),
            ),
            "enum_entry" if !ctx.local => self.enum_entry(node, ctx),
            "call_expression" => {
                self.call(node, ctx);
                self.visit_children(node, ctx, depth);
            }
            _ => self.visit_children(node, ctx, depth),
        }
    }

    fn import(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let mut cursor = node.walk();
        let path = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "identifier");
        if let Some(path) = path {
            let name = self.text(path).to_string();
            self.out
                .push_relation(ctx.owner, RelationKind::Imports, name, location(node));
        }
    }

    /// `class`, `actor`, `struct`, `enum` and `extension` all parse as
    /// `class_declaration`; the keyword is an anonymous child.
    fn type_declaration(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = type_name(self.text(name_node));
        let mut cursor = node.walk();
        let keyword = node
            .children(&mut cursor)
            .find(|child| {
                !child.is_named()
                    && matches!(
                        child.kind(),
                        "class" | "actor" | "struct" | "enum" | "extension"
                    )
            })
            .map(|child| child.kind());
        let kind = match keyword {
            Some("struct") => SymbolKind::Struct,
            Some("enum") => SymbolKind::Enum,
            Some("extension") => {
                // Members of an extension belong to the type it extends.
                self.relate_supertypes(node, ctx.owner, RelationKind::Implements);
                self.body(node, ctx.owner, Some(name), depth);
                return;
            }
            _ => SymbolKind::Class,
        };
        let id = self.out.push_symbol(
            name.to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        );
        self.relate_supertypes(node, id, RelationKind::Implements);
        if has_main_attribute(node, self.source) {
            // `@main`: the runtime enters through this type's `main()`.
            self.out.push_relation(
                ctx.owner,
                RelationKind::References,
                name.to_string(),
                location(node),
            );
        }
        self.body(node, id, Some(name), depth);
    }

    fn protocol(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.out.push_symbol(
            name.to_string(),
            SymbolKind::Interface,
            location(node),
            ctx.parent.map(str::to_string),
        );
        self.relate_supertypes(node, id, RelationKind::Extends);
        self.body(node, id, Some(name), depth);
    }

    fn relate_supertypes(&mut self, node: Node<'a>, from: SymbolId, kind: RelationKind) {
        let mut cursor = node.walk();
        let specifiers: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "inheritance_specifier")
            .collect();
        for specifier in specifiers {
            if let Some(target) = specifier.child_by_field_name("inherits_from") {
                let name = type_name(self.text(target)).to_string();
                self.out.push_relation(from, kind, name, location(target));
            }
        }
    }

    /// Walks the `{ … }` of a type, whose members belong to `owner`.
    fn body(&mut self, node: Node<'a>, owner: SymbolId, parent: Option<&'a str>, depth: u32) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let inside = Ctx {
            owner,
            parent,
            local: false,
        };
        self.visit_children(body, inside, depth + 1);
    }

    fn function(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name);
        self.member(node, name, ctx, depth);
    }

    /// A function, method, initializer or subscript: a `Method` of the
    /// enclosing type, or a `Function` at file scope. Its body is walked
    /// with the new symbol as the owner of the calls it makes.
    fn member(&mut self, node: Node<'a>, name: &str, ctx: Ctx<'a>, depth: u32) {
        let kind = if ctx.parent.is_some() {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        };
        let id = self.out.push_symbol(
            name.to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        );
        self.out
            .push_detail(details::callable_detail(node, id, self.source));
        let mut cursor = node.walk();
        let parameters: Vec<Node> = node
            .named_children(&mut cursor)
            .filter(|c| c.kind() == "parameter")
            .collect();
        self.out.push_parameters(&parameters, self.source, id);
        if let Some(body) = node.child_by_field_name("body") {
            self.out
                .push_locals(body, self.source, &locals::GRAMMAR, id, &Default::default());
        }
        let inside = Ctx {
            owner: id,
            parent: ctx.parent,
            local: true,
        };
        self.visit_children(node, inside, depth);
    }

    fn property(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.named_children(&mut cursor).collect();
        let is_let = children
            .iter()
            .any(|child| child.kind() == "value_binding_pattern" && self.text(*child) == "let");
        let kind = match (ctx.parent, is_let) {
            (Some(_), _) => SymbolKind::Field,
            (None, true) => SymbolKind::Constant,
            (None, false) => SymbolKind::Variable,
        };
        for child in &children {
            if child.kind() != "pattern" {
                continue;
            }
            if let Some(name) = child.child_by_field_name("bound_identifier") {
                self.out.push_symbol(
                    self.text(name).to_string(),
                    kind,
                    location(node),
                    ctx.parent.map(str::to_string),
                );
            }
        }
        // Initializers and computed accessors may call things.
        let inside = Ctx { local: true, ..ctx };
        for child in children {
            if child.kind() != "pattern" {
                self.visit(child, inside, depth + 1);
            }
        }
    }

    fn type_alias(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let id = self.out.push_symbol(
            self.text(name).to_string(),
            SymbolKind::TypeAlias,
            location(node),
            ctx.parent.map(str::to_string),
        );
        // The aliased type is a use of the types it names.
        let inside = Ctx { owner: id, ..ctx };
        let mut cursor = node.walk();
        let rest: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| child.id() != name.id())
            .collect();
        for child in rest {
            self.visit(child, inside, depth + 1);
        }
    }

    fn enum_entry(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let mut cursor = node.walk();
        let cases: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "simple_identifier")
            .collect();
        for case in cases {
            self.out.push_symbol(
                self.text(case).to_string(),
                SymbolKind::Constant,
                location(node),
                ctx.parent.map(str::to_string),
            );
        }
    }

    /// The type a call's callee is looked up in, when the source says so
    /// (see [`Walker::receivers`] for the flag).
    fn receiver(&self, callee: Node<'a>, ctx: Ctx<'a>) -> Option<(&'a str, bool)> {
        if callee.kind() == "simple_identifier" {
            return ctx.parent.map(|parent| (parent, true));
        }
        let target = callee.child_by_field_name("target")?;
        match (target.kind(), self.text(target)) {
            ("self_expression", _) | ("simple_identifier", "Self") => {
                ctx.parent.map(|parent| (parent, true))
            }
            // A capitalized name of more than one letter is a type by
            // convention; a single letter is usually a generic parameter.
            ("simple_identifier", name)
                if name.len() > 1 && name.starts_with(char::is_uppercase) =>
            {
                Some((name, false))
            }
            _ => None,
        }
    }

    /// `f(x)` calls `f`; `a.b(x)` calls `b`. Any other callee has no name.
    fn call(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let Some(mut callee) = node.named_child(0) else {
            return;
        };
        // tree-sitter-swift attaches the argument list of `a + b.f()` to the
        // whole sum, so the callee is a binary expression: the call is to its
        // right-hand operand.
        for _ in 0..MAX_TRAVERSAL_DEPTH {
            match callee.child_by_field_name("rhs") {
                Some(rhs) => callee = rhs,
                None => break,
            }
        }
        let name = match callee.kind() {
            "simple_identifier" => Some(self.text(callee)),
            "navigation_expression" => callee
                .child_by_field_name("suffix")
                .and_then(|suffix| suffix.child_by_field_name("suffix"))
                .map(|name| self.text(name)),
            _ => None,
        };
        if let Some(name) = name {
            if let Some((qualifier, must_declare)) = self.receiver(callee, ctx) {
                self.receivers
                    .push((self.out.relation_count(), qualifier, must_declare));
            }
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                name.to_string(),
                location(node),
            );
        }
    }
}

/// `source` with each `*` or `%` that starts a line and is followed by
/// whitespace turned into `+`, or `None` if there is none. Swift reads such a
/// line as a continuation; `tree-sitter-swift` rejects it, though it accepts
/// a leading `+`.
fn mask_leading_operators(source: &str) -> Option<String> {
    let mut masked = String::with_capacity(source.len());
    let mut changed = false;
    for line in source.split_inclusive('\n') {
        let code = line.trim_start_matches([' ', '\t']);
        match code.strip_prefix(['*', '%']) {
            Some(rest) if rest.starts_with(char::is_whitespace) => {
                masked.push_str(&line[..line.len() - code.len()]);
                masked.push('+');
                masked.push_str(rest);
                changed = true;
            }
            _ => masked.push_str(line),
        }
    }
    changed.then_some(masked)
}

/// Whether `node`'s modifiers hold the `@main` attribute.
fn has_main_attribute(node: Node, source: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .filter(|child| child.kind() == "modifiers")
        .any(|modifiers| {
            let mut inner = modifiers.walk();
            let found = modifiers.children(&mut inner).any(|m| {
                m.kind() == "attribute"
                    && m.utf8_text(source.as_bytes())
                        .is_ok_and(|t| t.trim() == "@main")
            });
            found
        });
    found
}

/// The bare type name of `Outer.Inner` or `Foo<Bar>`: what a reader would
/// search for.
fn type_name(text: &str) -> &str {
    let text = text.split('<').next().unwrap_or(text);
    text.rsplit('.').next().unwrap_or(text).trim()
}
