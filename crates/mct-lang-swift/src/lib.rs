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
//!   `b`. A call names no receiver type: overloads can be inherited or
//!   added from other files, which one file cannot rule out. A `private` or
//!   `fileprivate` declaration (or a member of such an extension) is
//!   file-scoped, so calls in other files never reach it. `import` records an `Imports` relation to the module path.

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
    MAX_TRAVERSAL_DEPTH,
};
mod details;
mod literals;
mod locals;
pub mod tokens;

pub use tokens::SwiftTokenSource;

use mct_tree_sitter::{location, module_location, module_name, parse_tree, ParseBuilder};
use tree_sitter::{Language, Node, Tree};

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
        let tree = parse_tree(&language, file)
            .or_else(|error| continuation_tree(&language, file).ok_or(error))?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
            file_scoped: Vec::new(),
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
                hidden: false,
            },
            0,
        );
        let file_scoped = std::mem::take(&mut walker.file_scoped);
        let mut parsed = walker.out.finish();
        parsed.file_scoped = file_scoped;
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
    /// Inside a `private` or `fileprivate` extension.
    hidden: bool,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
    /// Symbols no other file can name.
    file_scoped: Vec<SymbolId>,
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    /// Records `id` as file-scoped when `node` declares it so.
    fn scope_symbol(&mut self, id: SymbolId, node: Node<'a>, ctx: Ctx<'a>) {
        if ctx.hidden || self.is_private(node) {
            self.file_scoped.push(id);
        }
    }

    /// Whether `node` has a `private` or `fileprivate` modifier.
    /// `private(set)` only narrows the setter.
    fn is_private(&self, node: Node<'a>) -> bool {
        let mut cursor = node.walk();
        let found = node
            .children(&mut cursor)
            .filter(|child| child.kind() == "modifiers")
            .any(|modifiers| {
                let mut inner = modifiers.walk();
                let found = modifiers.children(&mut inner).any(|m| {
                    m.kind() == "visibility_modifier"
                        && matches!(self.text(m), "private" | "fileprivate")
                });
                found
            });
        found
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
                let hidden = self.is_private(node);
                self.body(node, ctx.owner, Some(name), hidden, depth);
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
        self.scope_symbol(id, node, ctx);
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
        self.body(node, id, Some(name), false, depth);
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
        self.scope_symbol(id, node, ctx);
        self.relate_supertypes(node, id, RelationKind::Extends);
        self.body(node, id, Some(name), false, depth);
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
    fn body(
        &mut self,
        node: Node<'a>,
        owner: SymbolId,
        parent: Option<&'a str>,
        hidden: bool,
        depth: u32,
    ) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let inside = Ctx {
            owner,
            parent,
            local: false,
            hidden,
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
        self.scope_symbol(id, node, ctx);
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
            hidden: false,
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
                let id = self.out.push_symbol(
                    self.text(name).to_string(),
                    kind,
                    location(node),
                    ctx.parent.map(str::to_string),
                );
                self.scope_symbol(id, node, ctx);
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
        self.scope_symbol(id, node, ctx);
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
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                name.to_string(),
                location(node),
            );
        }
    }
}

/// A tree for a file whose lines start with the binary `*` or `%`, which
/// Swift reads as a continuation and `tree-sitter-swift` rejects. It accepts
/// `/`, of the same precedence, so those operators are parsed as `/`. Offsets
/// are unchanged and names are still read from the file. A byte the tree does
/// not show to be such an operator (comment, string) is left as written, and
/// a file that still does not parse stays diagnosed.
fn continuation_tree(language: &Language, file: &SourceFile) -> Option<Tree> {
    let mut offsets = Vec::new();
    let mut start = 0;
    for line in file.contents.split_inclusive('\n') {
        let code = line.trim_start_matches([' ', '\t']);
        if code
            .strip_prefix(['*', '%'])
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        {
            offsets.push(start + line.len() - code.len());
        }
        start += line.len();
    }
    let parse = |offsets: &[usize]| {
        let mut contents = file.contents.clone();
        for &at in offsets {
            contents.replace_range(at..=at, "/");
        }
        let relative_path = file.relative_path.clone();
        parse_tree(
            language,
            &SourceFile {
                relative_path,
                contents,
            },
        )
        .ok()
    };
    if offsets.is_empty() {
        return None;
    }
    let tree = parse(&offsets)?;
    let is_operator = |at: &usize| {
        tree.root_node()
            .descendant_for_byte_range(*at, at + 1)
            .is_some_and(|node| {
                node.kind() == "/"
                    && node
                        .parent()
                        .is_some_and(|p| p.kind() == "multiplicative_expression")
            })
    };
    let operators: Vec<usize> = offsets.iter().copied().filter(is_operator).collect();
    if operators.len() == offsets.len() {
        Some(tree)
    } else {
        parse(&operators)
    }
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
