use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};

use crate::Result;

#[derive(Debug, Clone, Default)]
pub struct SymbolHit {
    /// The symbol's row id: an exact, snapshot-local identity — the key a
    /// resolved relation ([`RelationHit::target_id`]) points at. Not stable
    /// across a reindex of its file; source-stable consumers use the
    /// `(language, relative_path, kind, parent, name, line)` tuple instead.
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub language: String,
    pub relative_path: String,
    pub line: u32,
    pub column: u32,
    pub parent: Option<String>,
    /// 1-based end line of the symbol's node, when the parser that produced
    /// it populates `Location::end_line`. `None` for rows indexed before
    /// that column existed and not yet re-indexed, or for a parser that
    /// hasn't been updated to populate it.
    pub end_line: Option<u32>,
    /// Writer-declared depth of this symbol (e.g. 1..6 for a Markdown ATX
    /// heading), when the parser that produced it populates
    /// `SymbolRecord::level`. `None` for every other language.
    pub level: Option<u32>,
}

/// One entry in a [`list_symbols`] result: a symbol definition's name, kind,
/// location and enclosing file/language — everything needed to discover
/// "what does this file/crate contain" without already knowing a name.
#[derive(Debug, Clone)]
pub struct SymbolListEntry {
    pub name: String,
    pub kind: String,
    pub language: String,
    pub relative_path: String,
    pub line: u32,
    pub end_line: Option<u32>,
    pub parent: Option<String>,
    /// Writer-declared depth of this symbol — see [`SymbolHit::level`].
    pub level: Option<u32>,
}

/// How a relation's target resolved against the index — see
/// `mct_core::RelationTarget` for the evidence a parser supplies and the
/// `relation_candidates` view (schema.rs) for the rule applied to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Resolution {
    /// Exactly one candidate definition: [`RelationHit::target_id`].
    Resolved,
    /// Several candidates remain, or one that the evidence can't prove (a
    /// call through a receiver of unknown type); none is picked.
    Ambiguous,
    /// The parser proved the target lies outside the repository.
    External,
    /// No candidate, unsupported semantics, or a row indexed before
    /// resolution existed. Not evidence that the target is external.
    #[default]
    Unresolved,
}

impl Resolution {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resolved => "resolved",
            Self::Ambiguous => "ambiguous",
            Self::External => "external",
            Self::Unresolved => "unresolved",
        }
    }
}

/// Why a [`RelationHit`] has its [`Resolution`] (issue #320). Additive:
/// `resolution` keeps its values, this says how much to trust them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolutionEvidence {
    /// Resolved, and the parser named the target's file, type or module
    /// (`RelationTarget` `path`, `qualifier`, `module` or `target_module`).
    Declared,
    /// Resolved only because one same-named definition survived the
    /// evidence the parser gave: an inference, not a proof.
    Name,
    /// Ambiguous: reached through a receiver whose type the parser can't
    /// prove, so even a single candidate is not picked.
    Receiver,
    /// Ambiguous among several definitions.
    Candidates,
    /// External: the parser has syntactic proof the target lies outside the
    /// repository.
    Syntax,
    /// Unresolved: no candidate.
    #[default]
    None,
}

impl ResolutionEvidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Declared => "declared",
            Self::Name => "name",
            Self::Receiver => "receiver",
            Self::Candidates => "candidates",
            Self::Syntax => "syntax",
            Self::None => "none",
        }
    }

    /// Why an ambiguous hit stays unpicked, in a few words for text output;
    /// `None` for evidence that never makes a hit ambiguous.
    pub fn ambiguity_reason(self) -> Option<&'static str> {
        match self {
            Self::Receiver => Some("receiver type unproven"),
            Self::Candidates => Some("several candidates"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RelationHit {
    pub kind: String,
    /// Name of the symbol that defines the relation (e.g. the caller for
    /// `find_calls`, the callee for `find_callers`).
    pub from_symbol: String,
    pub to_name: String,
    pub language: String,
    pub relative_path: String,
    pub line: u32,
    pub column: u32,
    /// How many relation-graph hops this hit is from the originally queried
    /// symbol. Every hit produced by a single-hop query in this module is a
    /// direct relation, so `1`; a multi-hop traversal (see `crate::traversal`)
    /// overwrites this with the hop number at which it found the hit.
    pub depth: u32,
    /// Row id of the relation, for [`relation_candidates`].
    pub relation_id: i64,
    /// Exact row id of `from_symbol` — the relation's source is always known.
    pub from_symbol_id: i64,
    pub resolution: Resolution,
    /// Why the hit has `resolution`.
    pub evidence: ResolutionEvidence,
    /// The one definition `to_name` denotes here; `Some` only when
    /// `resolution` is [`Resolution::Resolved`].
    pub target_id: Option<i64>,
    /// How many definitions remain candidates (0 when unresolved/external).
    /// An Objective-C header declaration and its definition count as one.
    pub candidate_count: usize,
    /// Identity of the first [`SHOWN_CANDIDATES`] candidates, by path then
    /// line: the target itself when resolved. Enough for output to say
    /// *which* definition a hit reaches without a lookup per hit; the full
    /// set is [`relation_candidates`].
    pub candidates: Vec<CandidateRef>,
    /// Why `from_symbol` is a test, set only by the affected-test queries.
    pub test: Option<TestEvidence>,
}

/// Why a symbol counts as a test (issue #630): the syntax that declares it,
/// or, without one, the path or name convention it matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestEvidence {
    /// A parser recorded a test declaration: the attribute or annotation as
    /// written, such as `#[test]` or `#[tokio::test]`.
    Declared(String),
    /// The file's path follows a test convention (`tests/`, `*_test.go`).
    Path,
    /// The symbol's own name does (`test`, `test_*`).
    Name,
}

impl TestEvidence {
    /// The reason in one token: the declaring syntax, `path` or `name`.
    pub fn label(&self) -> &str {
        match self {
            Self::Declared(syntax) => syntax,
            Self::Path => "path",
            Self::Name => "name",
        }
    }

    /// How strong the reason is: a declaration before the path convention,
    /// the path before the name. Lower sorts first.
    pub(crate) fn rank(&self) -> u8 {
        match self {
            Self::Declared(_) => 0,
            Self::Path => 1,
            Self::Name => 2,
        }
    }
}

/// One test of [`crate::Index::test_page`]: the symbol and why it is one.
#[derive(Debug, Clone)]
pub struct TestEntry {
    pub symbol: SymbolListEntry,
    pub evidence: TestEvidence,
}

/// One page of tests, with the exact total.
#[derive(Debug)]
pub struct TestPage {
    pub tests: Vec<TestEntry>,
    pub total: usize,
    pub offset: usize,
}

/// How many candidates a [`RelationHit`] carries.
pub const SHOWN_CANDIDATES: usize = 3;

/// Where one candidate definition of a relation is declared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandidateRef {
    pub relative_path: String,
    pub line: u32,
    pub parent: Option<String>,
}

/// Optional narrowing applied to a lookup: `path` is matched exactly when it
/// names a file and as a directory prefix otherwise (same semantics as
/// `list_symbols`), `language` is an exact match on the file's language id.
#[derive(Debug, Clone, Copy, Default)]
pub struct QueryScope<'a> {
    pub path: Option<&'a str>,
    pub language: Option<&'a str>,
}

impl QueryScope<'_> {
    /// True when no narrowing at all is requested — the query then produces
    /// byte-for-byte the SQL (and therefore the results) of the unscoped
    /// method it backs.
    pub fn is_empty(&self) -> bool {
        self.path.is_none() && self.language.is_none()
    }
}

/// A [`QueryScope`] whose `path` has already been resolved to
/// exact-file-vs-directory-prefix by the caller, which is the only layer that
/// knows the project root (see `Index::resolve_is_file`). Keeping the decision
/// out of this module is what stops `.claude`-style dotted directories from
/// being mistaken for files (see §B5 of `investigacion.md`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ResolvedScope<'a> {
    pub path: Option<&'a str>,
    /// Only consulted when `path` is `Some`.
    pub path_is_file: bool,
    pub language: Option<&'a str>,
}

/// Boxed values bound to a statement's `?N` placeholders, in placeholder order.
pub(crate) type BoundValues = Vec<Box<dyn rusqlite::ToSql>>;

/// Direction of a relation query.
#[derive(Debug, Clone, Copy)]
pub enum RelationDirection {
    Calls,
    Callers,
    References,
}

/// A rendered page, with an exact total only when it is known.
#[derive(Debug)]
pub struct RelationPage {
    pub hits: Vec<RelationHit>,
    pub total: Option<usize>,
    pub has_more: bool,
    pub offset: usize,
}

impl RelationDirection {
    fn predicate(self) -> &'static str {
        match self {
            Self::Calls => "caller.name = ?1 AND r.kind = 'calls'",
            Self::Callers => "r.to_name = ?1 AND r.kind = 'calls'",
            Self::References => "r.to_name = ?1",
        }
    }
}

/// Appends the scope predicates to `sql` and their values to `bound`.
///
/// Only the static predicate fragments are concatenated into the SQL string;
/// every user-supplied value stays bound through a `?N` placeholder, where `N`
/// is derived from the number of already-bound values, never from input.
pub(crate) fn push_scope(sql: &mut String, bound: &mut BoundValues, scope: ResolvedScope<'_>) {
    if let Some(path) = scope.path {
        if scope.path_is_file {
            sql.push_str(&format!(" AND f.relative_path = ?{}", bound.len() + 1));
            bound.push(Box::new(path.to_string()));
        } else {
            sql.push_str(&format!(
                " AND f.relative_path LIKE ?{} ESCAPE '\\'",
                bound.len() + 1
            ));
            bound.push(Box::new(directory_pattern(path)));
        }
    }
    if let Some(language) = scope.language {
        sql.push_str(&format!(" AND f.language = ?{}", bound.len() + 1));
        bound.push(Box::new(language.to_string()));
    }
}

/// A caller-supplied scope path as stored paths spell it: `./src/`, `src/`
/// and `src//` are `src`, a file keeps its name, and `.`/`./` (the project
/// root) is no narrowing at all, `None`. An empty path is left as it is: it
/// names no directory, so it still matches nothing.
pub(crate) fn scope_path(path: &str) -> Option<&str> {
    if path.trim().is_empty() {
        return Some(path);
    }
    let mut path = path.trim();
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.trim_start_matches('/');
    }
    let path = path.trim_end_matches('/');
    (!path.is_empty() && path != ".").then_some(path)
}

/// Directory names are literal, even when they contain SQL LIKE metacharacters.
fn directory_pattern(path: &str) -> String {
    let escaped = path
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("{escaped}/%")
}

/// Reads a [`SymbolHit`] from columns 0..=9 of a row selected as
/// `s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent,
/// s.end_line, s.level, s.id`.
pub(crate) fn symbol_hit(row: &rusqlite::Row<'_>) -> rusqlite::Result<SymbolHit> {
    Ok(SymbolHit {
        name: row.get(0)?,
        kind: row.get(1)?,
        language: row.get(2)?,
        relative_path: row.get(3)?,
        line: row.get(4)?,
        column: row.get(5)?,
        parent: row.get(6)?,
        end_line: row.get(7)?,
        level: row.get(8)?,
        id: row.get(9)?,
    })
}

/// Runs a symbol lookup whose SQL `head` (SELECT … WHERE, with `?1` as the
/// match condition) takes `first` as its only bound value, then narrows it
/// to `scope` and orders the hits by path and line.
fn symbol_hits_in_scope(
    conn: &Connection,
    head: &str,
    first: String,
    scope: ResolvedScope<'_>,
) -> Result<Vec<SymbolHit>> {
    let mut sql = String::from(head);
    let mut bound: BoundValues = vec![Box::new(first)];
    push_scope(&mut sql, &mut bound, scope);
    sql.push_str(" ORDER BY f.relative_path, s.line");

    let mut stmt = conn.prepare_cached(&sql)?;
    let params: Vec<&dyn rusqlite::ToSql> = bound.iter().map(|b| b.as_ref()).collect();
    let rows = stmt
        .query_map(params.as_slice(), symbol_hit)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Symbol definitions named `name`, narrowed to `scope`.
///
/// All symbol names are search parameters bound via placeholders (`?1`), never
/// interpolated into SQL — see `mct-index` security notes in the project spec.
/// With an empty scope the built SQL is identical to the pre-scope query, so
/// the unscoped lookup is unchanged, hit for hit.
pub fn find_symbol_scoped(
    conn: &Connection,
    name: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<SymbolHit>> {
    symbol_hits_in_scope(
        conn,
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE s.name = ?1",
        name.to_string(),
        scope,
    )
}

/// Every symbol defined in any of `paths` (exact relative paths), ordered by
/// path then line, in one query — the paths travel as one bound JSON array
/// read back through `json_each`, never interpolated into the SQL.
pub fn symbols_in_files(conn: &Connection, paths: &[&str]) -> Result<Vec<SymbolHit>> {
    let paths = serde_json::to_string(paths).unwrap_or_else(|_| "[]".to_string());
    let mut stmt = conn.prepare_cached(
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE f.relative_path IN (SELECT value FROM json_each(?1))
         ORDER BY f.relative_path, s.line",
    )?;
    let rows = stmt
        .query_map([paths], symbol_hit)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// The symbols declared at each `(relative_path, line, column)` of `places`,
/// in the order [`symbols_in_files`] lists them: the rows a caller checking
/// known hits needs, without every other symbol of their files.
pub fn symbols_at(conn: &Connection, places: &[(&str, u32, u32)]) -> Result<Vec<SymbolHit>> {
    let places = serde_json::to_string(places).unwrap_or_else(|_| "[]".to_string());
    // Materialized: read in the outer position of the join, `json_each` is
    // parsed again for every row it is joined to.
    let mut stmt = conn.prepare_cached(
        "WITH w(path, line, col) AS MATERIALIZED (
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]'), json_extract(value, '$[2]')
             FROM json_each(?1))
         SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM w
         JOIN files f ON f.relative_path = w.path
         JOIN symbols s ON s.file_id = f.id AND s.line = w.line AND s.column = w.col
         ORDER BY f.relative_path, s.line",
    )?;
    let rows = stmt
        .query_map([places], symbol_hit)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// How [`find_symbol_matching`] compares `name` against indexed symbol names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SymbolMatchMode {
    /// `s.name = name`, byte for byte — [`find_symbol`]'s original behavior.
    #[default]
    Exact,
    /// Every symbol with a *token* starting with `name`, via an FTS5 prefix
    /// query (`"name"*`) against `symbols_fts` — the table schema.rs already
    /// builds and maintains on every write but that, before this, no query
    /// read.
    ///
    /// "Token" because `symbols_fts` is built with FTS5's default
    /// `unicode61` tokenizer, which splits a name on non-alphanumeric
    /// characters: `name = "body"` matches `parse_body` (its second token is
    /// exactly `body`) as well as `body_parser`, but not `megabody` (one
    /// token, `megabody`, which does not *start with* `body`). This is a
    /// prefix match per word, not an arbitrary-position substring match —
    /// for the latter, see `Fuzzy`.
    Prefix,
    /// Every symbol whose name contains `name` anywhere, case-insensitively.
    ///
    /// This is a substring match via `LIKE`, not true edit-distance fuzzy
    /// matching: `symbols_fts` is built with FTS5's default `unicode61`
    /// tokenizer, which supports trailing-wildcard prefix queries
    /// (`Prefix` above) but not infix/leading wildcards — that needs the
    /// `trigram` tokenizer, which means rebuilding `symbols_fts`, a schema
    /// change out of scope here (see `CLAUDE.md`'s cross-cutting-change
    /// rule). `LIKE` gets the same "I don't remember the exact/full name"
    /// use case without touching the schema.
    Fuzzy,
}

/// [`find_symbol`], widened to [`SymbolMatchMode::Prefix`] or
/// [`SymbolMatchMode::Fuzzy`]. `SymbolMatchMode::Exact` delegates to
/// [`find_symbol`] verbatim — same SQL, same result order.
pub fn find_symbol_matching(
    conn: &Connection,
    name: &str,
    mode: SymbolMatchMode,
) -> Result<Vec<SymbolHit>> {
    find_symbol_matching_scoped(conn, name, mode, ResolvedScope::default())
}

/// [`find_symbol_matching`], additionally narrowed to `scope` — see
/// [`find_symbol_scoped`]. With an empty scope, identical hit for hit.
pub fn find_symbol_matching_scoped(
    conn: &Connection,
    name: &str,
    mode: SymbolMatchMode,
    scope: ResolvedScope<'_>,
) -> Result<Vec<SymbolHit>> {
    match mode {
        SymbolMatchMode::Exact => find_symbol_scoped(conn, name, scope),
        SymbolMatchMode::Prefix => {
            let fts_query = format!("{}*", quote_fts_phrase(name));
            find_symbol_fts(conn, &fts_query, scope)
        }
        SymbolMatchMode::Fuzzy => find_symbol_like(conn, name, scope),
    }
}

/// Quotes `term` as a single FTS5 phrase (`"term"`, with embedded `"`
/// doubled per FTS5's escaping rule) so it is matched literally — including
/// any character FTS5's query syntax would otherwise treat as an operator
/// (`*`, `:`, `(`, `-`, whitespace, ...). Combined with a trailing `*`
/// outside the quotes, `"term"*` is FTS5's documented syntax for "phrase,
/// prefix-matched".
fn quote_fts_phrase(term: &str) -> String {
    format!("\"{}\"", term.replace('"', "\"\""))
}

fn find_symbol_fts(
    conn: &Connection,
    fts_query: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<SymbolHit>> {
    symbol_hits_in_scope(
        conn,
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM symbols_fts
         JOIN symbols s ON s.id = symbols_fts.rowid
         JOIN files f ON f.id = s.file_id
         WHERE symbols_fts MATCH ?1",
        fts_query.to_string(),
        scope,
    )
}

/// Case-insensitive substring match on `symbols.name` directly — see
/// [`SymbolMatchMode::Fuzzy`] for why this bypasses `symbols_fts`. `term`'s
/// own `%`/`_`/`\` are escaped before being wrapped in `%...%`, so a name
/// containing a literal percent or underscore can't widen the match.
fn find_symbol_like(
    conn: &Connection,
    term: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<SymbolHit>> {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("%{escaped}%");
    symbol_hits_in_scope(
        conn,
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE s.name LIKE ?1 ESCAPE '\\'",
        pattern,
        scope,
    )
}

/// Lists symbol definitions discovered under `path`, with no name known in
/// advance — the discovery step ahead of `find_symbol`/`find_references`/
/// `find_calls`/`find_callers`/`impact_analysis` in the explore -> locate ->
/// navigate -> read pipeline.
///
/// `path` is matched as an exact file when `is_file`, or as a directory/crate
/// prefix otherwise (e.g. `src` matches every file under `src/`). The caller
/// decides which, because only it knows the project root — see
/// `Index::resolve_is_file`. `kind` and `language` narrow the result with an
/// exact match, combined with AND when both are given.
pub fn list_symbols(
    conn: &Connection,
    path: &str,
    is_file: bool,
    kind: Option<&str>,
    language: Option<&str>,
) -> Result<Vec<(i64, SymbolListEntry)>> {
    list_symbols_limited(conn, path, is_file, kind, language, None)
}

/// [`list_symbols`] cut to its first `limit` rows (`None` = every row), in
/// the same order, for callers that show a page of a long listing.
fn list_symbols_limited(
    conn: &Connection,
    path: &str,
    is_file: bool,
    kind: Option<&str>,
    language: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<(i64, SymbolListEntry)>> {
    let (filter, mut bound) = symbol_listing_filter(path, is_file, kind, language);
    let mut sql = format!(
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.end_line, s.parent, s.level, s.id
         FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE {filter} ORDER BY f.relative_path, s.line"
    );
    if let Some(limit) = limit {
        sql.push_str(&format!(" LIMIT ?{}", bound.len() + 1));
        bound.push(Box::new(sql_count(limit)));
    }

    let mut stmt = conn.prepare_cached(&sql)?;
    let params: Vec<&dyn rusqlite::ToSql> = bound.iter().map(|b| b.as_ref()).collect();
    let rows = stmt
        .query_map(params.as_slice(), |row| {
            Ok((
                row.get(8)?,
                SymbolListEntry {
                    name: row.get(0)?,
                    kind: row.get(1)?,
                    language: row.get(2)?,
                    relative_path: row.get(3)?,
                    line: row.get(4)?,
                    end_line: row.get(5)?,
                    parent: row.get(6)?,
                    level: row.get(7)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// How many symbols [`list_symbols`] lists, and its first `limit` of them:
/// a page of a long listing without building every row.
pub fn list_symbols_page(
    conn: &Connection,
    path: &str,
    is_file: bool,
    kind: Option<&str>,
    language: Option<&str>,
    limit: usize,
) -> Result<(usize, Vec<SymbolListEntry>)> {
    let (filter, bound) = symbol_listing_filter(path, is_file, kind, language);
    let params: Vec<&dyn rusqlite::ToSql> = bound.iter().map(|b| b.as_ref()).collect();
    let total: i64 = conn
        .prepare_cached(&format!(
            "SELECT COUNT(*) FROM symbols s JOIN files f ON f.id = s.file_id WHERE {filter}"
        ))?
        .query_row(params.as_slice(), |row| row.get(0))?;
    let page = list_symbols_limited(conn, path, is_file, kind, language, Some(limit))?;
    Ok((
        usize::try_from(total).unwrap_or(usize::MAX),
        page.into_iter().map(|(_, symbol)| symbol).collect(),
    ))
}

/// The `WHERE` condition of a symbol listing and its bound values.
fn symbol_listing_filter(
    path: &str,
    is_file: bool,
    kind: Option<&str>,
    language: Option<&str>,
) -> (String, BoundValues) {
    let mut sql = String::from(if is_file {
        "f.relative_path = ?1"
    } else {
        "f.relative_path LIKE ?1 ESCAPE '\\'"
    });
    let mut bound: BoundValues = vec![Box::new(if is_file {
        path.to_string()
    } else {
        directory_pattern(path)
    })];
    if let Some(k) = kind {
        sql.push_str(&format!(" AND s.kind = ?{}", bound.len() + 1));
        bound.push(Box::new(k.to_string()));
    }
    if let Some(l) = language {
        sql.push_str(&format!(" AND f.language = ?{}", bound.len() + 1));
        bound.push(Box::new(l.to_string()));
    }
    (sql, bound)
}

/// All callable candidates in one query, independent of disk enumeration.
/// A missing/deleted file must remain visible so analysis can report staleness.
pub(crate) struct DuplicateCandidate {
    pub(crate) symbol: SymbolListEntry,
    pub(crate) column: u32,
    pub(crate) byte_len: u32,
}

pub(crate) fn list_duplicate_candidates(
    conn: &Connection,
    path: Option<&str>,
    language: Option<&str>,
) -> Result<Vec<DuplicateCandidate>> {
    let pattern = path.map(directory_pattern);
    let mut statement = conn.prepare_cached(
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.end_line, s.parent, s.level, s.column, s.byte_len
         FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE s.kind IN ('function', 'method')
           AND (?1 IS NULL OR f.language = ?1)
           AND (?2 IS NULL OR f.relative_path = ?2 OR f.relative_path LIKE ?3 ESCAPE '\\')
         ORDER BY f.relative_path, s.line, s.column, s.name, s.id",
    )?;
    let rows = statement
        .query_map(rusqlite::params![language, path, pattern], |row| {
            Ok(DuplicateCandidate {
                symbol: SymbolListEntry {
                    name: row.get(0)?,
                    kind: row.get(1)?,
                    language: row.get(2)?,
                    relative_path: row.get(3)?,
                    line: row.get(4)?,
                    end_line: row.get(5)?,
                    parent: row.get(6)?,
                    level: row.get(7)?,
                },
                column: row.get(8)?,
                byte_len: row.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// The three relation queries differ only in their WHERE predicate; the
/// SELECT/JOIN prefix and the ORDER BY are shared, with any scope predicates
/// spliced in between.
///
/// The last two columns are the candidate count and, for exactly one
/// candidate, its id — correlated lookups into `relation_candidates`, so a
/// relation's resolution is always computed against the current symbols.
/// Columns 10 and 11 are placeholders: the candidate count and first id come
/// from [`candidate_facts`], one evaluation of the view per hit instead of one
/// per fact, and only for the hits that are returned.
const RELATION_COLUMNS: &str =
    "SELECT r.kind, caller.name, r.to_name, f.language, f.relative_path, r.line, r.column,
            r.id, r.from_symbol_id, r.external,
            0, NULL,
            r.member,
            (r.qualifier IS NOT NULL OR r.target_path IS NOT NULL
             OR r.module IS NOT NULL OR r.target_module IS NOT NULL),
            r.join_kind IS NOT NULL AND (SELECT COUNT(*) FROM relations o
                                         WHERE o.join_kind = r.join_kind
                                           AND o.from_symbol_id = r.from_symbol_id
                                           AND o.line = r.line AND o.column = r.column) > 1";

/// What the relation queries read from and the start of their `WHERE`.
const RELATION_FROM: &str = "
         FROM relations r
         JOIN symbols caller ON caller.id = r.from_symbol_id
         JOIN files f ON f.id = caller.file_id
         WHERE ";

/// Every relation kind pointing at `symbol`, narrowed to `scope`.
/// `ResolvedScope::default()` is the unscoped query, row for row.
pub fn find_references_scoped(
    conn: &Connection,
    symbol: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<RelationHit>> {
    query_relations(
        conn,
        RelationDirection::References.predicate(),
        symbol.to_string(),
        scope,
    )
}

pub fn find_calls_scoped(
    conn: &Connection,
    function: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<RelationHit>> {
    query_relations(
        conn,
        RelationDirection::Calls.predicate(),
        function.to_string(),
        scope,
    )
}

pub fn find_callers_scoped(
    conn: &Connection,
    function: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<RelationHit>> {
    query_relations(
        conn,
        RelationDirection::Callers.predicate(),
        function.to_string(),
        scope,
    )
}

/// The first `limit` of [`find_callers_scoped`]'s unscoped hits, in the same
/// order: callers matched by the written name, with no start-definition
/// filter, so an alias-resolved caller is kept.
pub fn find_callers_first(
    conn: &Connection,
    function: &str,
    limit: usize,
) -> Result<Vec<RelationHit>> {
    query_relations_page(
        conn,
        RelationDirection::Callers.predicate(),
        function.to_string(),
        ResolvedScope::default(),
        Some(limit),
        0,
    )
}

/// Every non-call relation made *by* `symbol` — what it imports, extends,
/// implements or otherwise references. The outgoing counterpart of
/// [`find_references_scoped`] minus the calls [`find_calls_scoped`] covers.
pub fn find_dependencies_scoped(
    conn: &Connection,
    symbol: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<RelationHit>> {
    query_relations(
        conn,
        "caller.name = ?1 AND r.kind <> 'calls'",
        symbol.to_string(),
        scope,
    )
}

/// Direct-caller counts for every called name, in one query — the whole
/// fan-in ranking `get_project_overview` needs, instead of one
/// `find_callers` per candidate symbol.
pub fn fan_in_counts(conn: &Connection) -> Result<HashMap<String, usize>> {
    let mut stmt = conn.prepare_cached(
        "SELECT to_name, COUNT(*) FROM relations WHERE kind = 'calls' GROUP BY to_name",
    )?;
    let rows = stmt.query_map([], |row| {
        let name: String = row.get(0)?;
        let count: i64 = row.get(1)?;
        Ok((name, count.max(0) as usize))
    })?;
    let mut counts = HashMap::new();
    for row in rows {
        let (name, count) = row?;
        counts.insert(name, count);
    }
    Ok(counts)
}

/// A stored entry-point hint with the dependency version its requirement is
/// checked against (`None` when the manifest does not declare the package).
#[derive(Debug, Clone)]
pub(crate) struct EntryPointRow {
    pub relative_path: String,
    pub name: String,
    pub kind: String,
    pub parent: Option<String>,
    pub line: u32,
    pub framework: String,
    pub rule: String,
    pub evidence: String,
    /// `(package, min_major)` when the hint carries a requirement.
    pub requires: Option<(String, u32)>,
    /// Whether the required manifest declares the required package.
    pub declared: bool,
    /// The declared version constraint, as the manifest writes it.
    pub declared_version: Option<String>,
}

pub(crate) fn entry_point_rows(conn: &Connection) -> Result<Vec<EntryPointRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT f.relative_path, s.name, s.kind, s.parent, s.line,
                e.framework, e.rule, e.evidence,
                e.requires_package, e.requires_min_major,
                d.id IS NOT NULL, d.version
         FROM symbol_entry_points e
         JOIN symbols s ON s.id = e.symbol_id
         JOIN files f ON f.id = s.file_id
         LEFT JOIN dependencies d
                ON d.manifest_path = e.requires_manifest AND d.name = e.requires_package
         ORDER BY f.relative_path, s.line, e.framework, e.rule",
    )?;
    let rows = stmt.query_map([], |row| {
        let package: Option<String> = row.get(8)?;
        let min_major: Option<u32> = row.get(9)?;
        Ok(EntryPointRow {
            relative_path: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            parent: row.get(3)?,
            line: row.get(4)?,
            framework: row.get(5)?,
            rule: row.get(6)?,
            evidence: row.get(7)?,
            requires: package.map(|p| (p, min_major.unwrap_or(0))),
            declared: row.get(10)?,
            declared_version: row.get(11)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

/// Total reference counts for every referenced name, across *every* relation
/// kind (calls/imports/extends/implements/overrides/plain references) — the whole-
/// project fan-in `find_dead_code` needs to tell "zero references anywhere"
/// from "referenced", in one query instead of one `find_references` per
/// candidate symbol. Unlike [`fan_in_counts`] (which is `calls`-only, for
/// `get_project_overview`'s ranking), this counts every relation kind since a
/// symbol referenced only via an import or a trait `impl` is not dead code.
pub fn reference_counts(conn: &Connection) -> Result<HashMap<String, usize>> {
    let mut stmt =
        conn.prepare_cached("SELECT to_name, COUNT(*) FROM relations GROUP BY to_name")?;
    let rows = stmt.query_map([], |row| {
        let name: String = row.get(0)?;
        let count: i64 = row.get(1)?;
        Ok((name, count.max(0) as usize))
    })?;
    let mut counts = HashMap::new();
    for row in rows {
        let (name, count) = row?;
        counts.insert(name, count);
    }
    Ok(counts)
}

/// What `find_dead_code` counts as a reference, by how each relation
/// resolved (the rule `query_relation_rows` applies, issue #322).
#[derive(Debug, Default)]
pub struct ReferencedSymbols {
    /// Names reached by an ambiguous or unresolved relation: every symbol
    /// with one of these names counts as referenced, because the relation
    /// may reach any of them.
    pub names: HashSet<String>,
    /// `relative_path -> line -> names` of each symbol a relation resolved
    /// to. That relation counts for this symbol only, never for a homonym.
    /// Nested so a lookup borrows its keys instead of allocating a tuple.
    pub symbols: HashMap<String, HashMap<u32, HashSet<String>>>,
}

impl ReferencedSymbols {
    /// Whether anything in the index references the symbol at
    /// `relative_path:line` named `name`.
    pub fn contains(&self, relative_path: &str, line: u32, name: &str) -> bool {
        self.names.contains(name)
            || self
                .symbols
                .get(relative_path)
                .and_then(|lines| lines.get(&line))
                .is_some_and(|names| names.contains(name))
    }
}

/// The homonym names (more than one symbol, at least one of `kinds`) whose
/// every non-external relation resolves to exactly one symbol.
///
/// Looking up one relation's candidates costs milliseconds on a large index,
/// and a name stops being resolved at its first relation that is a member
/// access or has no single candidate. So the relations of a name are tried
/// unqualified first (a bare name with homonyms has two candidates at once)
/// and the check ends at the first failure, instead of running the lookups of
/// the whole index. The order never changes which names are resolved.
fn resolved_homonyms(conn: &Connection, kinds: &[&str]) -> Result<Vec<String>> {
    let kinds_sql = vec!["?"; kinds.len()].join(", ");
    // `kinds_sql` holds only `?` placeholders, one per kind; the kinds bind.
    let mut names_stmt = conn.prepare(&format!(
        "SELECT name FROM symbols GROUP BY name
         HAVING COUNT(*) > 1 AND SUM(kind IN ({kinds_sql})) > 0"
    ))?;
    let names = names_stmt
        .query_map(rusqlite::params_from_iter(kinds), |row| {
            row.get::<_, String>(0)
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut relations = conn.prepare(
        "SELECT id, member FROM relations
         WHERE to_name = ?1 AND external = 0
         ORDER BY qualifier IS NOT NULL, id",
    )?;
    let mut candidates = conn.prepare(
        "SELECT COUNT(*) FROM (SELECT 1 FROM relation_candidates WHERE relation_id = ?1 LIMIT 2)",
    )?;
    let mut resolved = Vec::new();
    'names: for name in names {
        let mut rows = relations.query([&name])?;
        while let Some(row) = rows.next()? {
            let (id, member): (i64, i64) = (row.get(0)?, row.get(1)?);
            if member == 1 || candidates.query_row([id], |r| r.get::<_, i64>(0))? != 1 {
                continue 'names;
            }
        }
        resolved.push(name);
    }
    Ok(resolved)
}

/// Every reference that is not a function calling itself — what
/// `find_dead_code` needs to tell "used" from "unused" for symbols of
/// `kinds`.
///
/// - external: counts for no indexed symbol;
/// - resolved to one symbol: counts for that symbol only, and not at all when
///   it is a `calls` relation resolved to its own caller (recursion);
/// - ambiguous or unresolved: counts for every symbol with the name. A
///   `calls` relation whose target name equals its caller's own name is
///   recursion and does not count, unless another symbol shares that name:
///   `fn parse() { inner::parse() }` may be delegation and is kept.
///
/// Every other relation kind to the caller itself counts (a Rust `#[test]`
/// attribute is a `references` relation to its own function).
///
/// The answer is exact for symbols of `kinds` only. Candidates are looked up
/// just where they can change it, because evaluating `relation_candidates`
/// for every relation of a large index takes seconds:
/// - a name only one symbol has keeps that symbol alive whether a relation
///   resolved to it or not, so it is counted by name;
/// - a name with no symbol of `kinds` is never asked about, so it is counted
///   by name too (an unpinned alias resolves to `module` symbols only);
/// - a relation that pins its target's file may reach a symbol by its alias
///   (a Godot scene names a `class_name` script by its file), so its
///   resolved target is counted too;
/// - a name with homonyms is counted by name as soon as one relation to it
///   is not resolved to a single symbol — that relation keeps every homonym
///   alive — and per resolved target only when none is.
///
/// `resolved_names` is `MATERIALIZED`: both halves of the `UNION` read it.
/// It is computed by [`resolved_homonyms`], which keeps the expensive
/// candidate lookups to the few relations that can decide a name.
pub fn referenced_symbols(conn: &Connection, kinds: &[&str]) -> Result<ReferencedSymbols> {
    let resolved = serde_json::Value::from(resolved_homonyms(conn, kinds)?).to_string();
    let sql = "WITH resolved_names AS MATERIALIZED (SELECT value AS name FROM json_each(?1))
         SELECT r.to_name, NULL, NULL, NULL
         FROM relations r
         JOIN symbols caller ON caller.id = r.from_symbol_id
         WHERE r.external = 0
           AND r.to_name NOT IN (SELECT name FROM resolved_names)
           AND (r.kind <> 'calls'
                OR r.to_name <> caller.name
                OR (SELECT COUNT(*) FROM symbols s WHERE s.name = r.to_name) > 1)
         UNION
         SELECT r.to_name, f.relative_path, s.line, s.name
         FROM relations r
         JOIN relation_candidates c ON c.relation_id = r.id
         JOIN symbols s ON s.id = c.symbol_id
         JOIN files f ON f.id = s.file_id
         WHERE r.external = 0
           AND (r.to_name IN (SELECT name FROM resolved_names)
                OR (r.target_path IS NOT NULL
                    AND r.to_name IN (SELECT alias FROM symbol_aliases)))
           AND NOT (r.kind = 'calls' AND s.id = r.from_symbol_id)";
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map([resolved], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<i64>>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?;
    let mut out = ReferencedSymbols::default();
    for row in rows {
        match row? {
            (_, Some(path), Some(line), Some(name)) => {
                let line = u32::try_from(line).unwrap_or(u32::MAX);
                out.symbols
                    .entry(path)
                    .or_default()
                    .entry(line)
                    .or_default()
                    .insert(name);
            }
            (to_name, ..) => {
                out.names.insert(to_name);
            }
        }
    }
    Ok(out)
}

/// `predicate` is a static SQL fragment chosen by the caller (never built from
/// input) whose `?1` placeholder binds `param`; scope values bind to `?2`
/// onwards.
fn query_relations(
    conn: &Connection,
    predicate: &str,
    param: impl rusqlite::ToSql + 'static,
    scope: ResolvedScope<'_>,
) -> Result<Vec<RelationHit>> {
    query_relations_page(conn, predicate, param, scope, None, 0)
}

/// A count as an SQLite integer, saturating instead of wrapping.
fn sql_count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// [`query_relations`] restricted to `limit` rows after skipping `offset`
/// (`None` = every row). The order is total — path, line, column, then the
/// relation id — so a page is always the exact slice of the full list, and
/// only the rows of the page pay for the candidate preview below.
fn query_relations_page(
    conn: &Connection,
    predicate: &str,
    param: impl rusqlite::ToSql + 'static,
    scope: ResolvedScope<'_>,
    limit: Option<usize>,
    offset: usize,
) -> Result<Vec<RelationHit>> {
    let (sql, bound) = relation_selection(RELATION_COLUMNS, predicate, param, scope, None, None);
    query_relation_rows(conn, sql, bound, limit, offset)
}

fn relation_selection(
    columns: &str,
    predicate: &str,
    param: impl rusqlite::ToSql + 'static,
    scope: ResolvedScope<'_>,
    start: Option<&[i64]>,
    written: Option<&HashSet<i64>>,
) -> (String, BoundValues) {
    let mut sql = format!("{columns}{RELATION_FROM}{predicate}");
    let mut bound: BoundValues = vec![Box::new(param)];
    push_scope(&mut sql, &mut bound, scope);
    if let Some(start) = start {
        // This is the SQL equivalent of traversal::reaches_start: unknown
        // and external relations stay; proven unrelated targets do not.
        // One pass over a relation's candidates decides it (NULL: none,
        // 1: one is in `start`, 0: none is), and evaluating the view is the
        // cost of this filter.
        if start.is_empty() {
            sql.push_str(" AND (r.external = 1 OR NOT EXISTS (SELECT 1 FROM relation_candidates c WHERE c.relation_id = r.id))");
        } else {
            let ids_at = bound.len() + 1;
            // With no candidate: kept, or for `Type.member` only if written
            // on that type.
            let (external, unknown) = match written {
                None => ("r.external = 1 OR", "1".to_string()),
                Some(_) => (
                    "",
                    format!("r.id IN (SELECT value FROM json_each(?{}))", ids_at + 1),
                ),
            };
            sql.push_str(&format!(" AND ({external} COALESCE((SELECT MAX(c.symbol_id IN (SELECT CAST(value AS INTEGER) FROM json_each(?{ids_at}))) FROM relation_candidates c WHERE c.relation_id = r.id), {unknown}) = 1)"));
            let ids = start
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",");
            bound.push(Box::new(format!("[{ids}]")));
            if let Some(written) = written {
                bound.push(Box::new(serde_json::to_string(written).unwrap_or_default()));
            }
        }
    }
    (sql, bound)
}

/// The relations to `member` that are written on the type `owner`, whose
/// definitions of it are `members`. It decides for the ones without a
/// candidate: the member exists, so the evidence of such a relation rules it
/// out (another type, the SDK, another language) unless its qualifier is
/// `owner` or a name that may stand for it:
///
/// - a type alias that refers to it, directly or through another alias, or
///   whose parser records no target, since nothing proves it is another type;
/// - a renamed import of it: both names are stored at one place, or, in
///   Python, the file binds the qualifier in no way the index knows.
pub(crate) fn relations_written_on(
    conn: &Connection,
    owner: &str,
    member: &str,
    members: &[SymbolHit],
) -> Result<HashSet<i64>> {
    let languages: HashSet<&str> = members.iter().map(|hit| hit.language.as_str()).collect();
    let languages = serde_json::to_string(&languages).unwrap_or_default();
    let mut stmt = conn.prepare_cached(
        "WITH RECURSIVE spelled(name) AS (
             SELECT ?1
             UNION
             SELECT s.name FROM spelled
             JOIN relations r ON r.to_name = spelled.name
             JOIN symbols s ON s.id = r.from_symbol_id AND s.kind = 'type_alias'
         ),
         written(id, qualifier, file_id, language) AS MATERIALIZED (
             SELECT r.id, r.qualifier, s.file_id, f.language
             FROM relations r
             JOIN symbols s ON s.id = r.from_symbol_id
             JOIN files f ON f.id = s.file_id
             WHERE r.to_name = ?2 AND r.external = 0 AND r.qualifier IS NOT NULL
               AND f.language IN (SELECT value FROM json_each(?3))
         ),
         imported(file_id, from_id, line, col) AS MATERIALIZED (
             SELECT s.file_id, s.id, r.line, r.column
             FROM relations r JOIN symbols s ON s.id = r.from_symbol_id
             WHERE r.to_name = ?1 AND r.kind = 'imports'
         ),
         -- Sets, not a lookup per row: a popular qualifier has thousands of
         -- relations, and the planner would read them for each row.
         renamed(file_id, name) AS MATERIALIZED (
             SELECT i.file_id, r.to_name FROM imported i
             JOIN relations r ON r.from_symbol_id = i.from_id AND r.kind = 'imports'
                             AND r.line = i.line AND r.column = i.col
         ),
         untargeted(name) AS MATERIALIZED (
             SELECT q.qualifier FROM (SELECT DISTINCT qualifier FROM written) q
             JOIN symbols s ON s.name = q.qualifier AND s.kind = 'type_alias'
             WHERE NOT EXISTS (SELECT 1 FROM relations r WHERE r.from_symbol_id = s.id)
         )
         SELECT w.id FROM written w
         WHERE w.qualifier IN (SELECT name FROM spelled)
            OR w.qualifier IN (SELECT name FROM untargeted)
            OR (w.file_id, w.qualifier) IN (SELECT file_id, name FROM renamed)
            OR (w.language = 'python'
                AND w.file_id IN (SELECT file_id FROM imported)
                AND NOT EXISTS (SELECT 1 FROM symbols s
                                WHERE s.file_id = w.file_id AND s.name = w.qualifier)
                AND NOT EXISTS (SELECT 1 FROM symbols s
                                JOIN relations r ON r.from_symbol_id = s.id
                                WHERE s.file_id = w.file_id AND r.kind = 'imports'
                                  AND r.to_name = w.qualifier))",
    )?;
    let ids = stmt
        .query_map([owner, member, &languages], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// The start filter keeps a relation unless its candidates are all outside
/// `start`. When `start` is every definition of `name`, a candidate found by
/// name is always inside it, so the filter can only drop a relation reached
/// through an alias of another name (a symbol alias or a TypeScript path
/// alias). With none of those it keeps every row, and the candidate view need
/// not be evaluated to learn that.
fn start_keeps_every_relation(conn: &Connection, name: &str, start: &[i64]) -> Result<bool> {
    let ids = serde_json::to_string(start).unwrap_or_default();
    let (named, inside): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(id IN (SELECT CAST(value AS INTEGER) FROM json_each(?2))), 0)
         FROM symbols WHERE name = ?1",
        rusqlite::params![name, ids],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if usize::try_from(named).ok() != Some(start.len()) || inside != named {
        return Ok(false);
    }
    let aliased: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM symbol_aliases WHERE alias = ?1)
             OR EXISTS (SELECT 1 FROM relations WHERE to_name = ?1
                        AND (substr(module, 1, 2) = '@/' OR substr(module, 1, 1) = '#'))",
        [name],
        |row| row.get(0),
    )?;
    Ok(!aliased)
}

pub(crate) fn direct_relation_page(
    conn: &Connection,
    direction: RelationDirection,
    name: &str,
    scope: ResolvedScope<'_>,
    start: Option<&crate::traversal::Start>,
    limit: usize,
    offset: usize,
) -> Result<RelationPage> {
    // The filter evaluates the candidate view for every relation of the name,
    // which is what a page costs. The ids of all matches come from one pass,
    // so the total and the page share it; only the page's rows are read in full.
    let start = match start {
        // Only where the relation's own name is the one asked about.
        Some(start)
            if !matches!(direction, RelationDirection::Calls)
                && start.written.is_none()
                && start_keeps_every_relation(conn, name, &start.ids)? =>
        {
            None
        }
        other => other,
    };
    let (mut sql, bound) = relation_selection(
        "SELECT r.id",
        direction.predicate(),
        name.to_string(),
        scope,
        start.map(|start| start.ids.as_slice()),
        start.and_then(|start| start.written.as_ref()),
    );
    sql.push_str(" ORDER BY f.relative_path, r.line, r.column, r.id");
    let params: Vec<&dyn rusqlite::ToSql> = bound.iter().map(|b| b.as_ref()).collect();
    let ids = conn
        .prepare_cached(&sql)?
        .query_map(params.as_slice(), |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let total = ids.len();
    let page: Vec<i64> = ids.into_iter().skip(offset).take(limit).collect();
    let hits = if page.is_empty() {
        Vec::new()
    } else {
        let mut sql = format!("{RELATION_COLUMNS}{RELATION_FROM}");
        sql.push_str("r.id IN (SELECT CAST(value AS INTEGER) FROM json_each(?1))");
        let ids: BoundValues = vec![Box::new(serde_json::to_string(&page).unwrap_or_default())];
        query_relation_rows(conn, sql, ids, None, 0)?
    };
    Ok(RelationPage {
        has_more: offset.saturating_add(hits.len()) < total,
        hits,
        total: Some(total),
        offset,
    })
}

/// Which way [`crate::Index::type_hierarchy`] walks from a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HierarchyDirection {
    /// The types it extends or implements.
    Parents,
    /// The types that extend or implement it.
    Children,
}

impl HierarchyDirection {
    /// The relations one level away from the symbols whose ids `?1` holds
    /// as a JSON array: written by them (parents), or with one of them
    /// among their candidates (children). The name filter keeps the
    /// candidate lookup to relations that can match.
    fn predicate(self) -> &'static str {
        match self {
            Self::Parents => {
                "r.kind IN ('extends', 'implements')
                 AND r.from_symbol_id IN (SELECT CAST(value AS INTEGER) FROM json_each(?1))"
            }
            Self::Children => {
                "r.kind IN ('extends', 'implements')
                 AND r.to_name IN (
                     SELECT name FROM symbols
                     WHERE id IN (SELECT CAST(value AS INTEGER) FROM json_each(?1))
                     UNION
                     SELECT alias FROM symbol_aliases
                     WHERE symbol_id IN (SELECT CAST(value AS INTEGER) FROM json_each(?1)))
                 AND EXISTS (SELECT 1 FROM relation_candidates c
                             WHERE c.relation_id = r.id
                               AND c.symbol_id IN (SELECT CAST(value AS INTEGER) FROM json_each(?1)))"
            }
        }
    }
}

/// One edge of an inheritance tree: an `extends`/`implements` relation and
/// how many levels from the queried type it was found.
#[derive(Debug, Clone)]
pub struct HierarchyEdge {
    pub hit: RelationHit,
    pub level: u32,
}

/// What [`crate::Index::type_hierarchy`] found in one direction.
#[derive(Debug, Default)]
pub struct Hierarchy {
    /// How many definitions of the queried name the walk started from.
    pub roots: usize,
    pub edges: Vec<HierarchyEdge>,
    /// The walk stopped at its edge cap with more left.
    pub truncated: bool,
}

/// The `extends`/`implements` relations one level from the symbols `ids`,
/// in `direction`, in path order.
pub(crate) fn hierarchy_edges(
    conn: &Connection,
    direction: HierarchyDirection,
    ids: &[i64],
) -> Result<Vec<RelationHit>> {
    let ids = format!(
        "[{}]",
        ids.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    query_relations(conn, direction.predicate(), ids, ResolvedScope::default())
}

/// A relation's resolution and its evidence from the `relation_candidates`
/// columns: `external`, the candidate `count`, a `member` access (receiver
/// unproven), a `declared` candidate and a `shared_use` of one endpoint.
pub(crate) fn classify(
    external: bool,
    count: i64,
    member: bool,
    declared: bool,
    shared_use: bool,
) -> (Resolution, ResolutionEvidence) {
    match (external, count) {
        (true, _) => (Resolution::External, ResolutionEvidence::Syntax),
        (false, 0) => (Resolution::Unresolved, ResolutionEvidence::None),
        // One use, several declarers of the same endpoint: none is picked.
        (false, _) if shared_use => (Resolution::Ambiguous, ResolutionEvidence::Candidates),
        (false, 1) if !member => (
            Resolution::Resolved,
            if declared {
                ResolutionEvidence::Declared
            } else {
                ResolutionEvidence::Name
            },
        ),
        (false, _) if member => (Resolution::Ambiguous, ResolutionEvidence::Receiver),
        (false, _) => (Resolution::Ambiguous, ResolutionEvidence::Candidates),
    }
}

/// [`classify`]'s resolution alone.
pub(crate) fn resolution_of(
    external: bool,
    count: i64,
    member: bool,
    shared_use: bool,
) -> Resolution {
    classify(external, count, member, false, shared_use).0
}

fn query_relation_rows(
    conn: &Connection,
    mut sql: String,
    mut bound: BoundValues,
    limit: Option<usize>,
    offset: usize,
) -> Result<Vec<RelationHit>> {
    sql.push_str("\n         ORDER BY f.relative_path, r.line, r.column, r.id");
    if let Some(limit) = limit {
        sql.push_str(&format!("\n         LIMIT ?{}", bound.len() + 1));
        bound.push(Box::new(sql_count(limit)));
        sql.push_str(&format!(" OFFSET ?{}", bound.len() + 1));
        bound.push(Box::new(sql_count(offset)));
    }

    let mut stmt = conn.prepare_cached(&sql)?;
    let params: Vec<&dyn rusqlite::ToSql> = bound.iter().map(|b| b.as_ref()).collect();
    let rows = stmt
        .query_map(params.as_slice(), |row| {
            let flags = (
                row.get::<_, bool>(9)?,
                row.get::<_, bool>(12)?,
                row.get::<_, bool>(13)?,
                row.get::<_, bool>(14)?,
            );
            Ok((
                RelationHit {
                    kind: row.get(0)?,
                    from_symbol: row.get(1)?,
                    to_name: row.get(2)?,
                    language: row.get(3)?,
                    relative_path: row.get(4)?,
                    line: row.get(5)?,
                    column: row.get(6)?,
                    depth: 1,
                    relation_id: row.get(7)?,
                    from_symbol_id: row.get(8)?,
                    ..RelationHit::default()
                },
                flags,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut candidates = conn.prepare_cached(
        "SELECT c.symbol_id, f.relative_path, s.line, s.parent, s.kind
         FROM relation_candidates c
         JOIN symbols s ON s.id = c.symbol_id
         JOIN files f ON f.id = s.file_id
         WHERE c.relation_id = ?1
         ORDER BY f.relative_path, s.line",
    )?;
    // Two reasons why the pair (definition ?1, declaration ?2) is not one
    // entity. A class method does not define an instance method. And the header
    // may declare a C function or global: C candidates are not offered to
    // Objective-C, so a pair must not hide that there is one.
    let mut unrelated = conn.prepare_cached(
        "SELECT EXISTS (
             SELECT 1 FROM symbols s
             LEFT JOIN symbol_details a ON a.symbol_id = ?1
             LEFT JOIN symbol_details b ON b.symbol_id = ?2
             WHERE s.id = ?1 AND s.kind = 'method'
               AND instr(COALESCE(a.modifiers, ''), 'static')
                   <> instr(COALESCE(b.modifiers, ''), 'static'))
         OR EXISTS (
             SELECT 1 FROM symbols s
             JOIN symbols c ON c.name = s.name AND c.kind = s.kind AND c.parent IS NULL
             JOIN files f ON f.id = c.file_id
             LEFT JOIN symbol_details d ON d.symbol_id = c.id
             WHERE s.id = ?1 AND s.file_scoped = 0 AND s.parent IS NULL
               AND s.kind IN ('function', 'variable')
               AND f.language IN ('c', 'cpp') AND f.relative_path NOT LIKE '%.h'
               AND instr(COALESCE(d.modifiers, ''), 'static') = 0)",
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for (mut hit, (external, member, declared, shared_use)) in rows {
        let mut count = 0i64;
        let mut only: Option<i64> = None;
        let mut pair: Vec<(i64, String)> = Vec::new();
        let found = candidates.query_map([hit.relation_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                CandidateRef {
                    relative_path: row.get(1)?,
                    line: row.get(2)?,
                    parent: row.get(3)?,
                },
                row.get::<_, String>(4)?,
            ))
        })?;
        for candidate in found {
            let (id, shown, kind) = candidate?;
            count += 1;
            if count <= 2 {
                pair.push((id, kind));
            }
            only = Some(only.map_or(id, |min| min.min(id)));
            if hit.candidates.len() < SHOWN_CANDIDATES {
                hit.candidates.push(shown);
            }
        }
        if count == 2 && hit.language == "objc" {
            let at = objc_definition(&hit.candidates, &pair);
            let split = match at {
                Some(at) => unrelated.query_row([pair[at].0, pair[1 - at].0], |row| row.get(0))?,
                None => false,
            };
            if let Some(at) = at.filter(|_| !split) {
                only = Some(pair[at].0);
                hit.candidates.swap(0, at);
                hit.candidates.truncate(1);
                count = 1;
            }
        }
        let (resolution, evidence) = classify(external, count, member, declared, shared_use);
        hit.target_id = only.filter(|_| resolution == Resolution::Resolved);
        hit.resolution = resolution;
        hit.evidence = evidence;
        hit.candidate_count = count.max(0) as usize;
        out.push(hit);
    }
    Ok(out)
}

/// Which of two Objective-C candidates is the definition when the other is
/// its declaration in a header: same class (or both at file scope) and same
/// kind, one in a `.h` and one in a `.m`. A class name or an external C name
/// is unique in a program, so they are one entity; a `static` one of another
/// file is no candidate. Both stay stored as candidates.
fn objc_definition(shown: &[CandidateRef], pair: &[(i64, String)]) -> Option<usize> {
    let ([a, b], [(_, a_kind), (_, b_kind)]) = (shown, pair) else {
        return None;
    };
    if a.parent != b.parent || a_kind != b_kind {
        return None;
    }
    let ends = |c: &CandidateRef, suffix| c.relative_path.ends_with(suffix);
    match (
        ends(a, ".h") && ends(b, ".m"),
        ends(a, ".m") && ends(b, ".h"),
    ) {
        (true, _) => Some(1),
        (_, true) => Some(0),
        _ => None,
    }
}

/// Calls made by the one symbol row `symbol_id` — the identity-based hop of
/// a forward walk, which can't wander into a same-named definition.
/// At most `limit` of them (`None` = all), in the usual order.
pub(crate) fn calls_from_symbol(
    conn: &Connection,
    symbol_id: i64,
    scope: ResolvedScope<'_>,
    limit: Option<usize>,
) -> Result<Vec<RelationHit>> {
    query_relations_page(
        conn,
        "r.from_symbol_id = ?1 AND r.kind = 'calls'",
        symbol_id,
        scope,
        limit,
        0,
    )
}

/// The `limit` relations of `direction` for `name` after skipping `offset`:
/// a slice of exactly what [`find_calls_scoped`], [`find_callers_scoped`] or
/// [`find_references_scoped`] returns for that direction.
pub(crate) fn relation_hits_page(
    conn: &Connection,
    direction: RelationDirection,
    name: &str,
    scope: ResolvedScope<'_>,
    limit: usize,
    offset: usize,
) -> Result<Vec<RelationHit>> {
    query_relations_page(
        conn,
        direction.predicate(),
        name.to_string(),
        scope,
        Some(limit),
        offset,
    )
}

/// Non-call relations made by the one symbol row `symbol_id` — what it
/// imports, extends, implements or otherwise references.
pub fn dependencies_of_symbol(conn: &Connection, symbol_id: i64) -> Result<Vec<RelationHit>> {
    query_relations(
        conn,
        "r.from_symbol_id = ?1 AND r.kind <> 'calls'",
        symbol_id,
        ResolvedScope::default(),
    )
}

/// `r` may denote the symbol row `?1`: the cheap name tests narrow the
/// relations, the view decides.
const REACHING_SYMBOL: &str = "(r.to_name IN (SELECT name FROM symbols WHERE id = ?1
                                          UNION ALL
                                          SELECT alias FROM symbol_aliases WHERE symbol_id = ?1)
     OR r.id IN (SELECT relation_id FROM ts_alias_candidates WHERE symbol_id = ?1))
     AND EXISTS (SELECT 1 FROM relation_candidates c
                 WHERE c.relation_id = r.id AND c.symbol_id = ?1)";

/// Relations that may denote the one symbol row `symbol_id` — resolved to it,
/// or ambiguous with it among the candidates — optionally only `calls`. A
/// relation resolved to another definition, or from a language that can't
/// name it, is not one of them.
pub(crate) fn relations_reaching_symbol(
    conn: &Connection,
    symbol_id: i64,
    calls_only: bool,
    scope: ResolvedScope<'_>,
    limit: Option<usize>,
) -> Result<Vec<RelationHit>> {
    // A candidate shares its relation's name, one of its aliases, or comes from
    // a TypeScript path alias, so the first test narrows the relations to a
    // few; `symbol_id = ?1` alone would evaluate the view for every relation.
    let predicate = if calls_only {
        "r.kind = 'calls' AND ".to_string() + REACHING_SYMBOL
    } else {
        REACHING_SYMBOL.to_string()
    };
    query_relations_page(conn, &predicate, symbol_id, scope, limit, 0)
}

/// [`relations_reaching_symbol`] for each of `ids` in turn, concatenated and
/// cut at `budget` hits (`None` = all): a relation reaching several of them is
/// listed under each. The candidate view is evaluated once per relation instead
/// of once per symbol, which is what a common name's dozens of definitions cost.
pub(crate) fn relations_reaching_symbols(
    conn: &Connection,
    ids: &[i64],
    calls_only: bool,
    budget: Option<usize>,
) -> Result<Vec<RelationHit>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids_json = serde_json::to_string(ids).unwrap_or_default();
    let in_ids = "(SELECT CAST(value AS INTEGER) FROM json_each(?1))";
    let sql = format!(
        "SELECT c.symbol_id, c.relation_id
         FROM relations r JOIN relation_candidates c ON c.relation_id = r.id
         WHERE {}(r.to_name IN (SELECT name FROM symbols WHERE id IN {in_ids}
                                UNION ALL
                                SELECT alias FROM symbol_aliases WHERE symbol_id IN {in_ids})
                  OR r.id IN (SELECT relation_id FROM ts_alias_candidates
                              WHERE symbol_id IN {in_ids}))
           AND c.symbol_id IN {in_ids}",
        if calls_only {
            "r.kind = 'calls' AND "
        } else {
            ""
        }
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut by_symbol: HashMap<i64, BTreeSet<i64>> = HashMap::new();
    for pair in stmt.query_map([&ids_json], |row| Ok((row.get(0)?, row.get(1)?)))? {
        let (symbol, relation): (i64, i64) = pair?;
        by_symbol.entry(symbol).or_default().insert(relation);
    }
    let related: Vec<i64> = by_symbol
        .values()
        .flatten()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let sql = format!("{RELATION_COLUMNS}{RELATION_FROM}r.id IN (SELECT CAST(value AS INTEGER) FROM json_each(?1))");
    let rows: BoundValues = vec![Box::new(
        serde_json::to_string(&related).unwrap_or_default(),
    )];
    // In the usual order: a symbol's hits keep the relative order of these rows.
    let hits = query_relation_rows(conn, sql, rows, None, 0)?;
    let rank: HashMap<i64, usize> = hits
        .iter()
        .enumerate()
        .map(|(i, h)| (h.relation_id, i))
        .collect();
    let mut out = Vec::new();
    for id in ids {
        let Some(relations) = by_symbol.get(id) else {
            continue;
        };
        let mut mine: Vec<usize> = relations
            .iter()
            .filter_map(|r| rank.get(r).copied())
            .collect();
        mine.sort_unstable();
        out.extend(mine.into_iter().map(|i| hits[i].clone()));
        if budget.is_some_and(|b| out.len() >= b) {
            out.truncate(budget.unwrap_or(usize::MAX));
            break;
        }
    }
    Ok(out)
}

/// Every call made by the one symbol row `symbol_id` — and, unless
/// `calls_only`, every reference — the forward hop of [`crate::path_search`].
pub(crate) fn relations_from_symbol(
    conn: &Connection,
    symbol_id: i64,
    calls_only: bool,
) -> Result<Vec<RelationHit>> {
    let predicate = if calls_only {
        "r.from_symbol_id = ?1 AND r.kind = 'calls'"
    } else {
        "r.from_symbol_id = ?1 AND r.kind IN ('calls', 'references', 'renders')"
    };
    query_relations_page(
        conn,
        predicate,
        symbol_id,
        ResolvedScope::default(),
        None,
        0,
    )
}

/// Every symbol row named `name` within `scope` — the start nodes of a walk.
pub(crate) fn symbol_ids_named(
    conn: &Connection,
    name: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<i64>> {
    Ok(symbols_or_members_named(conn, name, scope)?
        .into_iter()
        .map(|hit| hit.id)
        .collect())
}

/// The symbols named `name` or, when no symbol of the project is and `name` is
/// `Type.member`, every `member` declared in `Type`.
pub(crate) fn symbols_or_members_named(
    conn: &Connection,
    name: &str,
    scope: ResolvedScope<'_>,
) -> Result<Vec<SymbolHit>> {
    let hits = find_symbol_scoped(conn, name, scope)?;
    let Some((owner, member)) = name.rsplit_once('.') else {
        return Ok(hits);
    };
    if !hits.is_empty() || !find_symbol_scoped(conn, name, ResolvedScope::default())?.is_empty() {
        return Ok(hits);
    }
    let mut members = find_symbol_scoped(conn, member, scope)?;
    members.retain(|hit| hit.parent.as_deref() == Some(owner));
    Ok(members)
}

/// Whether any relation is written with exactly this name.
pub(crate) fn is_relation_target(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM relations WHERE to_name = ?1)")?
        .query_row([name], |row| row.get(0))?)
}

/// The symbol rows with the given ids, in id order; unknown ids are skipped.
pub fn symbols_by_ids(conn: &Connection, ids: &[i64]) -> Result<Vec<SymbolHit>> {
    let ids = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_string());
    let mut stmt = conn.prepare_cached(
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE s.id IN (SELECT value FROM json_each(?1))
         ORDER BY s.id",
    )?;
    let rows = stmt
        .query_map([ids], symbol_hit)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// The declaring syntax of every test among `ids` (`join_points` of kind
/// `test`), by symbol id; the first by value when a symbol has several.
pub fn declared_tests(conn: &Connection, ids: &[i64]) -> Result<HashMap<i64, String>> {
    let ids = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_string());
    let mut stmt = conn.prepare_cached(
        "SELECT symbol_id, MIN(value) FROM join_points
         WHERE kind = 'test' AND role = 'declares'
           AND symbol_id IN (SELECT value FROM json_each(?1))
         GROUP BY symbol_id",
    )?;
    let rows = stmt
        .query_map([ids], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Every candidate definition of relation `relation_id`, ordered by path then
/// line: the one target when resolved (and its Objective-C header
/// declaration), all of them when ambiguous, none when unresolved/external.
pub fn relation_candidates(conn: &Connection, relation_id: i64) -> Result<Vec<SymbolHit>> {
    let mut stmt = conn.prepare_cached(
        "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.column, s.parent, s.end_line, s.level, s.id
         FROM relation_candidates c
         JOIN symbols s ON s.id = c.symbol_id
         JOIN files f ON f.id = s.file_id
         WHERE c.relation_id = ?1
         ORDER BY f.relative_path, s.line",
    )?;
    let rows = stmt
        .query_map([relation_id], symbol_hit)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// One symbol's stored declaration details (ADR-034). `None` columns are
/// unknown; see `mct_core::SymbolDetail` for what each field means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclarationDetails {
    pub signature: Option<String>,
    pub return_type: Option<String>,
    /// `syntax` or `doc`, for `return_type`.
    pub return_source: Option<String>,
    pub visibility: Option<String>,
    /// Sorted; empty when none is known.
    pub modifiers: Vec<String>,
    pub generics: Option<String>,
    pub parameters_known: bool,
    /// In declaration order; empty unless `parameters_known`.
    pub parameters: Vec<DeclaredParameter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredParameter {
    pub name: Option<String>,
    pub type_text: Option<String>,
    /// `syntax` or `doc`, for `type_text`.
    pub type_source: Option<String>,
    pub default_text: Option<String>,
    /// `positional`, `receiver`, `variadic`, `keyword_only` or `keyword_variadic`.
    pub kind: String,
}

/// The stored details of the symbol named `name` declared at
/// `relative_path:line`, or `None` when its parser recorded none.
pub fn symbol_details(
    conn: &Connection,
    relative_path: &str,
    line: u32,
    name: &str,
) -> Result<Option<DeclarationDetails>> {
    let row = conn
        .prepare_cached(
            "SELECT d.symbol_id, d.signature, d.return_type, d.return_source, d.visibility,
                    d.modifiers, d.generics, d.parameters_known
             FROM symbol_details d
             JOIN symbols s ON s.id = d.symbol_id
             JOIN files f ON f.id = s.file_id
             WHERE f.relative_path = ?1 AND s.line = ?2 AND s.name = ?3
             ORDER BY s.id LIMIT 1",
        )?
        .query_row(params![relative_path, line, name], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                DeclarationDetails {
                    signature: row.get(1)?,
                    return_type: row.get(2)?,
                    return_source: row.get(3)?,
                    visibility: row.get(4)?,
                    modifiers: row
                        .get::<_, Option<String>>(5)?
                        .map(|m| m.split(' ').map(str::to_string).collect())
                        .unwrap_or_default(),
                    generics: row.get(6)?,
                    parameters_known: row.get(7)?,
                    parameters: Vec::new(),
                },
            ))
        })
        .optional()?;
    let Some((symbol_id, mut details)) = row else {
        return Ok(None);
    };
    let mut stmt = conn.prepare_cached(
        "SELECT name, type_text, type_source, default_text, kind
         FROM symbol_parameters WHERE symbol_id = ?1 ORDER BY position",
    )?;
    details.parameters = stmt
        .query_map([symbol_id], |row| {
            Ok(DeclaredParameter {
                name: row.get(0)?,
                type_text: row.get(1)?,
                type_source: row.get(2)?,
                default_text: row.get(3)?,
                kind: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(details))
}

/// The names of the types marked `Modifier::Namespace` by file, in one file or
/// in the whole index.
pub fn namespace_types(
    conn: &Connection,
    relative_path: Option<&str>,
) -> Result<std::collections::HashMap<String, std::collections::HashSet<String>>> {
    let mut stmt = conn.prepare_cached(
        "SELECT f.relative_path, s.name
         FROM symbol_details d
         JOIN symbols s ON s.id = d.symbol_id
         JOIN files f ON f.id = s.file_id
         WHERE instr(d.modifiers, 'namespace') AND (?1 IS NULL OR f.relative_path = ?1)",
    )?;
    let mut by_file = std::collections::HashMap::<_, std::collections::HashSet<_>>::new();
    for row in stmt.query_map([relative_path], |row| Ok((row.get(0)?, row.get(1)?)))? {
        let (file, name) = row?;
        by_file.entry(file).or_default().insert(name);
    }
    Ok(by_file)
}

/// The stored declaration header of each symbol in `ids` that has one,
/// keyed by symbol id; ids without a stored header are absent.
pub fn stored_signatures(
    conn: &Connection,
    ids: &[i64],
) -> Result<std::collections::HashMap<i64, String>> {
    let ids = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_string());
    let mut stmt = conn.prepare_cached(
        "SELECT symbol_id, signature FROM symbol_details
         WHERE signature IS NOT NULL AND symbol_id IN (SELECT value FROM json_each(?1))",
    )?;
    let rows = stmt
        .query_map([ids], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// How many symbols have stored declaration details.
pub fn symbol_detail_count(conn: &Connection) -> Result<usize> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM symbol_details", [], |r| r.get(0))?;
    Ok(usize::try_from(n).unwrap_or(0))
}

#[cfg(test)]
mod referenced_symbols_tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use rusqlite::Connection;

    use super::{referenced_symbols, ReferencedSymbols};
    use crate::{ExcludeSet, Index};

    /// `referenced_symbols` as it was before the candidate checks were
    /// ordered cheapest-first: the reference the rewrite must equal.
    fn reference(conn: &Connection, kinds: &[&str]) -> ReferencedSymbols {
        let kinds_sql = vec!["?"; kinds.len()].join(", ");
        let sql = format!(
            "WITH homonyms AS (
                 SELECT name FROM symbols GROUP BY name
                 HAVING COUNT(*) > 1 AND SUM(kind IN ({kinds_sql})) > 0
             ),
             resolved_names AS MATERIALIZED (
                 SELECT h.name FROM homonyms h
                 WHERE NOT EXISTS (
                     SELECT 1 FROM relations r
                     WHERE r.to_name = h.name AND r.external = 0
                       AND (r.member = 1
                            OR (SELECT COUNT(*) FROM (SELECT 1 FROM relation_candidates c
                                                      WHERE c.relation_id = r.id LIMIT 2)) <> 1))
             )
             SELECT r.to_name, NULL, NULL, NULL
             FROM relations r
             JOIN symbols caller ON caller.id = r.from_symbol_id
             WHERE r.external = 0
               AND r.to_name NOT IN (SELECT name FROM resolved_names)
               AND (r.kind <> 'calls'
                    OR r.to_name <> caller.name
                    OR (SELECT COUNT(*) FROM symbols s WHERE s.name = r.to_name) > 1)
             UNION
             SELECT r.to_name, f.relative_path, s.line, s.name
             FROM relations r
             JOIN relation_candidates c ON c.relation_id = r.id
             JOIN symbols s ON s.id = c.symbol_id
             JOIN files f ON f.id = s.file_id
             WHERE r.external = 0
               AND (r.to_name IN (SELECT name FROM resolved_names)
                    OR (r.target_path IS NOT NULL
                        AND r.to_name IN (SELECT alias FROM symbol_aliases)))
               AND NOT (r.kind = 'calls' AND s.id = r.from_symbol_id)"
        );
        let mut stmt = conn.prepare(&sql).unwrap();
        let rows = stmt
            .query_map(rusqlite::params_from_iter(kinds), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .unwrap();
        let mut out = ReferencedSymbols::default();
        for row in rows {
            match row.unwrap() {
                (_, Some(path), Some(line), Some(name)) => {
                    out.symbols
                        .entry(path)
                        .or_default()
                        .entry(line as u32)
                        .or_default()
                        .insert(name);
                }
                (to_name, ..) => {
                    out.names.insert(to_name);
                }
            }
        }
        out
    }

    /// Homonyms across files, relations with and without a qualifier, member
    /// accesses, an alias, a self call and a relation that stays unparsed, so
    /// each way a name resolves or fails to resolve is present.
    pub(super) fn fixture() -> (tempfile::TempDir, Index) {
        let dir = tempfile::tempdir().unwrap();
        let index = Index::open_in_memory(dir.path(), ExcludeSet::default()).unwrap();
        let c = &index.conn;
        for f in 1..=4 {
            c.execute(
                "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (?1, ?2, 'rust', 'h', 0)",
                rusqlite::params![f, format!("src/f{f}.rs")],
            )
            .unwrap();
        }
        let mut id = 0;
        for f in 1..=4 {
            for (name, kind, parent) in [
                ("new", "function", Some("A")),
                ("new", "function", Some("B")),
                ("only", "function", None),
                ("same", "function", None),
                ("pair", "struct", None),
                (if f < 3 { "twin" } else { "solo" }, "function", None),
            ] {
                id += 1;
                c.execute(
                    "INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 1)",
                    rusqlite::params![id, f, name, kind, parent, id],
                )
                .unwrap();
            }
        }
        // A name whose every relation resolves to exactly one of its symbols.
        for (id, file, parent) in [(101, 1, "P"), (102, 2, "Q")] {
            c.execute(
                "INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len)
                 VALUES (?1, ?2, 'uniq', 'function', ?3, ?1, 1, 1)",
                rusqlite::params![id, file, parent],
            )
            .unwrap();
        }
        c.execute(
            "INSERT INTO symbol_aliases (symbol_id, alias) VALUES (3, 'aliased')",
            [],
        )
        .unwrap();
        // (from symbol, kind, to_name, qualifier, member, targets_parsed)
        let relations = [
            (1, "calls", "new", Some("A"), 0, 1),
            (7, "calls", "new", Some("B"), 0, 1),
            (13, "calls", "new", None, 0, 1),
            (2, "calls", "only", None, 0, 1),
            (3, "calls", "same", Some("A"), 0, 1),
            (9, "calls", "same", Some("A"), 1, 1),
            (4, "calls", "same", None, 0, 0),
            (4, "calls", "same", None, 0, 1),
            (5, "references", "pair", None, 0, 1),
            (6, "calls", "twin", Some("A"), 0, 1),
            (12, "calls", "twin", Some("C"), 0, 1),
            (6, "calls", "solo", None, 0, 1),
            (3, "calls", "aliased", None, 0, 1),
            (3, "calls", "only", None, 0, 1),
            (2, "calls", "uniq", Some("P"), 0, 1),
            (3, "calls", "uniq", Some("Q"), 0, 1),
        ];
        for (n, (from, kind, to, qualifier, member, parsed)) in relations.into_iter().enumerate() {
            c.execute(
                "INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len,
                                       qualifier, member, targets_parsed)
                 VALUES (?1, ?2, ?3, ?4, 1, 1, ?5, ?6, ?7)",
                rusqlite::params![from, kind, to, n as i64 + 1, qualifier, member, parsed],
            )
            .unwrap();
        }
        index.refresh_relation_candidates().unwrap();
        (dir, index)
    }

    #[test]
    fn ordering_the_candidate_checks_leaves_the_referenced_set_unchanged() {
        let (_dir, index) = fixture();
        let kinds = ["function", "struct"];
        let want = reference(&index.conn, &kinds);
        assert!(!want.names.is_empty() && !want.symbols.is_empty());
        let got = referenced_symbols(&index.conn, &kinds).unwrap();
        assert_eq!(got.names, want.names);
        assert_eq!(got.symbols, want.symbols);
    }
}

#[cfg(test)]
mod relation_page_tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use rusqlite::Connection;

    use super::referenced_symbols_tests::fixture;
    use super::{
        direct_relation_page, query_relation_rows, relation_selection, relations_reaching_symbol,
        relations_reaching_symbols, BoundValues, RelationDirection, ResolvedScope,
        RELATION_COLUMNS, RELATION_FROM,
    };
    use super::{find_references_scoped, relation_candidates, Resolution, SHOWN_CANDIDATES};

    /// `direct_relation_page` as it was before the start filter read the
    /// candidates once per relation and the page shared the filter's pass: the
    /// reference the rewrite must equal. Returns the total and the page.
    fn reference(
        conn: &Connection,
        direction: RelationDirection,
        name: &str,
        start: Option<&[i64]>,
        window: (usize, usize),
    ) -> (usize, String) {
        let mut sql = format!("{RELATION_COLUMNS}{RELATION_FROM}{}", direction.predicate());
        let mut bound: BoundValues = vec![Box::new(name.to_string())];
        if let Some(start) = start {
            sql.push_str(" AND (r.external = 1 OR NOT EXISTS (SELECT 1 FROM relation_candidates c WHERE c.relation_id = r.id)");
            if !start.is_empty() {
                sql.push_str(" OR EXISTS (SELECT 1 FROM relation_candidates c WHERE c.relation_id = r.id AND c.symbol_id IN (SELECT CAST(value AS INTEGER) FROM json_each(?2)))");
                let ids: Vec<String> = start.iter().map(ToString::to_string).collect();
                bound.push(Box::new(format!("[{}]", ids.join(","))));
            }
            sql.push(')');
        }
        let params: Vec<&dyn rusqlite::ToSql> = bound.iter().map(|b| b.as_ref()).collect();
        let total: i64 = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM ({sql})"),
                params.as_slice(),
                |r| r.get(0),
            )
            .unwrap();
        let hits = query_relation_rows(conn, sql, bound, Some(window.0), window.1).unwrap();
        (total as usize, format!("{hits:?}"))
    }

    #[test]
    fn the_first_callers_are_the_prefix_of_every_caller() {
        let (_dir, index) = fixture();
        let conn = &index.conn;
        for name in [
            "new", "same", "only", "uniq", "aliased", "twin", "solo", "pair", "missing",
        ] {
            let all = super::find_callers_scoped(conn, name, ResolvedScope::default()).unwrap();
            for limit in [0, 1, 3, 100] {
                let first = super::find_callers_first(conn, name, limit).unwrap();
                assert_eq!(
                    format!("{first:?}"),
                    format!("{:?}", &all[..all.len().min(limit)]),
                    "{name} {limit}"
                );
            }
        }
    }

    #[test]
    fn a_relation_page_equals_the_one_the_two_pass_query_gave() {
        let (_dir, index) = fixture();
        let conn = &index.conn;
        let starts: [Option<&[i64]>; 5] = [
            None,
            Some(&[]),
            Some(&[1]),
            Some(&[2, 8]),
            Some(&[1, 2, 7, 8, 13, 14]),
        ];
        let mut compared = 0;
        for direction in [
            RelationDirection::References,
            RelationDirection::Callers,
            RelationDirection::Calls,
        ] {
            for name in ["new", "same", "only", "uniq", "aliased", "twin", "missing"] {
                let named: Vec<i64> = conn
                    .prepare("SELECT id FROM symbols WHERE name = ?1 ORDER BY id")
                    .unwrap()
                    .query_map([name], |row| row.get(0))
                    .unwrap()
                    .collect::<rusqlite::Result<_>>()
                    .unwrap();
                let every = Some(named.as_slice());
                for start in starts.into_iter().chain([every]) {
                    for window in [(50, 0), (1, 0), (2, 1), (3, 10)] {
                        let (total, hits) = reference(conn, direction, name, start, window);
                        let from = start.map(|ids| crate::traversal::Start {
                            name,
                            ids: ids.to_vec(),
                            written: None,
                        });
                        let page = direct_relation_page(
                            conn,
                            direction,
                            name,
                            ResolvedScope::default(),
                            from.as_ref(),
                            window.0,
                            window.1,
                        )
                        .unwrap();
                        assert_eq!(
                            page.total,
                            Some(total),
                            "{direction:?} {name} {start:?} {window:?}"
                        );
                        assert_eq!(page.offset, window.1);
                        assert_eq!(page.has_more, window.1 + page.hits.len() < total);
                        assert_eq!(
                            format!("{:?}", page.hits),
                            hits,
                            "{direction:?} {name} {start:?} {window:?}"
                        );
                        compared += usize::from(total > 0);
                    }
                }
            }
        }
        assert!(compared > 20, "the fixture must exercise real pages");
    }

    /// `relations_reaching_symbol` as it was, filtering the whole candidate
    /// view by symbol: the reference the pinned lookup must equal.
    fn reaching_reference(
        conn: &Connection,
        symbol_id: i64,
        calls_only: bool,
        limit: Option<usize>,
    ) -> String {
        let predicate = if calls_only {
            "r.kind = 'calls' AND r.id IN (SELECT relation_id FROM relation_candidates WHERE symbol_id = ?1)"
        } else {
            "r.id IN (SELECT relation_id FROM relation_candidates WHERE symbol_id = ?1)"
        };
        let (sql, bound) = relation_selection(
            RELATION_COLUMNS,
            predicate,
            symbol_id,
            ResolvedScope::default(),
            None,
            None,
        );
        format!(
            "{:?}",
            query_relation_rows(conn, sql, bound, limit, 0).unwrap()
        )
    }

    #[test]
    fn the_relations_reaching_a_symbol_equal_the_whole_view_filter() {
        let (_dir, index) = fixture();
        let conn = &index.conn;
        let mut reached = 0;
        for symbol_id in (1..=24).chain([101, 102, 999]) {
            for calls_only in [true, false] {
                for limit in [None, Some(1), Some(50)] {
                    let want = reaching_reference(conn, symbol_id, calls_only, limit);
                    let got = relations_reaching_symbol(
                        conn,
                        symbol_id,
                        calls_only,
                        ResolvedScope::default(),
                        limit,
                    )
                    .unwrap();
                    assert_eq!(
                        format!("{got:?}"),
                        want,
                        "{symbol_id} {calls_only} {limit:?}"
                    );
                    reached += usize::from(!got.is_empty());
                }
            }
        }
        assert!(reached > 10, "the fixture must exercise real hits");
    }

    /// The first hop of `find_referrers_of` as it was: one lookup per start
    /// symbol, each asked for what is left of the budget.
    fn per_symbol_first_hop(
        conn: &Connection,
        ids: &[i64],
        calls_only: bool,
        budget: usize,
    ) -> String {
        let mut hits = Vec::new();
        for &id in ids {
            let want = (budget != usize::MAX).then(|| budget - hits.len());
            hits.extend(
                relations_reaching_symbol(conn, id, calls_only, ResolvedScope::default(), want)
                    .unwrap(),
            );
            if hits.len() >= budget {
                break;
            }
        }
        format!("{hits:?}")
    }

    #[test]
    fn one_pass_over_the_start_symbols_gives_the_per_symbol_first_hop() {
        let (_dir, index) = fixture();
        let conn = &index.conn;
        let sets: [&[i64]; 6] = [
            &[1],
            &[1, 7, 13, 19],
            &[19, 13, 7, 1],
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            &[101, 102, 999, 3, 3],
            &[],
        ];
        let mut reached = 0;
        for ids in sets {
            for calls_only in [true, false] {
                for budget in [1, 2, 5, 1000, usize::MAX] {
                    let want = per_symbol_first_hop(conn, ids, calls_only, budget);
                    let cap = (budget != usize::MAX).then_some(budget);
                    let got = relations_reaching_symbols(conn, ids, calls_only, cap).unwrap();
                    assert_eq!(format!("{got:?}"), want, "{ids:?} {calls_only} {budget}");
                    reached += usize::from(!got.is_empty());
                }
            }
        }
        assert!(reached > 10, "the fixture must exercise real hits");
    }

    #[test]
    fn a_hits_candidate_facts_are_those_of_its_relation_candidates() {
        let (_dir, index) = fixture();
        let conn = &index.conn;
        let mut with_candidates = 0;
        for name in [
            "new", "same", "only", "uniq", "aliased", "twin", "solo", "pair",
        ] {
            for hit in find_references_scoped(conn, name, ResolvedScope::default()).unwrap() {
                let all = relation_candidates(conn, hit.relation_id).unwrap();
                assert_eq!(hit.candidate_count, all.len(), "{name} {}", hit.relation_id);
                let shown: Vec<_> = all
                    .iter()
                    .take(SHOWN_CANDIDATES)
                    .map(|c| (c.relative_path.clone(), c.line, c.parent.clone()))
                    .collect();
                let got: Vec<_> = hit
                    .candidates
                    .iter()
                    .map(|c| (c.relative_path.clone(), c.line, c.parent.clone()))
                    .collect();
                assert_eq!(got, shown, "{name} {}", hit.relation_id);
                if hit.resolution == Resolution::Resolved {
                    assert_eq!(hit.target_id, all.iter().map(|c| c.id).min());
                } else {
                    assert_eq!(hit.target_id, None);
                }
                with_candidates += usize::from(!all.is_empty());
            }
        }
        assert!(
            with_candidates > 5,
            "the fixture must exercise real candidates"
        );
    }
}
