//! [`TokenSource`] for R, over the `tree-sitter-r` 1.3 node kinds (read off
//! the grammar's `node-types.json`):
//!
//! - **Trivia:** comments.
//! - **Literals**, one token each: strings, numbers (`integer`, `float`,
//!   `complex`), `TRUE`, `FALSE`, `NULL`, `NA`, `Inf` and `NaN`.
//! - **Identifiers:** `identifier`. Keywords are every other word leaf;
//!   blocks are braces, which are tokens.
//! - **Callables:** a function bound to a name (`f <- function(…)`, also
//!   `\(x)`), and a function in a class's member list (`add = function(…)`),
//!   named by that name.
//! - **Roles:** a parameter's name is a parameter, the function of a call a
//!   callee and the right side of `$` or `@` a member.
//! - **Callable context:** functions and control flow are labeled.
//! - **Body shape:** a statement is a flat call when it is a call whose
//!   arguments hold no other call or function.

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
        "string", "integer", "float", "complex", "true", "false", "null", "na", "inf", "nan",
    ],
    identifier_kinds: &["identifier"],
    keyword_kinds: &[],
    block_kinds: &[],
    literal_categories: &[
        ("string", LiteralCategory::String),
        ("integer", LiteralCategory::Number),
        ("float", LiteralCategory::Number),
        ("complex", LiteralCategory::Number),
        ("inf", LiteralCategory::Number),
        ("nan", LiteralCategory::Number),
        ("true", LiteralCategory::Boolean),
        ("false", LiteralCategory::Boolean),
        ("null", LiteralCategory::Null),
        ("na", LiteralCategory::Null),
    ],
    interpolated_literal_kinds: &[],
    statement_literal_parents: &[],
    kind_roles: &[],
    primitive_spellings: &[],
    annotation_sites: &[],
    annotation_wrappers: &[],
    type_kinds: &[],
    parent_roles: &[
        ("parameter", "name", TokenRole::Parameter),
        ("call", "function", TokenRole::Callee),
        ("extract_operator", "rhs", TokenRole::Member),
    ],
    role_wrappers: &[],
    decorator_kinds: &[],
    context_kinds: &[
        ("function_definition", "function"),
        ("if_statement", "if"),
        ("for_statement", "for"),
        ("while_statement", "while"),
        ("repeat_statement", "repeat"),
    ],
    expression_statement_kinds: &[],
    call_kinds: &["call"],
    non_flat_kinds: &["function_definition"],
    delimited_argument_kinds: &[],
};

/// Token source for R files.
pub struct RTokenSource;

impl TokenSource for RTokenSource {
    fn language_id(&self) -> &'static str {
        "r"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        tokenize_source_with_callables(
            &tree_sitter_r::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            source,
            callable,
        )
    }
}

/// `name <- function(…) …` (or `->`, `=`), or `name = function(…) …` in a
/// call's argument list: the whole binding, named by `name`.
fn callable(node: Node<'_>, source: &str) -> Option<CallableSpan> {
    let name = match node.kind() {
        "binary_operator" => {
            let operator = node.child_by_field_name("operator")?;
            let (name, value) = match source.get(operator.byte_range())? {
                "<-" | "<<-" | "=" => (
                    node.child_by_field_name("lhs")?,
                    node.child_by_field_name("rhs")?,
                ),
                "->" | "->>" => (
                    node.child_by_field_name("rhs")?,
                    node.child_by_field_name("lhs")?,
                ),
                _ => return None,
            };
            (name.kind() == "identifier" && value.kind() == "function_definition")
                .then_some(name)?
        }
        "argument" => {
            let value = node.child_by_field_name("value")?;
            (value.kind() == "function_definition").then_some(())?;
            node.child_by_field_name("name")?
        }
        _ => return None,
    };
    Some(CallableSpan {
        name: source.get(name.byte_range())?.trim_matches('`').to_string(),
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
