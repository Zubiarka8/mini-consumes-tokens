//! `LanguageParser` implementation for Objective-C, via `tree-sitter-objc`.
//!
//! Objective-C is C plus classes, protocols and messages, so every C
//! construct goes through the walker of `mct-lang-c`; this crate only
//! handles what Objective-C adds:
//! - `@interface` and `@implementation` give one `Class` (a category adds
//!   members to the class it names and no symbol of its own); the
//!   superclass is `Extends` and each adopted protocol `Implements`.
//! - `@protocol` is an `Interface`; the protocols it adopts are `Extends`.
//! - Methods, properties and instance variables are `Method` and `Field`
//!   symbols of their class. A method is named by its whole selector,
//!   `setX:y:` (colons included), and a message `[o setX:1 y:2]` is a call
//!   to the same selector, so a caller and its callee meet by name.
//! - tree-sitter-objc cannot read `typedef NS_ENUM(T, Name) { … }`: such a
//!   header is rewritten to `enum Name : T` before parsing (see `ns_enum`).
//! - `.h` files are claimed by the C++ parser, and `.mm` is Objective-C++,
//!   which this grammar cannot read: this parser owns only `.m`.

mod details;
mod ns_enum;
pub mod tokens;

pub use tokens::ObjcTokenSource;

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
    MAX_TRAVERSAL_DEPTH,
};
use mct_lang_c::{declarator_name, parse_with, Ctx, Walker};
use mct_tree_sitter::location;
use tree_sitter::Node;

pub struct ObjcParser;

impl LanguageParser for ObjcParser {
    fn language_id(&self) -> &'static str {
        "objc"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["m"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let rewritten = ns_enum::rewrite(&file.contents).map(|contents| SourceFile {
            relative_path: file.relative_path.clone(),
            contents,
        });
        parse_with(
            rewritten.as_ref().unwrap_or(file),
            &tree_sitter_objc::LANGUAGE.into(),
            &[".m"],
            Some(visit),
        )
    }
}

fn visit<'a>(walker: &mut Walker<'a>, node: Node<'a>, ctx: Ctx<'a>, depth: u32) -> bool {
    match node.kind() {
        "class_interface" => class_interface(walker, node),
        "class_implementation" => class_implementation(walker, node, ctx, depth),
        "protocol_declaration" => protocol(walker, node),
        "message_expression" => {
            message(walker, node, ctx);
            walker.visit_children(node, ctx, depth);
        }
        _ => return false,
    }
    true
}

/// The class or protocol name: the first identifier child.
fn type_name<'a>(walker: &Walker<'a>, node: Node<'a>) -> Option<&'a str> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "identifier");
    found.map(|name| walker.text(name))
}

fn class_interface<'a>(walker: &mut Walker<'a>, node: Node<'a>) {
    let Some(name) = type_name(walker, node) else {
        return;
    };
    // `@interface Foo (Extras)` extends a class declared elsewhere.
    if node.child_by_field_name("category").is_none() {
        let id = walker
            .out
            .push_symbol(name.to_string(), SymbolKind::Class, location(node), None);
        if let Some(superclass) = node.child_by_field_name("superclass") {
            relate(walker, id, RelationKind::Extends, superclass);
        }
        let mut cursor = node.walk();
        let adopted: Vec<Node> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "parameterized_arguments")
            .collect();
        for list in adopted {
            let mut inner = list.walk();
            let protocols: Vec<Node> = list.named_children(&mut inner).collect();
            for protocol in protocols {
                relate(walker, id, RelationKind::Implements, protocol);
            }
        }
    }
    // A method this file also defines is one symbol, the definition, which
    // owns the calls in its body; a declaration alone is still indexed.
    let defined = |walker: &Walker<'a>, selector: &str| defines(walker, node, name, selector);
    members(walker, node, name, &defined, 0);
}

fn class_implementation<'a>(walker: &mut Walker<'a>, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
    let Some(name) = type_name(walker, node) else {
        return;
    };
    // The class is declared by its `@interface` when this file has one;
    // otherwise (a class private to a `.m` file) the implementation declares it.
    if node.child_by_field_name("category").is_none() && !has_interface(walker, node, name) {
        walker
            .out
            .push_symbol(name.to_string(), SymbolKind::Class, location(node), None);
    }
    let mut cursor = node.walk();
    let definitions: Vec<Node<'a>> = node.named_children(&mut cursor).collect();
    for definition in definitions {
        if definition.kind() != "implementation_definition" {
            continue;
        }
        let mut inner = definition.walk();
        let items: Vec<Node<'a>> = definition.named_children(&mut inner).collect();
        for item in items {
            if item.kind() == "method_definition" {
                method_definition(walker, item, name, depth);
            } else {
                walker.visit(item, ctx, depth + 1);
            }
        }
    }
}

fn has_interface(walker: &Walker, implementation: Node, name: &str) -> bool {
    let Some(file) = implementation.parent() else {
        return false;
    };
    let mut cursor = file.walk();
    let found = file.named_children(&mut cursor).any(|sibling| {
        sibling.kind() == "class_interface"
            && sibling.child_by_field_name("category").is_none()
            && type_name(walker, sibling) == Some(name)
    });
    found
}

/// Whether an `@implementation` of `class` in this file defines `selector`.
fn defines(walker: &Walker, interface: Node, class: &str, selector_name: &str) -> bool {
    let Some(file) = interface.parent() else {
        return false;
    };
    let mut cursor = file.walk();
    let implementations: Vec<Node> = file
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "class_implementation" && type_name(walker, *n) == Some(class))
        .collect();
    for implementation in implementations {
        let mut inner = implementation.walk();
        let definitions: Vec<Node> = implementation.named_children(&mut inner).collect();
        for definition in definitions {
            let mut items = definition.walk();
            let found = definition.named_children(&mut items).any(|item| {
                item.kind() == "method_definition" && selector(walker.source, item) == selector_name
            });
            if found {
                return true;
            }
        }
    }
    false
}

fn method_definition<'a>(walker: &mut Walker<'a>, node: Node<'a>, class: &str, depth: u32) {
    let id = walker.out.push_symbol(
        selector(walker.source, node),
        SymbolKind::Method,
        location(node),
        Some(class.to_string()),
    );
    walker
        .out
        .push_detail(details::method_detail(node, id, walker.source));
    let mut cursor = node.walk();
    let body: Option<Node<'a>> = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "compound_statement");
    if let Some(body) = body {
        let inside = Ctx {
            owner: id,
            local: true,
            parent: None,
        };
        walker.visit_body(node, body, inside, depth);
    }
}

fn protocol<'a>(walker: &mut Walker<'a>, node: Node<'a>) {
    let Some(name) = type_name(walker, node) else {
        return;
    };
    let id = walker.out.push_symbol(
        name.to_string(),
        SymbolKind::Interface,
        location(node),
        None,
    );
    let mut cursor = node.walk();
    let parents: Vec<Node> = node
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "protocol_reference_list")
        .collect();
    for list in parents {
        let mut inner = list.walk();
        let names: Vec<Node> = list.named_children(&mut inner).collect();
        for parent in names {
            relate(walker, id, RelationKind::Extends, parent);
        }
    }
    members(walker, node, name, &|_, _| false, 0);
}

fn relate(walker: &mut Walker, from: SymbolId, kind: RelationKind, target: Node) {
    let name = walker.text(target).to_string();
    walker.out.push_relation(from, kind, name, location(target));
}

/// Methods, properties and instance variables listed in an `@interface` or
/// `@protocol`, also inside its `{ … }` ivar block and `@optional` section.
fn members<'a>(
    walker: &mut Walker<'a>,
    container: Node<'a>,
    class: &str,
    skip: &dyn Fn(&Walker<'a>, &str) -> bool,
    level: u32,
) {
    if level >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    let mut cursor = container.walk();
    let children: Vec<Node<'a>> = container.named_children(&mut cursor).collect();
    for child in children {
        match child.kind() {
            "method_declaration" => {
                let name = selector(walker.source, child);
                if skip(walker, &name) {
                    continue;
                }
                let id = walker.out.push_symbol(
                    name,
                    SymbolKind::Method,
                    location(child),
                    Some(class.to_string()),
                );
                walker
                    .out
                    .push_detail(details::method_detail(child, id, walker.source));
            }
            "property_declaration" | "struct_declaration" => fields(walker, child, class),
            "instance_variable"
            | "instance_variables"
            | "qualified_protocol_interface_declaration" => {
                members(walker, child, class, skip, level + 1);
            }
            _ => {}
        }
    }
}

/// The names a property or ivar declaration declares, as `Field`s.
fn fields<'a>(walker: &mut Walker<'a>, node: Node<'a>, class: &str) {
    let mut cursor = node.walk();
    let direct: Vec<Node<'a>> = node.named_children(&mut cursor).collect();
    for child in direct {
        match child.kind() {
            "struct_declaration" => fields(walker, child, class),
            "struct_declarator" => {
                if let Some(name) = declarator_name(child) {
                    walker.out.push_symbol(
                        walker.text(name).to_string(),
                        SymbolKind::Field,
                        location(node),
                        Some(class.to_string()),
                    );
                }
            }
            _ => {}
        }
    }
}

/// The selector of a method declaration or definition: its keyword parts,
/// each followed by `:` when it takes an argument (`setX:y:`, `shared`).
pub(crate) fn selector(source: &str, node: Node) -> String {
    let mut selector = String::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "identifier" => {
                selector.push_str(source.get(child.byte_range()).unwrap_or_default());
            }
            "method_parameter" => selector.push(':'),
            _ => {}
        }
    }
    selector
}

/// `[receiver setX:1 y:2]` is a call to the selector `setX:y:`. A
/// receiver written as a capitalized bare name (`[Logger flush]`) is a class
/// by convention, so it is also a `References` to that class.
fn message(walker: &mut Walker, node: Node, ctx: Ctx) {
    if let Some(receiver) = node.child_by_field_name("receiver").filter(|r| {
        r.kind() == "identifier"
            && walker
                .text(*r)
                .starts_with(|c: char| c.is_ascii_uppercase())
    }) {
        let name = walker.text(receiver).to_string();
        walker.out.push_relation(
            ctx.owner,
            RelationKind::References,
            name,
            location(receiver),
        );
    }
    let mut selector = String::new();
    let mut awaiting_argument = false;
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            let child = cursor.node();
            if cursor.field_name() == Some("method") {
                selector.push_str(walker.text(child));
                awaiting_argument = true;
            } else if child.is_named() && awaiting_argument {
                selector.push(':');
                awaiting_argument = false;
            }
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
    walker
        .out
        .push_relation(ctx.owner, RelationKind::Calls, selector, location(node));
}
