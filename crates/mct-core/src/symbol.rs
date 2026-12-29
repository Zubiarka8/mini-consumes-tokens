/// Exact position of a symbol or reference within a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    /// 1-based line number.
    pub line: u32,
    /// 1-based column number.
    pub column: u32,
    /// Byte length of the token, for callers that want the exact span.
    pub byte_len: u32,
    /// 1-based line number of the end of this symbol's node (e.g. the closing
    /// brace of a function/class body), when the `LanguageParser` populated
    /// it. `None` for relation sites (calls/references never carry one — only
    /// definitions do) and for any symbol from a parser not yet updated to
    /// populate it; nullable end-to-end (Rust field and SQL column alike) so
    /// existing parsers/indexes don't need a simultaneous flag day.
    pub end_line: Option<u32>,
}

/// Kind of a definable symbol. Deliberately a small, language-agnostic set —
/// each `LanguageParser` maps its own grammar's constructs onto these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    Function,
    Method,
    Class,
    Struct,
    Interface,
    Enum,
    Trait,
    TypeAlias,
    Module,
    Variable,
    Constant,
    Field,
    /// An HTML element with an `id` attribute — the only elements given a
    /// stable, searchable name (an element with only a `class` has no single
    /// unique name to index it under).
    Element,
    /// A CSS rule with a single simple selector (`.foo` or `#foo`, named
    /// exactly as written so it matches an HTML `Element`'s outgoing
    /// `References`). Compound/combinator selectors are not indexed — see
    /// `mct-lang-css`.
    Rule,
    /// A binary or data asset file (`.glb`, `.png`, …), one per file, named
    /// after its file name. Produced by `mct-index`, not a `LanguageParser`.
    Asset,
    /// A glTF scene or node.
    ModelNode,
    /// A glTF material.
    Material,
    /// A glTF animation clip, or a CSS `@keyframes` animation.
    Animation,
    /// One hit of a static heuristic (e.g. an accessibility check), named
    /// after the heuristic.
    Finding,
}

/// Within-file identifier used to link [`SymbolRelation`]s to the
/// [`SymbolRecord`]s a `LanguageParser` produced for the same file, before the
/// indexer assigns permanent database row ids.
pub type SymbolId = u32;

#[derive(Debug, Clone)]
pub struct SymbolRecord {
    pub id: SymbolId,
    pub name: String,
    pub kind: SymbolKind,
    pub location: Location,
    /// Name of the enclosing symbol (e.g. the class containing a method), if any.
    pub parent: Option<String>,
    /// Writer-declared depth of this symbol, where the language has one
    /// (e.g. 1..6 for a Markdown ATX heading's `#`..`######`). Language-
    /// neutral and optional: every `LanguageParser` besides `mct-lang-md`
    /// leaves this `None`. Deliberately not derived from `parent` nesting —
    /// a document can skip levels (`##` directly followed by `####`), so
    /// nesting depth and declared level are not interchangeable.
    pub level: Option<u32>,
}

/// Kind of relation between two symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationKind {
    Calls,
    Imports,
    Extends,
    Implements,
    References,
    /// A method overriding or implementing the same-named method of a
    /// supertype the source names (`impl Trait for T`, `@Override`); the
    /// relation is qualified by that supertype, never by the name alone.
    Overrides,
    /// A component rendered as an element: a JSX/TSX tag (`<Button />`,
    /// `<UI.Card>`) or an Astro template tag. A reference that says how the
    /// component is used, so "what renders X" is one query.
    Renders,
}

/// A relation from a symbol defined in this file to another symbol, which may
/// live in the same file, another file, or an unresolved external name (e.g. a
/// stdlib or third-party call) — resolution against the rest of the index
/// happens downstream, in the `mct-index` crate.
#[derive(Debug, Clone)]
pub struct SymbolRelation {
    pub from: SymbolId,
    pub kind: RelationKind,
    /// Name of the target symbol, as written at the call/reference site.
    pub to_name: String,
    pub location: Location,
}

/// Parser-supplied evidence about which symbol a [`SymbolRelation`] targets,
/// beyond its bare `to_name`. Attached to a relation by index through
/// [`crate::ParsedFile::relation_targets`]; a relation with no entry is
/// unqualified (an empty constraint, not proof of anything).
///
/// The index resolves a relation against definitions named `to_name`,
/// restricted to the source file's language and then narrowed by every
/// field set here. Exactly one remaining candidate is `resolved`; several
/// are `ambiguous` (all kept as candidates, none picked); none is
/// `unresolved`. `external` is reported only when `external` is set.
/// Set a field only when the source proves it — a guess here turns into a
/// wrong resolved edge downstream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelationTarget {
    /// Index of the relation in [`crate::ParsedFile::relations`].
    pub relation: usize,
    /// Name of the symbol the target is declared in, matched against a
    /// candidate's `parent` (`A` for `A::run`, the impl type for
    /// `self.run()`). A parent written with generic arguments (`A<T>`)
    /// matches the bare qualifier `A`.
    pub qualifier: Option<String>,
    /// Repository-relative path (forward slashes) of the file the target is
    /// declared in, e.g. this same file for a lexically scoped call, or a
    /// note path for a Markdown link.
    pub path: Option<String>,
    /// Module path segment the source names the target through (`rand` in
    /// `rand::random()`, `m` in `crate::m::f()`). A candidate qualifies
    /// only if declared under a path component of that name (`m.rs`,
    /// `m/…`, `-` read as `_`) or inside a symbol of that name, so an
    /// unrelated same-named definition elsewhere — or none at all, for a
    /// third-party module — never resolves it.
    pub module: Option<String>,
    /// Reached through a receiver whose type the parser can't prove
    /// (`x.f()`): only a method can be the target, and even a single such
    /// candidate is reported ambiguous rather than resolved.
    pub member: bool,
    /// The syntax rules out a field as the target (`TABLE.items()`: a
    /// receiver of unproven type, where a same-named field elsewhere is only
    /// a name coincidence). Any other kind stays a candidate.
    pub not_field: bool,
    /// The source names the target with no receiver (`f()`, `new Repo()`,
    /// `<Button />`, a type `Paid`, `import { f }`), in a language where such
    /// a name never reaches a member of a type. A method or field is then no
    /// candidate (issue #395). Any other kind stays one.
    pub top_level: bool,
    /// Language id the target is declared in, when the source names another
    /// language explicitly (an HTML `class` naming a CSS rule). `None` means
    /// the source file's own language — spelling alone never links two
    /// languages.
    pub language: Option<String>,
    /// Kind the target must have, when the source syntax proves it (a
    /// Markdown note link names a whole-note `Module`, never a same-named
    /// heading). `None` accepts any kind.
    pub kind: Option<SymbolKind>,
    /// Name of a `Module` symbol the target's file must declare — scopes a
    /// target to "inside the note/module named X" without knowing its path
    /// (`[[beta#Shared]]`: a `Shared` in a file whose note is `beta`). For a
    /// method of an imported Go type: the import path of the type's package.
    pub target_module: Option<String>,
    /// The parser has positive evidence the target lies outside the indexed
    /// repository (e.g. Rust's `std::`). Never set merely because no
    /// definition matched.
    pub external: bool,
    /// For a root-relative web URL (`/assets/x.css`): the app directory its
    /// `path` was resolved under (`""` for the repository root). The index
    /// then swaps the default `public/` web root for the one the app's
    /// framework declares (`static/`, `wwwroot/`; issue #567).
    pub web_app: Option<String>,
    /// For a quoted C/C++ `#include`: the spec as written. When no file sits
    /// at `path` (next to the includer), the index tries it under each
    /// include directory a `CMakeLists.txt` declares (issue #563).
    pub include_spec: Option<String>,
    /// For a JS/TS import binding from a bare specifier: the npm package it
    /// names (`@acme/ui` for `@acme/ui/button`). The index matches it to a
    /// workspace `package.json` of that name (issue #563). For a name reached
    /// through a Go import: the import path, which the index matches to the
    /// package of that path when a `go.mod` gives the files theirs. When
    /// several imports may bind the name: `name=path path…`, of which the
    /// index takes the package that has the name.
    pub package: Option<String>,
}
