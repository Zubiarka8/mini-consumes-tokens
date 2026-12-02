//! [`TokenSource`] for Objective-C, over the `tree-sitter-objc` 3.0 node
//! kinds. It extends the C token classes of `mct-lang-c` with what
//! Objective-C adds:
//!
//! - **Literals:** `@"…"` strings are `string_literal`; `YES`, `NO` and
//!   `nil` are plain identifiers in the grammar, so they are identifier
//!   tokens here.
//! - **Callables:** every C callable, plus each `method_definition` and
//!   `method_declaration`, named by its whole selector (`setX:y:`) as the
//!   parser names it.
//! - **Roles:** the selector part of a message (`[o run]`) is a callee, the
//!   name of a `method_parameter` a parameter.
//! - **Callable context:** classes, implementations, protocols, methods and
//!   blocks are labeled besides the C constructs.
//! - **Body shape:** a message expression is a call as a C call is.
//!
//! A file holding `typedef NS_ENUM(…)` is tokenized after the same
//! same-length rewrite the parser reads, so line and byte spans agree.

use mct_core::{CallableSpan, ParseError, TokenRole, TokenSource, TokenizedFile};
use mct_lang_c::tokens::{callable as c_callable, span, CLASSES as C_CLASSES};
use mct_tree_sitter::{tokenize_source_with_callables, TokenClasses};
use tree_sitter::Node;

use crate::{ns_enum, selector};

const CLASSES: TokenClasses = TokenClasses {
    parent_roles: &[
        ("function_declarator", "declarator", TokenRole::Declaration),
        ("preproc_function_def", "name", TokenRole::Declaration),
        ("parameter_declaration", "", TokenRole::Parameter),
        ("method_parameter", "", TokenRole::Parameter),
        ("field_expression", "field", TokenRole::Member),
        ("call_expression", "function", TokenRole::Callee),
        ("message_expression", "method", TokenRole::Callee),
    ],
    context_kinds: &[
        ("class_interface", "class"),
        ("class_implementation", "class"),
        ("protocol_declaration", "protocol"),
        ("method_definition", "method"),
        ("block_literal", "block"),
        ("struct_specifier", "struct"),
        ("union_specifier", "union"),
        ("function_definition", "function"),
        ("if_statement", "if"),
        ("for_statement", "for"),
        ("while_statement", "while"),
        ("do_statement", "do"),
        ("switch_statement", "switch"),
        ("case_statement", "case"),
        ("try_statement", "try"),
        ("catch_clause", "catch"),
    ],
    call_kinds: &["call_expression", "message_expression"],
    non_flat_kinds: &[
        "conditional_expression",
        "assignment_expression",
        "block_literal",
    ],
    ..C_CLASSES
};

/// Token source for Objective-C files.
pub struct ObjcTokenSource;

impl TokenSource for ObjcTokenSource {
    fn language_id(&self) -> &'static str {
        "objc"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        let rewritten = ns_enum::rewrite(source);
        tokenize_source_with_callables(
            &tree_sitter_objc::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            rewritten.as_deref().unwrap_or(source),
            callable,
        )
    }
}

/// Methods by selector, then every C callable.
fn callable(node: Node<'_>, source: &str) -> Option<CallableSpan> {
    match node.kind() {
        "method_definition" | "method_declaration" => Some(span(node, selector(source, node))),
        _ => c_callable(node, source),
    }
}
