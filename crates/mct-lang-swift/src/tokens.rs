//! [`TokenSource`] for Swift, over the `tree-sitter-swift` 0.7 node kinds
//! (read off its `node-types.json`):
//!
//! - **Trivia:** `comment` and `multiline_comment`.
//! - **Literals**, one token each: line, multi-line, raw and regex strings,
//!   integer (decimal, hex, octal, binary) and real numbers, and
//!   `boolean_literal`. `nil` is a keyword leaf.
//! - **Identifiers:** `simple_identifier` and `type_identifier`. Keywords
//!   are every other alphabetic leaf.
//! - **Blocks:** none. Braces are tokens of their own.
//! - **Callables**, each with the exact span and name of the symbol the
//!   parser indexes for it: `function_declaration` and
//!   `protocol_function_declaration` by their `name`, and
//!   `init_declaration`, `deinit_declaration` and `subscript_declaration`
//!   as `init`, `deinit` and `subscript`. Attributes sit in the
//!   declaration's `modifiers`, inside the span.
//! - **Roles** (syntactic only): a function's name is a declaration, a
//!   `parameter`'s names are parameters, a `type_identifier` is a type, the
//!   member after `.` is a member.
//! - **Literal categories:** strings (interpolated when they hold an
//!   `interpolated_expression`), numbers, booleans.
//! - **Callable context:** enclosing types (`class`, `struct`, `enum`,
//!   `extension` and `actor` share `class_declaration`), protocols,
//!   functions, closures and control statements are labeled.
//! - **Body shape:** not reported. A `function_body` holds one `statements`
//!   node, so the shared reader, which counts a body's direct children,
//!   would see one statement in every function.

use mct_core::{
    CallableSpan, LineRange, LiteralCategory, ParseError, TokenRole, TokenSource, TokenizedFile,
};
use mct_tree_sitter::{tokenize_source_with_callables, TokenClasses};
use tree_sitter::Node;

const CLASSES: TokenClasses = TokenClasses {
    callable_kinds: &["function_declaration", "protocol_function_declaration"],
    expanded_literal_kinds: &[],
    trivia_kinds: &["comment", "multiline_comment"],
    literal_kinds: &[
        "line_string_literal",
        "multi_line_string_literal",
        "raw_string_literal",
        "regex_literal",
        "integer_literal",
        "hex_literal",
        "oct_literal",
        "bin_literal",
        "real_literal",
        "boolean_literal",
    ],
    identifier_kinds: &["simple_identifier", "type_identifier"],
    keyword_kinds: &[],
    block_kinds: &[],
    literal_categories: &[
        ("line_string_literal", LiteralCategory::String),
        ("multi_line_string_literal", LiteralCategory::String),
        ("raw_string_literal", LiteralCategory::String),
        ("regex_literal", LiteralCategory::String),
        ("integer_literal", LiteralCategory::Number),
        ("hex_literal", LiteralCategory::Number),
        ("oct_literal", LiteralCategory::Number),
        ("bin_literal", LiteralCategory::Number),
        ("real_literal", LiteralCategory::Number),
        ("boolean_literal", LiteralCategory::Boolean),
    ],
    interpolated_literal_kinds: &[
        ("line_string_literal", "interpolated_expression"),
        ("multi_line_string_literal", "interpolated_expression"),
    ],
    statement_literal_parents: &[],
    kind_roles: &[("type_identifier", TokenRole::Type)],
    primitive_spellings: &[],
    annotation_sites: &[],
    annotation_wrappers: &[],
    type_kinds: &[],
    parent_roles: &[
        ("function_declaration", "name", TokenRole::Declaration),
        (
            "protocol_function_declaration",
            "name",
            TokenRole::Declaration,
        ),
        ("parameter", "", TokenRole::Parameter),
        ("navigation_suffix", "suffix", TokenRole::Member),
    ],
    role_wrappers: &[],
    decorator_kinds: &[],
    context_kinds: &[
        ("class_declaration", "type"),
        ("protocol_declaration", "protocol"),
        ("function_declaration", "function"),
        ("init_declaration", "init"),
        ("lambda_literal", "closure"),
        ("if_statement", "if"),
        ("guard_statement", "guard"),
        ("for_statement", "for"),
        ("while_statement", "while"),
        ("repeat_while_statement", "repeat"),
        ("switch_statement", "switch"),
        ("do_statement", "do"),
        ("catch_block", "catch"),
    ],
    expression_statement_kinds: &[],
    call_kinds: &[],
    non_flat_kinds: &[],
    delimited_argument_kinds: &[],
};

/// Token source for Swift files.
pub struct SwiftTokenSource;

impl TokenSource for SwiftTokenSource {
    fn language_id(&self) -> &'static str {
        "swift"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        tokenize_source_with_callables(
            &tree_sitter_swift::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            source,
            callable,
        )
    }
}

/// Initializers, deinitializers and subscripts, which have no `name`.
fn callable(node: Node<'_>, _source: &str) -> Option<CallableSpan> {
    let name = match node.kind() {
        "init_declaration" => "init",
        "deinit_declaration" => "deinit",
        "subscript_declaration" => "subscript",
        _ => return None,
    };
    Some(CallableSpan {
        name: name.to_string(),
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
