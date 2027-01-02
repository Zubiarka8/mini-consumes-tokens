//! Core domain model and the `LanguageParser` plugin trait.
//!
//! This crate is intentionally language-agnostic and storage-agnostic: it knows
//! nothing about tree-sitter grammars, SQLite, or MCP. Adding support for a new
//! language means implementing [`LanguageParser`] in a new crate and registering
//! it with a [`LanguageRegistry`] — no changes here.

mod detail;
mod error;
mod join_point;
mod literal;
mod qualified;
mod reference_path;
mod registry;
mod symbol;
mod tokens;

pub use detail::{
    Modifier, Parameter, ParameterKind, Provenance, SymbolDetail, TypeText, Visibility,
    MAX_DEFAULT_BYTES, MAX_SIGNATURE_BYTES, MAX_TYPE_BYTES,
};
pub use error::ParseError;
pub use join_point::{
    http_endpoint, http_use_endpoint, resolve_routes, JoinKind, JoinPoint, JoinRole, NamedRoute,
};
pub use literal::{
    prose_literal, LiteralCollector, StringLiteral, MAX_LITERALS_PER_FILE, MAX_LITERAL_CHARS,
    MIN_LITERAL_CHARS,
};
pub use qualified::{
    add_qualified_aliases, canonical_qualified_query, path_module, qualified_aliases,
    QUALIFIED_SEPARATOR,
};
pub use reference_path::{
    reference_leaves_repository, resolve_reference_path, resolve_url_reference_path,
    url_reference_leaves_repository, url_web_root_app, web_root_app,
};
pub use registry::LanguageRegistry;
pub use symbol::{
    Location, RelationKind, RelationTarget, SymbolId, SymbolKind, SymbolRecord, SymbolRelation,
};
pub use tokens::{
    BodyShape, CallableSpan, LineRange, LiteralCategory, Token, TokenKind, TokenRole, TokenSource,
    TokenSourceRegistry, TokenizedFile,
};

/// Recursion-depth ceiling every `mct-lang-*` AST walker must enforce while
/// descending into a node's children. Parsing runs over arbitrary,
/// potentially adversarial source (see [`LanguageParser::parse`]); tree-sitter
/// happily produces deeply right- or left-nested trees for pathological input
/// (e.g. thousands of nested parentheses), and an unguarded recursive walker
/// crashes the process with a native stack overflow well before that. 256
/// comfortably covers real-world code (deeply nested real syntax is rare
/// past a few dozen levels) while keeping each walker's native stack usage
/// bounded regardless of input.
pub const MAX_TRAVERSAL_DEPTH: u32 = 256;

/// Hard ceiling on how many hops a graph-traversal MCP query (`find_calls`,
/// `find_callers`, `find_references`, `impact_analysis`) is allowed to walk,
/// regardless of the caller-supplied `depth` parameter. Without this, a
/// pathological or malicious `depth` value could make the BFS fan out across
/// the entire relation graph. 32 comfortably covers any real blast-radius
/// investigation while keeping worst-case query cost bounded.
pub const MAX_QUERY_DEPTH: u32 = 32;

/// A single source file to be parsed, relative to the project root.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// Path relative to the project root, using forward slashes regardless of OS,
    /// so that the index is portable across platforms.
    pub relative_path: String,
    pub contents: String,
}

/// Everything extracted from one source file: its symbols, the relations
/// between them (or to symbols in other files, resolved by the index from
/// each relation's name and `relation_targets` evidence), and its
/// prose string literals.
///
/// Build it with `..Default::default()` after the fields you set, so adding a
/// field here never breaks a parser that doesn't populate it.
#[derive(Debug, Clone, Default)]
pub struct ParsedFile {
    pub symbols: Vec<SymbolRecord>,
    pub relations: Vec<SymbolRelation>,
    /// Prose string literals, already filtered, deduplicated and capped by a
    /// [`LiteralCollector`]. Empty for a parser that doesn't extract them —
    /// by design for markup/style languages (HTML, XML, CSS). Markdown keeps
    /// its paragraphs and table rows here.
    pub literals: Vec<StringLiteral>,
    /// Qualification evidence for some of `relations`, by index — see
    /// [`RelationTarget`]. Sparse: a relation without an entry is
    /// unqualified. An entry whose index is out of range is ignored.
    pub relation_targets: Vec<RelationTarget>,
    /// Alternate lookup names declared for exact local symbol identities.
    /// Empty for parsers that do not extract aliases; never inferred from references.
    pub symbol_aliases: Vec<SymbolAlias>,
    /// Symbols a framework may load by convention although no source line
    /// names them (see [`EntryPointHint`]). Empty for parsers that know no
    /// such convention.
    pub entry_points: Vec<EntryPointHint>,
    /// Literal join points associated with symbols in this file.
    pub join_points: Vec<JoinPoint>,
    /// Declaration details for some of `symbols` (ADR-034). Sparse: a symbol
    /// without an entry has no known details. An entry naming an unknown
    /// symbol is ignored, and so is every entry after the first for a symbol.
    pub symbol_details: Vec<SymbolDetail>,
    /// Symbols of this file that only this file can name (a C# `using
    /// Alias = T;`): a relation from another file never gets one as a
    /// candidate (issue #446). An id naming no symbol is ignored.
    pub file_scoped: Vec<SymbolId>,
}

/// Parser-declared evidence that a framework **may** load a symbol by
/// convention, with nothing in the source naming it: the symbol stays a
/// dead-code candidate and is reported next to this hint. It is possible,
/// never proven: discovery can be configured away or decided at run time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryPointHint {
    /// A symbol of the same parsed file.
    pub symbol: SymbolId,
    /// The framework whose convention this is (`"laravel"`).
    pub framework: String,
    /// The convention (`"event-listener-discovery"`).
    pub rule: String,
    /// What in the source matches the convention, as a short sentence for a
    /// person (`"handle(OrderPlaced) in app/Listeners"`).
    pub evidence: String,
    /// The project fact that makes the convention apply at all, checked
    /// against the stored dependencies when the hint is shown. `None` means
    /// the source alone is enough.
    pub requires: Option<PackageRequirement>,
}

/// A package a project manifest must declare for a convention to apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRequirement {
    /// Project-relative path of the manifest (`"apps/shop/composer.json"`).
    pub manifest_path: String,
    /// The package name as the manifest writes it (`"laravel/framework"`).
    pub package: String,
    /// The lowest major version for which the convention was checked.
    /// A declared constraint whose major cannot be read still counts.
    pub min_major: u32,
}

/// A parser-declared alias of one symbol in its own parsed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolAlias {
    pub symbol: SymbolId,
    pub name: String,
}

/// What a parser makes of a file whose extension another parser owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// Not this language.
    No,
    /// Valid in both: the owner reads it, and this parser only if it cannot.
    IfOwnerFails,
    /// The owner's language cannot contain this: this parser reads it first.
    First,
}

/// Implemented once per supported language, in its own crate. The indexer
/// resolves which parser to use for a given file purely by extension via
/// [`LanguageParser::file_extensions`] — callers never need to know or specify
/// the language of a file up front.
pub trait LanguageParser: Send + Sync {
    /// Stable identifier stored in the `language` column of the index
    /// (e.g. `"rust"`, `"python"`). Must be unique across all registered parsers.
    fn language_id(&self) -> &'static str;

    /// File extensions this parser handles, without the leading dot
    /// (e.g. `["rs"]`, `["py", "pyi"]`).
    fn file_extensions(&self) -> &'static [&'static str];

    /// Parse one file's contents into symbols and relations.
    ///
    /// Must never execute or evaluate any part of `file.contents` — parsing is
    /// purely static (AST-based) for every language. A syntax error in the
    /// input must be returned as [`ParseError::Syntax`], not a panic: this
    /// method runs over arbitrary, untrusted third-party source code.
    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError>;

    /// Extensions another parser owns whose files may also hold this
    /// language (a `.h` can be C, C++ or Objective-C). For those files
    /// [`Self::claims`] decides by content. None for most languages.
    fn shared_extensions(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether `file`, which has one of [`Self::shared_extensions`], is
    /// written in this language.
    fn claims(&self, _file: &SourceFile) -> Claim {
        Claim::No
    }

    /// A path scheme this language roots at a project directory, which only
    /// the indexer can see. `None` (the default) for most languages.
    fn rooted_paths(&self) -> Option<RootedPaths> {
        None
    }

    /// Whether every file of this language is itself one class, whose
    /// members are the file's declarations (a GDScript script). A file
    /// skeleton then lists that class's members instead of the class alone.
    /// `false` (the default) for most languages.
    fn file_is_class(&self) -> bool {
        false
    }

    /// Whether the class `name`, declared on `line`, only groups functions as
    /// a module does (a Solidity library). A file skeleton then lists its
    /// members too. `false` (the default) for most languages.
    fn class_is_namespace(&self, _name: &str, _line: &str) -> bool {
        false
    }
}

/// Relation-target paths written as `{scheme}{path}` are relative to the
/// nearest directory, from the parsed file's own up to the repository root,
/// that contains a file named `marker`. The indexer rewrites them to
/// repository-relative paths; with no marker, the repository root is used.
///
/// The marker also bounds names: a relation that does not pin its target's
/// file gets no candidate of the same language in another marked project. A
/// file under no marker is visible from every project, and sees them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootedPaths {
    /// The prefix that marks a rooted path, e.g. `res://`.
    pub scheme: &'static str,
    /// The file name that marks a root directory, e.g. `project.godot`.
    pub marker: &'static str,
}
