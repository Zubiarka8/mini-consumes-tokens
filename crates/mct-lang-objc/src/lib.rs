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
//! - Annotation macros (`NS_ASSUME_NONNULL_BEGIN`, `NS_SWIFT_NAME(x)`) are
//!   blanked when the file does not parse with them (see `annotations`).
//! - The C++ parser owns `.h`; this one claims a header that has an
//!   Objective-C directive (`@interface`, `#import`). `.mm` is
//!   Objective-C++, which this grammar cannot read.

mod annotations;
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
        readable(&file.contents, |contents| {
            parse_with(
                &SourceFile {
                    relative_path: file.relative_path.clone(),
                    contents: contents.to_string(),
                },
                &tree_sitter_objc::LANGUAGE.into(),
                &[".m", ".h"],
                Some(visit),
            )
        })
    }

    fn shared_extensions(&self) -> &'static [&'static str] {
        &["h"]
    }

    fn claims(&self, file: &SourceFile) -> bool {
        annotations::has_directive(&file.contents)
    }
}

/// Runs `read` on `source` as the grammar can take it: enum macros rewritten
/// and, only if that fails, annotation macros blanked. Both keep every
/// position. The error reported is the last one: what no macro explains.
pub(crate) fn readable<T>(
    source: &str,
    read: impl Fn(&str) -> Result<T, ParseError>,
) -> Result<T, ParseError> {
    let rewritten = ns_enum::rewrite(source);
    let source = rewritten.as_deref().unwrap_or(source);
    read(source).or_else(|_| read(&annotations::blank(source)))
}

fn visit<'a>(walker: &mut Walker<'a>, node: Node<'a>, ctx: Ctx<'a>, depth: u32) -> bool {
    match node.kind() {
        "class_interface" => class_interface(walker, node, ctx, depth),
        "class_implementation" => class_implementation(walker, node, ctx, depth),
        "protocol_declaration" => protocol(walker, node, depth),
        // The class itself, written as a return type: no name to look up.
        "type_identifier" if walker.text(node) == "instancetype" => {}
        "module_import" => module_import(walker, node, ctx),
        "selector_expression" => selector_use(walker, node, ctx),
        "field_expression" => {
            property_use(walker, node, ctx);
            walker.visit_children(node, ctx, depth);
        }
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

fn class_interface<'a>(walker: &mut Walker<'a>, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
    let Some(name) = type_name(walker, node) else {
        return;
    };
    // `@interface Foo (Extras)` and `@interface Foo ()` add to a class
    // declared elsewhere, in this file or in its header.
    let superclass = node.child_by_field_name("superclass");
    let owner = if is_addition(node) {
        ctx.owner
    } else {
        let id = walker
            .out
            .push_symbol(name.to_string(), SymbolKind::Class, location(node), None);
        if let Some(superclass) = superclass {
            relate(walker, id, RelationKind::Extends, superclass);
        }
        id
    };
    let mut cursor = node.walk();
    let adopted: Vec<Node> = node
        .named_children(&mut cursor)
        .filter(|child| {
            // Before the superclass, `<T>` lists the class's type parameters.
            child.kind() == "parameterized_arguments"
                && superclass.is_none_or(|s| child.start_byte() > s.start_byte())
        })
        .collect();
    for list in adopted {
        let mut inner = list.walk();
        let protocols: Vec<Node> = list.named_children(&mut inner).collect();
        for protocol in protocols {
            relate(walker, owner, RelationKind::Implements, protocol);
        }
    }
    // A method this file also defines is one symbol, the definition, which
    // owns the calls in its body; a declaration alone is still indexed.
    let defined = |walker: &Walker<'a>, selector: &str| defines(walker, node, name, selector);
    let inside = Ctx { owner, ..ctx };
    members(walker, node, name, &defined, inside, depth);
}

/// Whether an `@interface` is a category or a class extension: the `(`
/// after the class name, which an extension leaves empty.
fn is_addition(interface: Node) -> bool {
    let mut cursor = interface.walk();
    let found = interface
        .children(&mut cursor)
        .any(|child| child.kind() == "(");
    found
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
        if definition.kind() == "instance_variables" {
            members(walker, definition, name, &|_, _| false, ctx, depth);
        }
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
            && !is_addition(sibling)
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
        signature_types(walker, node, inside, depth);
        walker.visit_body(node, body, inside, depth);
    }
}

/// The types a method writes in its return type and parameters, as
/// references from the method.
fn signature_types<'a>(walker: &mut Walker<'a>, method: Node<'a>, ctx: Ctx<'a>, depth: u32) {
    let mut cursor = method.walk();
    let children: Vec<Node<'a>> = method.named_children(&mut cursor).collect();
    for child in children {
        match child.kind() {
            "method_type" => walker.visit(child, ctx, depth + 1),
            "method_parameter" if depth < MAX_TRAVERSAL_DEPTH => {
                signature_types(walker, child, ctx, depth + 1);
            }
            _ => {}
        }
    }
}

fn protocol<'a>(walker: &mut Walker<'a>, node: Node<'a>, depth: u32) {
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
    let inside = Ctx {
        owner: id,
        local: false,
        parent: None,
    };
    members(walker, node, name, &|_, _| false, inside, depth);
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
    ctx: Ctx<'a>,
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
                signature_types(walker, child, Ctx { owner: id, ..ctx }, level + 1);
            }
            "property_declaration" | "struct_declaration" => {
                fields(walker, child, class);
                walker.visit_children(child, ctx, level + 1);
            }
            "instance_variable"
            | "instance_variables"
            | "qualified_protocol_interface_declaration" => {
                members(walker, child, class, skip, ctx, level + 1);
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

/// `@import Foundation.NSString;` imports the module path as written.
fn module_import(walker: &mut Walker, node: Node, ctx: Ctx) {
    let mut cursor = node.walk();
    let path: Vec<&str> = node
        .children_by_field_name("path", &mut cursor)
        .filter(Node::is_named)
        .map(|part| walker.text(part))
        .collect();
    walker.out.push_relation(
        ctx.owner,
        RelationKind::Imports,
        path.join("."),
        location(node),
    );
}

/// `@selector(tick:)` names a method that runs later: a reference to it.
fn selector_use(walker: &mut Walker, node: Node, ctx: Ctx) {
    let text = walker.text(node);
    let name: String = text
        .split_once('(')
        .map_or("", |(_, rest)| rest)
        .trim_end_matches(')')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    walker
        .out
        .push_relation(ctx.owner, RelationKind::References, name, location(node));
}

/// `self.title` uses the class's own property. Any other receiver's type is
/// unknown, except a capitalized name (`Cache.shared`), a class by
/// convention as in [`message`].
fn property_use(walker: &mut Walker, node: Node, ctx: Ctx) {
    let Some(receiver) = node
        .child_by_field_name("argument")
        .filter(|r| r.kind() == "identifier")
    else {
        return;
    };
    let name = walker.text(receiver);
    let used = if name == "self" {
        node.child_by_field_name("field")
    } else {
        name.starts_with(|c: char| c.is_ascii_uppercase())
            .then_some(receiver)
    };
    if let Some(used) = used {
        let name = walker.text(used).to_string();
        walker
            .out
            .push_relation(ctx.owner, RelationKind::References, name, location(used));
    }
}
