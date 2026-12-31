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
//! - The C++ parser owns `.h`; this one claims a header with an
//!   Objective-C directive (`@interface`) or framework, and tries one with
//!   any other `#import` that C++ cannot read (see `annotations::claim`).
//!   `.mm` is Objective-C++, which this grammar cannot read.

mod annotations;
mod details;
mod ns_enum;
pub mod tokens;

pub use tokens::ObjcTokenSource;

use mct_core::{
    resolve_reference_path, Claim, LanguageParser, ParseError, ParsedFile, RelationKind,
    RelationTarget, SourceFile, SymbolId, SymbolKind, MAX_TRAVERSAL_DEPTH,
};
use mct_lang_c::{declarator_name, parse_with, Ctx, Walker};
use mct_tree_sitter::{location, module_name};
use tree_sitter::Node;

/// Stripped from a file name to name its module.
const SUFFIXES: &[&str] = &[".m", ".h"];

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
                SUFFIXES,
                Some(visit),
            )
        })
    }

    fn shared_extensions(&self) -> &'static [&'static str] {
        &["h"]
    }

    fn claims(&self, file: &SourceFile) -> Claim {
        annotations::claim(&file.contents)
    }
}

/// Runs `read` on `source` as the grammar can take it: enum macros rewritten
/// and, only if that fails, annotation macros blanked, then one branch of
/// each `#if` kept. All keep every position. The error reported is the
/// second one: what no macro explains, in the code as written.
pub(crate) fn readable<T>(
    source: &str,
    read: impl Fn(&str) -> Result<T, ParseError>,
) -> Result<T, ParseError> {
    let rewritten = ns_enum::rewrite(source);
    let source = rewritten.as_deref().unwrap_or(source);
    if let Ok(parsed) = read(source) {
        return Ok(parsed);
    }
    let blanked = annotations::blank(source);
    read(&blanked).or_else(|error| {
        annotations::one_branch(&blanked)
            .and_then(|branch| read(&branch).ok())
            .ok_or(error)
    })
}

/// Whether `node` is an annotation the grammar reads as a name: the `nonnull`
/// of `(nonnull X *)` in a method, or the `noescape` of
/// `__attribute__((noescape))`. None of these words is reserved, so anywhere
/// else, `cleanup(noescape)` included, it names a declaration.
fn is_annotation(word: &str, node: Node) -> bool {
    let nullability = matches!(word, "nonnull" | "nullable" | "null_unspecified");
    if !nullability && word != "noescape" {
        return false;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    let owner = parent.parent().map(|n| n.kind());
    match parent.kind() {
        "argument_list" => owner == Some("attribute_specifier"),
        // Only what leads the type, alone or after `inout` and the like.
        "type_name" => {
            nullability
                && owner == Some("method_type")
                && node
                    .prev_named_sibling()
                    .is_none_or(|n| n.kind() == "protocol_qualifier")
        }
        _ => false,
    }
}

fn visit<'a>(walker: &mut Walker<'a>, node: Node<'a>, ctx: Ctx<'a>, depth: u32) -> bool {
    match node.kind() {
        "class_interface" => class_interface(walker, node, ctx, depth),
        "class_implementation" => class_implementation(walker, node, ctx, depth),
        "protocol_declaration" => protocol(walker, node, depth),
        // The class itself, written as a return type: no name to look up.
        "type_identifier" if walker.text(node) == "instancetype" => {}
        "type_identifier" | "identifier" if is_annotation(walker.text(node), node) => {}
        "preproc_include" => {
            header_import(walker, node, ctx);
            // The import as written is recorded as C's `#include` is.
            return false;
        }
        // `#if X`, then `else if (a) { … }`: read as a function named `if`.
        // C has no nested functions, so this is only its body.
        "function_definition" if ctx.local => {
            if let Some(body) = node.child_by_field_name("body") {
                walker.visit_children(body, ctx, depth + 1);
            }
        }
        "module_import" => module_import(walker, node, ctx),
        "selector_expression" => selector_use(walker, node, ctx),
        // `id<P>` and `@protocol(P)`, which the grammar reads as a call.
        "protocol_reference_list" => protocol_uses(walker, node, ctx),
        "call_expression" if is_protocol_expression(walker, node) => {
            if let Some(names) = node.child_by_field_name("arguments") {
                protocol_uses(walker, names, ctx);
            }
        }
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
    let defined = |walker: &Walker<'a>, method: Node| defines(walker, node, name, method);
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
    implementation_items(walker, node, name, ctx, depth);
}

/// What an `@implementation` holds, also inside its `#if` blocks.
fn implementation_items<'a>(
    walker: &mut Walker<'a>,
    container: Node<'a>,
    class: &str,
    ctx: Ctx<'a>,
    depth: u32,
) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    let mut cursor = container.walk();
    let items: Vec<Node<'a>> = container.named_children(&mut cursor).collect();
    for item in items {
        match item.kind() {
            "instance_variables" => {
                members(walker, item, class, &|_, _| false, ctx, depth + 1);
            }
            "method_definition" => method_definition(walker, item, class, depth),
            "implementation_definition" => {
                implementation_items(walker, item, class, ctx, depth + 1);
            }
            kind if is_conditional(kind) => {
                implementation_items(walker, item, class, ctx, depth + 1);
            }
            // The class's own name and superclass are no use of them.
            _ if container.kind() == "class_implementation" => {}
            _ => walker.visit(item, ctx, depth + 1),
        }
    }
}

fn is_conditional(kind: &str) -> bool {
    matches!(
        kind,
        "preproc_if" | "preproc_ifdef" | "preproc_elif" | "preproc_elifdef" | "preproc_else"
    )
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

/// Whether an `@implementation` of `class` in this file defines the method
/// `declaration` declares: the same selector, both `+` or both `-`.
fn defines(walker: &Walker, interface: Node, class: &str, declaration: Node) -> bool {
    let Some(file) = interface.parent() else {
        return false;
    };
    let mut cursor = file.walk();
    let implementations: Vec<Node> = file
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "class_implementation" && type_name(walker, *n) == Some(class))
        .collect();
    let method = (
        selector(walker.source, declaration),
        is_class_method(declaration),
    );
    implementations
        .into_iter()
        .any(|implementation| holds_method(walker, implementation, &method, 0))
}

/// `+ (void)run`, which a message to the class calls; `- (void)run` is
/// another method, called on an instance.
pub(crate) fn is_class_method(method: Node) -> bool {
    method.child(0).is_some_and(|sign| sign.kind() == "+")
}

fn holds_method(walker: &Walker, container: Node, method: &(String, bool), level: u32) -> bool {
    let mut cursor = container.walk();
    let found = level < MAX_TRAVERSAL_DEPTH
        && container
            .named_children(&mut cursor)
            .any(|item| match item.kind() {
                "method_definition" => {
                    is_class_method(item) == method.1 && selector(walker.source, item) == method.0
                }
                kind if kind == "implementation_definition" || is_conditional(kind) => {
                    holds_method(walker, item, method, level + 1)
                }
                _ => false,
            });
    found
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
    skip: &dyn Fn(&Walker<'a>, Node) -> bool,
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
                if skip(walker, child) {
                    continue;
                }
                let id = walker.out.push_symbol(
                    selector(walker.source, child),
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
            kind if is_conditional(kind) => {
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

/// `#import "Views/Cell.h"` depends on that file next to the importing one,
/// where the compiler looks first: an `Imports` relation to its module,
/// pinned to the path so `Cell.h` is never confused with `Cell.m`. A header
/// found only through a search path or an Xcode header map stays unresolved.
fn header_import(walker: &mut Walker, node: Node, ctx: Ctx) {
    let Some(spec) = node
        .child_by_field_name("path")
        .and_then(|path| walker.text(path).strip_prefix('"')?.strip_suffix('"'))
    else {
        return;
    };
    let Some(path) = resolve_reference_path(walker.path, &format!("./{spec}")) else {
        return;
    };
    let name = module_name(&path, SUFFIXES);
    if name.is_empty() {
        return;
    }
    let relation = walker.out.relation_count();
    walker
        .out
        .push_relation(ctx.owner, RelationKind::Imports, name, location(node));
    walker.out.push_target(RelationTarget {
        relation,
        path: Some(path),
        kind: Some(SymbolKind::Module),
        ..Default::default()
    });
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

fn is_protocol_expression(walker: &Walker, call: Node) -> bool {
    call.parent().is_some_and(|p| p.kind() == "at_expression")
        && call
            .child_by_field_name("function")
            .is_some_and(|f| walker.text(f) == "protocol")
}

fn protocol_uses(walker: &mut Walker, names: Node, ctx: Ctx) {
    let mut cursor = names.walk();
    let protocols: Vec<Node> = names
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "identifier")
        .collect();
    for protocol in protocols {
        relate(walker, ctx.owner, RelationKind::References, protocol);
    }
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
