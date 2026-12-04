//! [`TokenSource`] for Solidity, over the `tree-sitter-solidity` 1.2 node
//! kinds (read off the grammar's `node-types.json`):
//!
//! - **Trivia:** comments.
//! - **Literals**, one token each: strings (`unicode"…"` and `hex"…"`
//!   included), numbers, `true` and `false`.
//! - **Identifiers:** `identifier`; a `primitive_type` (`uint256`, `address`)
//!   is a type. Keywords are every other word leaf; blocks are braces,
//!   which are tokens.
//! - **Callables:** functions, modifiers, constructors and
//!   `fallback`/`receive`, named as the parser names them.
//! - **Roles:** a declaration's name is a declaration, a parameter's name a
//!   parameter, the function of a call a callee and a property a member.
//! - **Callable context:** contracts, interfaces, libraries, callables and
//!   control flow are labeled.
//! - **Body shape:** a statement is a flat call when it is a call whose
//!   arguments hold no other call.

use mct_core::{
    CallableSpan, LineRange, LiteralCategory, ParseError, TokenRole, TokenSource, TokenizedFile,
};
use mct_tree_sitter::{tokenize_source_with_callables, TokenClasses};
use tree_sitter::Node;

const CLASSES: TokenClasses = TokenClasses {
    callable_kinds: &[],
    expanded_literal_kinds: &[],
    trivia_kinds: &["comment"],
    literal_kinds: &[
        "string",
        "hex_string_literal",
        "unicode_string_literal",
        "number_literal",
        "true",
        "false",
    ],
    identifier_kinds: &["identifier"],
    keyword_kinds: &[],
    block_kinds: &[],
    literal_categories: &[
        ("string", LiteralCategory::String),
        ("hex_string_literal", LiteralCategory::String),
        ("unicode_string_literal", LiteralCategory::String),
        ("number_literal", LiteralCategory::Number),
        ("true", LiteralCategory::Boolean),
        ("false", LiteralCategory::Boolean),
    ],
    interpolated_literal_kinds: &[],
    statement_literal_parents: &[],
    kind_roles: &[("primitive_type", TokenRole::Type)],
    primitive_spellings: &[],
    annotation_sites: &[],
    annotation_wrappers: &[],
    type_kinds: &[],
    parent_roles: &[
        ("function_definition", "name", TokenRole::Declaration),
        ("modifier_definition", "name", TokenRole::Declaration),
        ("parameter", "name", TokenRole::Parameter),
        ("call_expression", "function", TokenRole::Callee),
        ("member_expression", "property", TokenRole::Member),
    ],
    role_wrappers: &[],
    decorator_kinds: &[],
    context_kinds: &[
        ("contract_declaration", "contract"),
        ("interface_declaration", "interface"),
        ("library_declaration", "library"),
        ("function_definition", "function"),
        ("modifier_definition", "modifier"),
        ("constructor_definition", "constructor"),
        ("fallback_receive_definition", "function"),
        ("if_statement", "if"),
        ("for_statement", "for"),
        ("while_statement", "while"),
        ("do_while_statement", "do"),
        ("try_statement", "try"),
        ("catch_clause", "catch"),
        ("unchecked", "unchecked"),
        ("assembly_statement", "assembly"),
    ],
    expression_statement_kinds: &["expression_statement"],
    call_kinds: &["call_expression"],
    non_flat_kinds: &["ternary_expression"],
    delimited_argument_kinds: &[],
};

/// Token source for Solidity files.
pub struct SolidityTokenSource;

impl TokenSource for SolidityTokenSource {
    fn language_id(&self) -> &'static str {
        "solidity"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        tokenize_source_with_callables(
            &tree_sitter_solidity::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            source,
            callable,
        )
    }
}

/// A function, modifier, constructor or `fallback`/`receive`, spanning its
/// whole declaration, body included.
fn callable(node: Node<'_>, source: &str) -> Option<CallableSpan> {
    let name = match node.kind() {
        "function_definition" | "modifier_definition" => {
            let name = node.child_by_field_name("name")?;
            source.get(name.byte_range())?.to_string()
        }
        "constructor_definition" => "constructor".to_string(),
        "fallback_receive_definition" => crate::fallback_or_receive(node, source).to_string(),
        _ => return None,
    };
    Some(CallableSpan {
        name,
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
