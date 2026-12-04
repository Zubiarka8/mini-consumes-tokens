//! [`TokenSource`] for Ruby, over the `tree-sitter-ruby` 0.23 node kinds
//! (read off the grammar's `node-types.json`):
//!
//! - **Trivia:** `comment` and the text after `__END__` (`uninterpreted`).
//! - **Literals**, one token each: strings (`string`, `bare_string`,
//!   `chained_string`, `subshell`, heredocs), symbols, numbers, `regex`,
//!   `character`, `true`, `false` and `nil`. A string or symbol holding an
//!   `#{…}` interpolation is walked, so the code inside it is tokens too.
//! - **Identifiers:** locals and methods (`identifier`), `constant`s and
//!   `@x`, `@@x` and `$x` variables. Keywords are every other word leaf;
//!   blocks are delimited by `do`/`end` and braces, which are tokens.
//! - **Callables:** `method` and `singleton_method`, named as the parser
//!   names them.
//! - **Roles:** a `def` name is a declaration, the names in a parameter
//!   list are parameters, and the `method` of a call is a callee.
//! - **Callable context:** classes, modules, `class << self`, methods and
//!   compound statements are labeled.
//! - **Body shape:** a statement is a flat call when it is a `call` whose
//!   arguments hold no other call, block or lambda.

use mct_core::{LiteralCategory, ParseError, TokenRole, TokenSource, TokenizedFile};
use mct_tree_sitter::{tokenize_source, TokenClasses};

const CLASSES: TokenClasses = TokenClasses {
    callable_kinds: &["method", "singleton_method"],
    expanded_literal_kinds: &[
        ("string", "interpolation"),
        ("delimited_symbol", "interpolation"),
        ("subshell", "interpolation"),
        ("heredoc_body", "interpolation"),
        ("regex", "interpolation"),
    ],
    trivia_kinds: &["comment", "uninterpreted"],
    literal_kinds: &[
        "string",
        "bare_string",
        "chained_string",
        "subshell",
        "heredoc_beginning",
        "heredoc_body",
        "string_array",
        "symbol_array",
        "simple_symbol",
        "delimited_symbol",
        "hash_key_symbol",
        "bare_symbol",
        "integer",
        "float",
        "rational",
        "complex",
        "regex",
        "character",
        "true",
        "false",
        "nil",
    ],
    identifier_kinds: &[
        "identifier",
        "constant",
        "instance_variable",
        "class_variable",
        "global_variable",
    ],
    keyword_kinds: &[],
    block_kinds: &[],
    literal_categories: &[
        ("string", LiteralCategory::String),
        ("bare_string", LiteralCategory::String),
        ("chained_string", LiteralCategory::String),
        ("subshell", LiteralCategory::String),
        ("heredoc_beginning", LiteralCategory::String),
        ("heredoc_body", LiteralCategory::String),
        ("string_content", LiteralCategory::String),
        ("escape_sequence", LiteralCategory::String),
        ("integer", LiteralCategory::Number),
        ("float", LiteralCategory::Number),
        ("rational", LiteralCategory::Number),
        ("complex", LiteralCategory::Number),
        ("true", LiteralCategory::Boolean),
        ("false", LiteralCategory::Boolean),
        ("nil", LiteralCategory::Null),
        ("character", LiteralCategory::Character),
    ],
    interpolated_literal_kinds: &[
        ("string", "interpolation"),
        ("heredoc_body", "interpolation"),
    ],
    statement_literal_parents: &[],
    kind_roles: &[],
    primitive_spellings: &[],
    annotation_sites: &[],
    annotation_wrappers: &[],
    type_kinds: &[],
    parent_roles: &[
        ("method", "name", TokenRole::Declaration),
        ("singleton_method", "name", TokenRole::Declaration),
        ("method_parameters", "", TokenRole::Parameter),
        ("lambda_parameters", "", TokenRole::Parameter),
        ("block_parameters", "", TokenRole::Parameter),
        ("optional_parameter", "name", TokenRole::Parameter),
        ("keyword_parameter", "name", TokenRole::Parameter),
        ("splat_parameter", "name", TokenRole::Parameter),
        ("hash_splat_parameter", "name", TokenRole::Parameter),
        ("block_parameter", "name", TokenRole::Parameter),
        ("call", "method", TokenRole::Callee),
    ],
    role_wrappers: &[],
    decorator_kinds: &[],
    context_kinds: &[
        ("class", "class"),
        ("module", "module"),
        ("singleton_class", "class"),
        ("method", "method"),
        ("singleton_method", "method"),
        ("if", "if"),
        ("unless", "unless"),
        ("while", "while"),
        ("until", "until"),
        ("for", "for"),
        ("case", "case"),
        ("when", "when"),
        ("begin", "begin"),
        ("rescue", "rescue"),
        ("block", "block"),
        ("do_block", "block"),
    ],
    expression_statement_kinds: &[],
    call_kinds: &["call"],
    non_flat_kinds: &["block", "do_block", "lambda", "conditional"],
    delimited_argument_kinds: &[],
};

/// Token source for Ruby files.
pub struct RubyTokenSource;

impl TokenSource for RubyTokenSource {
    fn language_id(&self) -> &'static str {
        "ruby"
    }

    fn tokenize(&self, relative_path: &str, source: &str) -> Result<TokenizedFile, ParseError> {
        tokenize_source(
            &tree_sitter_ruby::LANGUAGE.into(),
            &CLASSES,
            relative_path,
            source,
        )
    }
}
