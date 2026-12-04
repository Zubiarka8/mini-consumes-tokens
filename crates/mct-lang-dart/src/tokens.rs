//! [`TokenSource`] for Dart, over the `tree-sitter-dart` 0.3 node kinds
//! (read off the grammar's `node-types.json`):
//!
//! - **Trivia:** line, block and documentation comments.
//! - **Literals**, one token each: every string form (single, double,
//!   triple-quoted and raw), numbers, symbols, `true`, `false` and `null`. A
//!   string holding a `${…}` substitution is walked, so the code inside it is
//!   tokens too.
//! - **Identifiers:** `identifier` and `type_identifier` (a type). Keywords
//!   are every other word leaf; blocks are braces, which are tokens.
//! - **Callables:** top-level functions, methods and local functions, named
//!   by their signature's name.
//! - **Roles:** a signature's name is a declaration, a parameter's name a
//!   parameter, the function of a call a callee and a property a member.
//! - **Callable context:** types, functions, closures and compound
//!   statements are labeled.
//! - **Body shape:** a statement is a flat call when it is a call whose
//!   arguments hold no other call or closure.

use mct_core::{
    CallableSpan, LineRange, LiteralCategory, ParseError, TokenRole, TokenSource, TokenizedFile,
};
use mct_tree_sitter::{tokenize_source_with_callables, TokenClasses};
use tree_sitter::Node;

const CLASSES: TokenClasses = TokenClasses {
    callable_kinds: &[],
    expanded_literal_kinds: &[
        ("string_literal_single_quotes", "template_substitution"),
        ("string_literal_double_quotes", "template_substitution"),
        (
            "string_literal_single_quotes_multiple",
            "template_substitution",
        ),
        (
            "string_literal_double_quotes_multiple",
            "template_substitution",
        ),
    ],
    trivia_kinds: &[
        "comment",
        "documentation_comment",
        "block_comment",
        "documentation_block_comment",
    ],
    literal_kinds: &[
        "string_literal_single_quotes",
        "string_literal_double_quotes",
        "string_literal_single_quotes_multiple",
        "string_literal_double_quotes_multiple",
        "raw_string_literal_single_quotes",
        "raw_string_literal_double_quotes",
        "raw_string_literal_single_quotes_multiple",
        "raw_string_literal_double_quotes_multiple",
        "decimal_integer_literal",
        "decimal_floating_point_literal",
        "hex_integer_literal",
        "symbol_literal",
        "true",
        "false",
        "null_literal",
    ],
    identifier_kinds: &["identifier", "type_identifier"],
    keyword_kinds: &[],
    block_kinds: &[],
    literal_categories: &[
        ("string_literal_single_quotes", LiteralCategory::String),
        ("string_literal_double_quotes", LiteralCategory::String),
        (
            "string_literal_single_quotes_multiple",
            LiteralCategory::String,
        ),
        (
            "string_literal_double_quotes_multiple",
            LiteralCategory::String,
        ),
        ("raw_string_literal_single_quotes", LiteralCategory::String),
        ("raw_string_literal_double_quotes", LiteralCategory::String),
        (
            "raw_string_literal_single_quotes_multiple",
            LiteralCategory::String,
        ),
        (
            "raw_string_literal_double_quotes_multiple",
            LiteralCategory::String,
        ),
        ("decimal_integer_literal", LiteralCategory::Number),
        ("decimal_floating_point_literal", LiteralCategory::Number),
        ("hex_integer_literal", LiteralCategory::Number),
        ("true", LiteralCategory::Boolean),
        ("false", LiteralCategory::Boolean),
        ("null_literal", LiteralCategory::Null),
    ],
    interpolated_literal_kinds: &[
        ("string_literal_single_quotes", "template_substitution"),
        ("string_literal_double_quotes", "template_substitution"),
        (
            "string_literal_single_quotes_multiple",
            "template_substitution",
        ),
        (
            "string_literal_double_quotes_multiple",
            "template_substitution",
        ),
    ],
    statement_literal_parents: &[],
    kind_roles: &[("type_identifier", TokenRole::Type)],
    primitive_spellings: &[],
    annotation_sites: &[],
    annotation_wrappers: &[],
    type_kinds: &[],
    parent_roles: &[
        ("function_signature", "name", TokenRole::Declaration),
        ("formal_parameter", "name", TokenRole::Parameter),
        ("call_expression", "function", TokenRole::Callee),
        ("member_expression", "property", TokenRole::Member),
    ],
    role_wrappers: &[],
    decorator_kinds: &[],
    context_kinds: &[
        ("class_declaration", "class"),
        ("mixin_declaration", "mixin"),
        ("extension_declaration", "extension"),
        ("enum_declaration", "enum"),
        ("method_declaration", "method"),
        ("function_declaration", "function"),
        ("local_function_declaration", "function"),
        ("function_expression", "closure"),
        ("if_statement", "if"),
        ("for_statement", "for"),
        ("while_statement", "while"),
        ("do_statement", "do"),
        ("switch_statement", "switch"),
        ("try_statement", "try"),
        ("catch_clause", "catch"),
    ],
    expression_statement_kinds: &["expression_statement"],
    call_kinds: &["call_expression"],
    non_flat_kinds: &["function_expression", "conditional_expression"],
    delimited_argument_kinds: &[],
};

/// Token source for Dart files.
pub struct DartTokenSource;

impl TokenSource for DartTokenSource {
    fn language_id(&self) -> &'static str {
        "dart"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        tokenize_source_with_callables(
            &tree_sitter_dart::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            source,
            callable,
        )
    }
}

/// A function, method or local function, named by its signature's name and
/// spanning its whole declaration, body included.
fn callable(node: Node<'_>, source: &str) -> Option<CallableSpan> {
    let signature = match node.kind() {
        "function_declaration" | "method_declaration" => node.child_by_field_name("signature"),
        "local_function_declaration" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "function_signature");
            found
        }
        _ => None,
    }?;
    // A method's signature wraps the function, getter or setter signature.
    let inner = if signature.kind() == "method_signature" {
        signature.named_child(0)?
    } else {
        signature
    };
    let name = inner.child_by_field_name("name").or_else(|| {
        let mut cursor = inner.walk();
        let found = inner
            .named_children(&mut cursor)
            .find(|c| c.kind() == "identifier");
        found
    })?;
    Some(CallableSpan {
        name: source.get(name.byte_range())?.to_string(),
        lines: LineRange {
            start: node.start_position().row as u32 + 1,
            end: node.end_position().row as u32 + 1,
        },
        bytes: node.byte_range(),
        decorators: Vec::new(),
        enclosing: Vec::new(),
        body: None,
    })
}
