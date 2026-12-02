//! [`TokenSource`] for C, over the `tree-sitter-c` 0.24 node kinds (read off
//! its `node-types.json`):
//!
//! - **Trivia:** `comment`.
//! - **Literals**, one token each: `string_literal`, `concatenated_string`,
//!   `char_literal`, `number_literal`, `true`, `false` and `null`.
//! - **Identifiers:** `identifier`, `field_identifier`, `type_identifier`
//!   and `statement_identifier`. Keywords are every other alphabetic leaf,
//!   so primitive types (`int`) are keywords.
//! - **Blocks:** none. Braces are tokens of their own.
//! - **Callables**, each with the exact span and name of the symbol the
//!   parser indexes for it: a `function_definition`; a prototype
//!   (`int total(void);`) outside a function body, over the whole
//!   declaration and named by its first function declarator; and a
//!   function-like macro (`preproc_function_def`, by its `name` field).
//! - **Roles** (syntactic only): the name in a `function_declarator` is a
//!   declaration; a name in a `parameter_declaration` (through `*`) is a
//!   parameter; the `field` of a field expression is a member; the bare
//!   `function` of a call is a callee; a `type_identifier` is a type.
//! - **Literal categories:** strings and characters, numbers, booleans,
//!   `NULL`.
//! - **Callable context:** enclosing structs, unions, functions and
//!   compound statements are labeled.
//! - **Body shape:** a statement is a flat call when it is an
//!   `expression_statement` holding only a `call_expression` whose subtree
//!   has no other call, conditional or assignment.
//!
//! Objective-C reuses [`CLASSES`] and [`callable`] for the C it contains.

use mct_core::{
    CallableSpan, LineRange, LiteralCategory, ParseError, TokenRole, TokenSource, TokenizedFile,
};
use mct_tree_sitter::{tokenize_source_with_callables, TokenClasses};
use tree_sitter::Node;

use crate::{declarator_name, is_prototype};

pub const CLASSES: TokenClasses = TokenClasses {
    callable_kinds: &["preproc_function_def"],
    expanded_literal_kinds: &[],
    trivia_kinds: &["comment"],
    literal_kinds: &[
        "string_literal",
        "concatenated_string",
        "char_literal",
        "number_literal",
        "true",
        "false",
        "null",
    ],
    identifier_kinds: &[
        "identifier",
        "field_identifier",
        "type_identifier",
        "statement_identifier",
    ],
    keyword_kinds: &[],
    block_kinds: &[],
    literal_categories: &[
        ("string_literal", LiteralCategory::String),
        ("concatenated_string", LiteralCategory::String),
        ("char_literal", LiteralCategory::String),
        ("number_literal", LiteralCategory::Number),
        ("true", LiteralCategory::Boolean),
        ("false", LiteralCategory::Boolean),
        ("null", LiteralCategory::Null),
    ],
    interpolated_literal_kinds: &[],
    statement_literal_parents: &[],
    kind_roles: &[("type_identifier", TokenRole::Type)],
    primitive_spellings: &[],
    annotation_sites: &[],
    annotation_wrappers: &[],
    type_kinds: &[],
    parent_roles: &[
        ("function_declarator", "declarator", TokenRole::Declaration),
        ("preproc_function_def", "name", TokenRole::Declaration),
        ("parameter_declaration", "", TokenRole::Parameter),
        ("field_expression", "field", TokenRole::Member),
        ("call_expression", "function", TokenRole::Callee),
    ],
    role_wrappers: &["pointer_declarator"],
    decorator_kinds: &[],
    context_kinds: &[
        ("struct_specifier", "struct"),
        ("union_specifier", "union"),
        ("function_definition", "function"),
        ("if_statement", "if"),
        ("for_statement", "for"),
        ("while_statement", "while"),
        ("do_statement", "do"),
        ("switch_statement", "switch"),
        ("case_statement", "case"),
    ],
    expression_statement_kinds: &["expression_statement"],
    call_kinds: &["call_expression"],
    non_flat_kinds: &["conditional_expression", "assignment_expression"],
    delimited_argument_kinds: &[],
};

/// Token source for C files.
pub struct CTokenSource;

impl TokenSource for CTokenSource {
    fn language_id(&self) -> &'static str {
        "c"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        tokenize_source_with_callables(
            &tree_sitter_c::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            source,
            callable,
        )
    }
}

/// Function definitions and file-scope prototypes, named as the parser
/// names them (see the module docs).
pub fn callable(node: Node<'_>, source: &str) -> Option<CallableSpan> {
    let name = match node.kind() {
        "function_definition" => node
            .child_by_field_name("declarator")
            .and_then(declarator_name)?,
        "declaration" if !in_function_body(node) => {
            let mut cursor = node.walk();
            let declarators: Vec<Node<'_>> = node
                .children_by_field_name("declarator", &mut cursor)
                .collect();
            declarators.into_iter().find_map(|d| {
                let target = match d.kind() {
                    "init_declarator" => d.child_by_field_name("declarator")?,
                    _ => d,
                };
                is_prototype(target)
                    .then(|| declarator_name(target))
                    .flatten()
            })?
        }
        _ => return None,
    };
    Some(span(node, source.get(name.byte_range())?.to_string()))
}

/// The callable span of `node`, named `name`.
pub fn span(node: Node<'_>, name: String) -> CallableSpan {
    CallableSpan {
        name,
        lines: LineRange {
            start: node.start_position().row as u32 + 1,
            end: node.end_position().row as u32 + 1,
        },
        bytes: node.byte_range(),
        decorators: Vec::new(),
        enclosing: Vec::new(),
        body: None,
    }
}

/// Whether a function or Objective-C method body encloses `node`, where the
/// parser indexes no declaration.
fn in_function_body(node: Node<'_>) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if matches!(ancestor.kind(), "function_definition" | "method_definition") {
            return true;
        }
        current = ancestor.parent();
    }
    false
}
