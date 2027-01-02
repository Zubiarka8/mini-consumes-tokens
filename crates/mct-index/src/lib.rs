//! SQLite-backed storage and query layer for the symbol graph. Same schema
//! for every language (a `language` column on `files`, not per-language
//! tables) — this crate knows about SQLite and git, never about any specific
//! language's grammar.

mod assets;
mod candidates;
pub mod catalog;
pub mod clean;
mod context_budget;
pub mod coordination;
mod cycles;
mod dead_code;
mod dependency_graph;
mod diff_impact;
mod duplicates;
mod error;
mod exclude;
mod file_role;
mod file_tree;
mod go_packages;
mod incidents;
mod index_compare;
mod indexer;
mod join_resolution;
mod jvm;
pub mod luarocks;
mod manifests;
mod parallel_parse;
mod path_search;
mod queries;
mod read_limits;
pub mod reviews;
mod schema;
mod search;
mod semantic;
mod symbol_changes;
mod traversal;
mod vite;

pub use assets::{
    read_glb_json_chunk, AssetError, ASSET_EXTENSIONS, ASSET_LANGUAGE, MAX_GLTF_JSON_BYTES,
};
pub use catalog::query::{
    FilePage, FileQueryError, FileQueryInput, DEFAULT_FILE_LIMIT, MAX_FILE_LIMIT,
};
pub use catalog::CatalogEntry;
pub use context_budget::{
    select, Basis, BudgetError, Candidate, ContextBudget, DetailLevel, EstimatedCounter, Evidence,
    SelectedRow, Selection, TokenCount, TokenCounter, MAX_BUDGET_RESULTS, MAX_BUDGET_TOKENS,
};
pub use cycles::find_cycles;
pub use dead_code::{
    find_dead_code_candidates, looks_like_test_name, scan_dead_code, test_evidence, DeadCodeScan,
    EntryPointNote, DEAD_CODE_ENTRY_POINT_NAMES, DEAD_CODE_KIND_ALLOWLIST,
};
pub use dependency_graph::{DependencyEdge, DependencyGraph};
pub use diff_impact::{
    AffectedDefinition, ChangedFile, DiffImpact, GitDiff, RemovedDefinition, MAX_TRACED,
    MINIFIED_LINE, TEST_DEPTH,
};
pub use duplicates::{
    find_duplicate_groups, AlignedDifference, BlockBudgetKind, BlockOccurrence, CallShape,
    ContextAspect, ContextComparison, ContextEvidence, ContextStatus, DifferenceKind,
    DuplicateGroup, DuplicateMember, DuplicateOptions, DuplicateRanking, DuplicateReport,
    EvidenceWarning, GeneratedCodeHandling, GroupEvidence, GroupPriority, GroupSubgroups,
    GroupVerdict, IdentifierPattern, Normalization, PartialBlock, PartialBlockBudget,
    PartialBlockReport, PriorityLevel, SkipReason, SkippedCandidate, Subgroup, SubgroupBasis,
    SubgroupStatus, TrivialCallPolicy, TypeEvidence, VerdictCounts, VerdictLevel, VerdictReason,
    WarningCode, DEFAULT_BLOCK_MAX_BLOCKS, DEFAULT_BLOCK_MAX_COMPARISONS,
    DEFAULT_BLOCK_MAX_WINDOWS, DEFAULT_BLOCK_MIN_LINES, DEFAULT_BLOCK_MIN_TOKENS,
    DEFAULT_MIN_LINES, DEFAULT_MIN_TOKENS, DUPLICATE_KIND_ALLOWLIST, EVIDENCE_NOT_EVALUATED,
    MAX_DIFFERENCE_TEXT_CHARS, MAX_EXCERPT_LINES, MAX_EXCERPT_LINE_CHARS, MAX_LISTED_DIFFERENCES,
    MAX_LISTED_SUBGROUPS, MAX_LISTED_SUBGROUP_MEMBERS, MAX_SUBGROUP_VALUES,
    PARTIAL_BLOCKS_NOT_EVALUATED,
};
pub use error::{IndexError, Result};
pub use exclude::{
    read_ignore_file, ExcludeSet, GITIGNORE_IMPORT_DIRECTIVE, IGNORE_FILE_NAME,
    IGNORE_FILE_TEMPLATE,
};
pub use file_role::{file_role, path_role, FileRole};
pub use file_tree::FileTreeNode;
pub use incidents::{log_incident, Incident};
pub use index_compare::{
    compare_indexes, compare_rows, IndexComparison, IndexRows, OutcomeChange, RowChanges,
    COMPARE_EXAMPLES,
};
pub use indexer::{
    AliasSource, CaseMismatch, CategoryCount, DependencyInfo, IndexStatus, IndexedFile,
    IndexingDiagnostics, LanguageCoverage, ManifestDependencies, ReindexReport, UnsupportedFile,
    UnsupportedKind,
};
pub use path_search::{PathSearch, PathStep, MAX_PATH_SYMBOLS};
pub use queries::{
    CandidateRef, DeclarationDetails, DeclaredParameter, Hierarchy, HierarchyDirection,
    HierarchyEdge, QueryScope, ReferencedSymbols, RelationDirection, RelationHit, RelationPage,
    Resolution, ResolutionEvidence, SymbolHit, SymbolListEntry, SymbolMatchMode, TestEntry,
    TestEvidence, TestPage, SHOWN_CANDIDATES,
};
pub use read_limits::{read_repository_file, DEFAULT_MAX_FILE_BYTES, MAX_FILE_BYTES_ENV};
pub use search::{
    exact_phrase, is_php_qualified_query, search_words, split_identifier, LiteralHit,
    MAX_LITERAL_HITS,
};
pub use semantic::{
    classify_query, embedding_text, Embedder, EmbeddingCoverage, HybridHit, PendingEmbeddings,
    QueryIntent, SemanticHit, SymbolContext, EMBEDDING_TEXT_VERSION, EXACT_PHRASE_BOOST, RRF_K,
    SEMANTIC_CANDIDATES,
};

use queries::ResolvedScope;

use std::path::{Path, PathBuf};

use mct_core::LanguageRegistry;
use rusqlite::{Connection, OptionalExtension};

/// Early-stop budget for a `find_*_bfs` walk. At `depth <= 1` the walk is a
/// single query identical to the plain single-hop method, which has always
/// returned every direct hit uncapped — that invariant must hold regardless
/// of `limit`/`offset`, or the reported total would silently shrink to the
/// budget. Only a genuine multi-hop walk (`depth > 1`) is bounded, since an
/// unbounded traversal has no pre-existing "true total" to preserve.
fn bfs_budget(depth: u32, limit: usize, offset: usize) -> usize {
    if depth <= 1 {
        usize::MAX
    } else {
        limit.saturating_add(offset)
    }
}

/// Prepared-statement cache capacity, raised from rusqlite's default of 16.
///
/// The query layer uses `prepare_cached`, which keys on the SQL string, and
/// scoping multiplies the distinct shapes: each of the four lookups can be
/// built with no path predicate, an exact-file one or a directory-prefix one,
/// times with-or-without a language predicate, plus `list_symbols`' own
/// kind/language combinations. That is a few dozen shapes in total — a fixed,
/// statically bounded set, since only static fragments are ever concatenated —
/// so one cache slot each keeps a multi-hop BFS from recompiling identical SQL
/// at every level (§C3 of `investigacion.md`).
const STATEMENT_CACHE_CAPACITY: usize = 64;

/// SQLite's default page cache is 2 MB, so the random rowid lookups of the
/// candidate queries on a large index go to `pread` again and again. A
/// negative `cache_size` is in KiB; pages are only allocated as they are read.
/// `mmap_size` and `temp_store` were measured and added nothing on top.
const PAGE_CACHE_KIB: i64 = 64 * 1024;

/// A callback run against the freshly updated index after a successful
/// reindex. Its failure never fails the reindex; it becomes a
/// [`ReindexReport::warnings`] entry.
pub type PostReindexHook = Box<dyn Fn(&Index) -> Result<()> + Send>;

/// Navigation metadata read in one consistent SQLite snapshot, without source bodies.
#[derive(Debug)]
pub struct NavigationSnapshot {
    pub files: Vec<IndexedFile>,
    pub symbols: Vec<SymbolListEntry>,
    pub imports: Vec<DependencyEdge>,
}

/// Pins all SQLite reads made through an [`Index`] to one committed state.
/// The first metadata read establishes the WAL snapshot; dropping this guard
/// ends the transaction without writing.
/// Held by the process that maintains an index in the background; see
/// [`Index::try_acquire_maintainer`]. Dropping it hands the role over.
#[derive(Debug)]
pub struct MaintainerLease {
    _guard: Option<coordination::Guard>,
}

pub struct IndexReadSnapshot<'a> {
    _transaction: rusqlite::Transaction<'a>,
    generation: u64,
}

impl IndexReadSnapshot<'_> {
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// A read transaction pinned by [`Index::publication_snapshot`], with the
/// ignore rules loaded for it.
pub struct PublicationSnapshot<'a> {
    index: &'a Index,
    _transaction: rusqlite::Transaction<'a>,
    /// Zero for an index no reindex has published yet.
    pub generation: u64,
    /// Unique to the publication that committed these rows; `None` when the
    /// last publication did not record one for this generation (a version
    /// without ids), or the stored id is malformed.
    pub publication: Option<String>,
    /// The project's patterns in force, in rule order.
    pub exclusions: Vec<String>,
    rules_generation: u64,
}

impl PublicationSnapshot<'_> {
    /// [`Index::navigation_snapshot`] from the pinned transaction and the
    /// loaded rules, without reloading them.
    pub fn navigation(&self) -> Result<NavigationSnapshot> {
        self.index.navigation_rows()
    }

    /// False when another holder of the shared rules reloaded different ones
    /// since the snapshot, so [`Self::navigation`] may not match
    /// [`Self::exclusions`].
    pub fn rules_unchanged(&self) -> bool {
        self.index.exclude.generation() == self.rules_generation
    }
}

/// 128 random bits from the standard library's per-process hash keys.
pub(crate) fn random_publication_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let half = || {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos()),
        );
        hasher.write_u32(std::process::id());
        hasher.finish()
    };
    format!("{:016x}{:016x}", half(), half())
}

pub(crate) fn parse_published_generation(value: Option<String>) -> Result<u64> {
    match value {
        None => Ok(0),
        Some(value) => value
            .parse::<i64>()
            .ok()
            .filter(|generation| *generation >= 0)
            .map(|generation| generation as u64)
            .ok_or(IndexError::InvalidGenerationMetadata(value)),
    }
}

/// One open connection to a project's `.mct-index/index.sqlite3`.
pub struct Index {
    conn: Connection,
    // Declared after conn: SQLite closes before shared ownership releases.
    access: Option<coordination::DatabaseAccess>,
    /// Canonicalized project root — every relative path stored in the
    /// database is validated against this to reject path traversal.
    root: PathBuf,
    exclude: ExcludeSet,
    /// The [`ExcludeSet::generation`] the last full reindex applied. Behind
    /// the set's current generation, rows of paths its rules now exclude may
    /// still be stored ([`Index::apply_exclusion_changes`]).
    applied_exclusions: u64,
    /// Runs after a successful [`Index::reindex`] or [`Index::reindex_paths`]
    /// that published a change; see [`Index::set_post_reindex_hook`].
    post_reindex: Option<PostReindexHook>,
    /// Hook failures from reindexes whose report never reaches the caller
    /// ([`Index::apply_exclusion_changes`]); see [`Index::take_warnings`].
    pending_warnings: Vec<String>,
    /// Incidents found by the reindex in progress, logged once it commits.
    pending_incidents: std::cell::RefCell<Vec<incidents::Pending>>,
    /// The path catalog's rules fingerprint for the registry last indexed
    /// with, keyed by that registry's address (see `catalog::store`).
    catalog_rules: std::cell::RefCell<Option<(usize, String)>>,
    /// Whether the post-reindex hook has succeeded on this connection. Until
    /// it has, it runs even after a run that published nothing, so derived
    /// views (the Obsidian vault) are written once per process.
    post_reindex_done: bool,
    /// Process-local completion time of the last run, changed or not;
    /// [`IndexStatus::last_verified_at`].
    last_verified_at: Option<i64>,
    /// Process-local completion time of the last full walk without an
    /// unreadable path that published nothing.
    last_full_verified_at: Option<i64>,
    /// Parse threads a full reindex uses; `None` reads
    /// `MCT_INDEX_WORKERS`, else the machine's parallelism up to 8.
    parse_workers: Option<usize>,
}

impl Index {
    /// How many files, fixtures aside, are absent from the index because
    /// they failed to parse: relation answers cannot see inside them.
    pub fn unparsed_file_count(&self) -> Result<usize> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT relative_path FROM index_issues WHERE issue_kind = 'syntax_error'",
        )?;
        let paths = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(paths
            .iter()
            .filter(|path| path_role(path) != FileRole::Fixture)
            .count())
    }

    /// Opens an existing index without creating it, changing journal settings,
    /// or migrating its schema. An incompatible schema is an explicit error.
    pub fn open_existing_read_only(
        root: &Path,
        db_path: &Path,
        exclude: ExcludeSet,
    ) -> Result<Self> {
        let root = root.canonicalize().map_err(|source| IndexError::Io {
            path: root.display().to_string(),
            source,
        })?;
        let access = coordination::DatabaseAccess::shared(db_path, coordination::DEFAULT_TIMEOUT)
            .map_err(|e| IndexError::Coordination(e.to_string()))?;
        let conn =
            Connection::open_with_flags(db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if schema::migrations().pending_migrations(&conn)? != 0 {
            return Err(IndexError::IncompatibleReadOnlySchema);
        }
        conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE_CAPACITY);
        conn.pragma_update(None, "cache_size", -PAGE_CACHE_KIB)?;
        search::register_functions(&conn)?;
        Ok(Self {
            conn,
            access: Some(access),
            root,
            applied_exclusions: exclude.generation(),
            exclude,
            post_reindex: None,
            pending_warnings: Vec::new(),
            pending_incidents: std::cell::RefCell::new(Vec::new()),
            catalog_rules: std::cell::RefCell::new(None),
            post_reindex_done: false,
            parse_workers: None,
            last_verified_at: None,
            last_full_verified_at: None,
        })
    }

    /// Opens (creating if needed) the index database at `db_path` for the
    /// project rooted at `root`, applying pending migrations.
    pub fn open(root: &Path, db_path: &Path, exclude: ExcludeSet) -> Result<Self> {
        let root = root.canonicalize().map_err(|source| IndexError::Io {
            path: root.display().to_string(),
            source,
        })?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| IndexError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let (conn, access) = coordination::DatabaseAccess::open_with_setup(
            db_path,
            &schema::migrations(),
            search::register_functions,
        )
        .map_err(|e| IndexError::Coordination(e.to_string()))?;
        conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE_CAPACITY);
        conn.pragma_update(None, "cache_size", -PAGE_CACHE_KIB)?;
        search::register_functions(&conn)?;
        Ok(Self {
            conn,
            access: Some(access),
            root,
            applied_exclusions: exclude.generation(),
            exclude,
            post_reindex: None,
            pending_warnings: Vec::new(),
            pending_incidents: std::cell::RefCell::new(Vec::new()),
            catalog_rules: std::cell::RefCell::new(None),
            post_reindex_done: false,
            parse_workers: None,
            last_verified_at: None,
            last_full_verified_at: None,
        })
    }

    /// Opens an in-memory index, used by tests.
    #[doc(hidden)]
    pub fn open_in_memory(root: &Path, exclude: ExcludeSet) -> Result<Self> {
        let root = root.canonicalize().map_err(|source| IndexError::Io {
            path: root.display().to_string(),
            source,
        })?;
        let mut conn = Connection::open_in_memory()?;
        conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE_CAPACITY);
        conn.pragma_update(None, "foreign_keys", "ON")?;
        search::register_functions(&conn)?;
        schema::migrations().to_latest(&mut conn)?;
        Ok(Self {
            conn,
            access: None,
            root,
            applied_exclusions: exclude.generation(),
            exclude,
            post_reindex: None,
            pending_warnings: Vec::new(),
            pending_incidents: std::cell::RefCell::new(Vec::new()),
            catalog_rules: std::cell::RefCell::new(None),
            post_reindex_done: false,
            parse_workers: None,
            last_verified_at: None,
            last_full_verified_at: None,
        })
    }

    fn writer_guard(&self) -> Result<Option<coordination::Guard>> {
        self.access
            .as_ref()
            .map(|access| {
                access
                    .writer(std::time::Duration::ZERO)
                    .map_err(|e| IndexError::Coordination(e.to_string()))
            })
            .transpose()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether `path` (relative to [`Index::root`]) is a directory on disk.
    ///
    /// The query layer needs this to tell "exact file" from "directory
    /// prefix": the old last-segment-contains-a-dot heuristic classified
    /// `.claude`, `.github`, `.cargo` or `v1.2/` as files and silently
    /// returned nothing for them (§B5 of `investigacion.md`). Public because
    /// the MCP server makes the same formatting decision.
    pub fn path_is_directory(&self, path: &str) -> bool {
        self.root.join(path).is_dir()
    }

    /// Resolves `path` to "match this exact file" (`true`) vs "match this
    /// directory prefix" (`false`).
    ///
    /// The filesystem is authoritative; the historical string heuristic is
    /// used only when the path no longer exists on disk, so a deleted —
    /// but still indexed — path keeps resolving the way it always did.
    fn resolve_is_file(&self, path: &str) -> bool {
        let joined = self.root.join(path);
        if joined.is_dir() {
            return false;
        }
        if joined.is_file() {
            return true;
        }
        path.rsplit('/').next().unwrap_or(path).contains('.')
    }

    /// Resolves a caller-supplied [`QueryScope`] against the filesystem once,
    /// so a multi-hop walk doesn't re-`stat` the same path at every level.
    fn resolve_scope<'a>(&self, scope: QueryScope<'a>) -> ResolvedScope<'a> {
        let path = scope.path.and_then(queries::scope_path);
        ResolvedScope {
            path,
            path_is_file: path.is_some_and(|p| self.resolve_is_file(p)),
            language: scope.language,
        }
    }

    /// Walks the project, parsing every file whose content changed since the
    /// last run (or every supported file, if `force`), via the parser the
    /// `registry` resolves for each extension. Never touches a file outside
    /// [`Index::root`], and never follows a symlink that would escape it.
    /// First re-reads the project's ignore files ([`ExcludeSet::reload`]), so
    /// a rule added or removed since the index was opened applies to this run.
    pub fn reindex(&mut self, registry: &LanguageRegistry, force: bool) -> Result<ReindexReport> {
        let guard = self.writer_guard()?;
        let mut report = indexer::reindex(self, registry, force)?;
        drop(guard);
        self.run_post_reindex_hook(&mut report);
        Ok(report)
    }

    /// [`Index::reindex`] on an explicit request (the `reindex` tool): also
    /// runs the post-reindex hook when the run changed nothing, so derived
    /// views edited or deleted by hand are rewritten. Background runs use
    /// [`Index::reindex`], which leaves them alone when nothing changed.
    pub fn reindex_requested(
        &mut self,
        registry: &LanguageRegistry,
        force: bool,
    ) -> Result<ReindexReport> {
        // Already done before this run: a no-op run then skips the hook.
        let skipped_if_unchanged = self.post_reindex_done;
        let mut report = self.reindex(registry, force)?;
        if !report.published && skipped_if_unchanged {
            self.post_reindex_done = false;
            self.run_post_reindex_hook(&mut report);
        }
        Ok(report)
    }

    /// Registers `hook` to run after a successful [`Index::reindex`] or
    /// [`Index::reindex_paths`] that published a change (and after the first
    /// run of this connection, changed or not), replacing any earlier one.
    /// This crate knows
    /// nothing about what the hook does (e.g. writing derived views of the
    /// index); an `Err` from it is recorded in [`ReindexReport::warnings`]
    /// and the reindex still succeeds. Per connection, not stored.
    pub fn set_post_reindex_hook(&mut self, hook: PostReindexHook) {
        self.post_reindex = Some(hook);
        self.post_reindex_done = false;
    }

    /// Runs the hook after a run that published a change, and after the
    /// first run of this connection until the hook has succeeded once. A run
    /// that changed nothing leaves the derived views as they are.
    fn run_post_reindex_hook(&mut self, report: &mut ReindexReport) {
        if !report.published && self.post_reindex_done {
            return;
        }
        if let Some(hook) = &self.post_reindex {
            match hook(self) {
                Ok(()) => self.post_reindex_done = true,
                Err(err) => {
                    let detail = err.to_string();
                    let _ = log_incident(
                        &self.root,
                        &Incident {
                            operation: "reindex",
                            kind: "post-reindex-hook",
                            path: None,
                            line: None,
                            detail: &detail,
                        },
                    );
                    report.warnings.push(detail);
                }
            }
        }
    }

    /// Turns on (or off) naming the symbols each [`Index::reindex`] and
    /// [`Index::reindex_paths`] adds or removes, in
    /// [`ReindexReport::symbols_added`], [`ReindexReport::symbols_removed`]
    /// and [`ReindexReport::removed_symbols`]. Off by default: it costs a
    /// trigger run per symbol written, which the initial index of a large
    /// project does not need. Per connection; nothing is stored in the
    /// database file.
    pub fn track_symbol_changes(&mut self, on: bool) -> Result<()> {
        if on {
            symbol_changes::enable(&self.conn)
        } else {
            symbol_changes::disable(&self.conn)
        }
    }

    /// Brings the stored rows in line with the project's current ignore
    /// rules before anything is read from them: re-reads the ignore files
    /// ([`ExcludeSet::reload`]) and, when the rules differ from those the
    /// last full reindex applied — whether this call or a clone of the set
    /// (the watcher's) reloaded them — runs that full reindex now
    /// (hash-skipped, like the watcher's). Without it, a path that an edit to
    /// `.mctignore` (or an imported `.gitignore`) excludes stays queryable
    /// until the next reindex. Returns whether it reindexed; a failed reindex
    /// leaves the rules unapplied, so the next call tries again.
    pub fn apply_exclusion_changes(&mut self, registry: &LanguageRegistry) -> Result<bool> {
        self.exclude.try_reload()?;
        if self.exclude.generation() == self.applied_exclusions {
            return Ok(false);
        }
        let guard = self.writer_guard()?;
        let mut report = indexer::reindex(self, registry, false)?;
        drop(guard);
        // No report reaches the caller here, so a hook failure waits for
        // [`Index::take_warnings`]; the next successful reindex runs the hook
        // again.
        self.run_post_reindex_hook(&mut report);
        self.pending_warnings.append(&mut report.warnings);
        Ok(true)
    }

    /// Hands over, and forgets, the hook failures that
    /// [`Index::apply_exclusion_changes`] could not report.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_warnings)
    }

    /// Incremental [`Index::reindex`]: updates the index for `paths` only
    /// (absolute, or relative to [`Index::root`]) — changed, created,
    /// deleted or renamed files and directories — without walking the rest
    /// of the project. For those paths, the same result as a full reindex;
    /// see [`indexer::reindex_paths`].
    pub fn reindex_paths(
        &mut self,
        registry: &LanguageRegistry,
        paths: &[PathBuf],
    ) -> Result<ReindexReport> {
        let guard = self.writer_guard()?;
        let mut report = indexer::reindex_paths(self, registry, paths)?;
        drop(guard);
        self.run_post_reindex_hook(&mut report);
        Ok(report)
    }

    /// Reads the last indexing time and file issues without computing coverage or catalog totals.
    pub fn indexing_diagnostics(&self) -> Result<IndexingDiagnostics> {
        indexer::indexing_diagnostics(self)
    }

    pub fn status(&self) -> Result<IndexStatus> {
        indexer::status(self)
    }

    /// Tries to become this index's background maintainer: the one process
    /// that watches the project and reconciles it periodically, while every
    /// other process on the same database only serves queries (and explicit
    /// reindexes). `Ok(None)` means another live process holds the lease; it
    /// is released when the returned lease drops or its process dies. An
    /// in-memory index is never shared, so it always gets a lease.
    pub fn try_acquire_maintainer(&self) -> Result<Option<MaintainerLease>> {
        let Some(access) = &self.access else {
            return Ok(Some(MaintainerLease { _guard: None }));
        };
        access
            .try_maintainer()
            .map(|guard| {
                guard.map(|guard| MaintainerLease {
                    _guard: Some(guard),
                })
            })
            .map_err(|e| IndexError::Coordination(e.to_string()))
    }

    /// Reloads the ignore rules once (unreadable rules are an error) and pins
    /// one read transaction, so the publication it names, the rules and
    /// [`PublicationSnapshot::navigation`] all describe the same inputs.
    pub fn publication_snapshot(&self) -> Result<PublicationSnapshot<'_>> {
        self.exclude.try_reload()?;
        let rules_generation = self.exclude.generation();
        let exclusions = self.exclude.extra_patterns();
        let transaction = self.conn.unchecked_transaction()?;
        let read = |key: &str| {
            transaction
                .query_row(
                    "SELECT value FROM index_meta WHERE key = ?1",
                    [key],
                    |row| row.get::<_, String>(0),
                )
                .optional()
        };
        let generation = parse_published_generation(read("published_generation")?)?;
        // Only an id written with this very generation identifies it.
        let publication = read("publication_id")?.filter(|id| {
            id.split_once(':').is_some_and(|(written, random)| {
                written == generation.to_string() && !random.is_empty()
            })
        });
        Ok(PublicationSnapshot {
            index: self,
            _transaction: transaction,
            generation,
            publication,
            exclusions,
            rules_generation,
        })
    }

    /// Returns the last atomically published reindex generation. Existing
    /// indexes without the key are generation zero until their next run.
    pub fn published_generation(&self) -> Result<u64> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM index_meta WHERE key = 'published_generation'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        parse_published_generation(value)
    }

    /// Pins a multi-query operation to one committed generation. This is
    /// read-only and keeps WAL readers available to an indexing writer.
    pub fn read_snapshot(&self) -> Result<IndexReadSnapshot<'_>> {
        let transaction = self.conn.unchecked_transaction()?;
        let value: Option<String> = transaction
            .query_row(
                "SELECT value FROM index_meta WHERE key = 'published_generation'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(IndexReadSnapshot {
            _transaction: transaction,
            generation: parse_published_generation(value)?,
        })
    }

    pub fn find_symbol(&self, name: &str) -> Result<Vec<SymbolHit>> {
        self.find_symbol_scoped(name, QueryScope::default())
    }

    /// [`Index::find_symbol`], widened by `mode` — see [`SymbolMatchMode`].
    pub fn find_symbol_matching(
        &self,
        name: &str,
        mode: SymbolMatchMode,
    ) -> Result<Vec<SymbolHit>> {
        queries::find_symbol_matching(&self.conn, name, mode)
    }

    /// [`Index::find_symbol_matching`] narrowed to `scope` — see
    /// [`Index::find_symbol_scoped`]. With an empty scope, identical hit for
    /// hit.
    pub fn find_symbol_matching_scoped(
        &self,
        name: &str,
        mode: SymbolMatchMode,
        scope: QueryScope<'_>,
    ) -> Result<Vec<SymbolHit>> {
        if mode == SymbolMatchMode::Exact {
            return self.find_symbol_scoped(name, scope);
        }
        queries::find_symbol_matching_scoped(&self.conn, name, mode, self.resolve_scope(scope))
    }

    /// Ranked lexical search over split symbol names, narrowed to `scope` —
    /// finds `parseRequestBody` for `parse request`, `parse_req` or
    /// `ParseRequest`, which every [`SymbolMatchMode`] misses. Exact
    /// (case-insensitive) name matches always rank first. See
    /// [`search::search_symbols`] for the full ranking.
    pub fn search_symbols(&self, query: &str, scope: QueryScope<'_>) -> Result<Vec<SymbolHit>> {
        search::search_symbols(&self.conn, query, self.resolve_scope(scope))
    }

    /// Embeds every symbol with no vector yet for `embedder`'s model and
    /// drops other models' vectors; returns how many were embedded. Cheap
    /// after the first call — only symbols the last reindex added or
    /// rewrote are pending.
    pub fn refresh_embeddings(&self, embedder: &dyn Embedder) -> Result<usize> {
        let _guard = self.writer_guard()?;
        semantic::refresh_embeddings(&self.conn, &self.root, embedder)
    }

    /// Step 1 of a refresh that must not hold the connection while the model
    /// runs: the symbols with no vector for `model_id`. See
    /// [`PendingEmbeddings::embed_batch`] and [`Index::commit_embedding_batch`].
    pub fn snapshot_pending_embeddings(&self, model_id: &str) -> Result<PendingEmbeddings> {
        semantic::snapshot_pending_embeddings(&self.conn, &self.root, model_id)
    }

    /// Step 3 of a refresh: stores one batch's vectors, skipping any symbol
    /// that changed since the snapshot. Returns how many were stored.
    pub fn commit_embedding_batch(
        &self,
        pending: &PendingEmbeddings,
        batch: usize,
        vectors: Vec<Vec<f32>>,
    ) -> Result<usize> {
        let _guard = self.writer_guard()?;
        semantic::commit_embedding_batch(&self.conn, pending, batch, vectors)
    }

    /// How many symbols have a vector for `model`, out of how many exist.
    pub fn embedding_coverage(&self, model: &str) -> Result<EmbeddingCoverage> {
        semantic::embedding_coverage(&self.conn, model)
    }

    /// Drops every stored vector; the next refresh re-embeds every symbol.
    pub fn clear_embeddings(&self) -> Result<()> {
        let _guard = self.writer_guard()?;
        semantic::clear_embeddings(&self.conn)
    }

    /// The `limit` symbols (within `scope`) most similar by cosine to
    /// `query_vector` (from [`Index::embed_query`], for `model`), best
    /// first, each with its signature — no lexical ranking involved.
    pub fn semantic_search(
        &self,
        query_vector: &[f32],
        model: &str,
        scope: QueryScope<'_>,
        limit: usize,
    ) -> Result<Vec<SemanticHit>> {
        semantic::semantic_search(
            &self.conn,
            &self.root,
            query_vector,
            model,
            self.resolve_scope(scope),
            limit,
        )
    }

    /// [`Index::search_symbols`] fused with an embedding-similarity ranking
    /// by weighted Reciprocal Rank Fusion, narrowed to `scope`. `alpha`
    /// weighs the two (0 = lexical only, 1 = semantic only). With no
    /// `embedder`, or `alpha == 0`, the lexical ranking is returned
    /// unchanged — see [`semantic::hybrid_search`].
    pub fn hybrid_search(
        &self,
        query: &str,
        embedder: Option<&dyn Embedder>,
        alpha: f64,
        scope: QueryScope<'_>,
    ) -> Result<Vec<HybridHit>> {
        let query_vector = match embedder {
            Some(embedder) if alpha > 0.0 => {
                Some((Self::embed_query(embedder, query)?, embedder.model_id()))
            }
            _ => None,
        };
        self.hybrid_search_with_vector(
            query,
            query_vector
                .as_ref()
                .map(|(v, model)| (v.as_slice(), *model)),
            alpha,
            scope,
        )
    }

    /// The vector [`Index::hybrid_search`] ranks `query` by: its identifier
    /// words, space-joined, embedded as a retrieval query.
    pub fn embed_query(embedder: &dyn Embedder, query: &str) -> Result<Vec<f32>> {
        let text = split_identifier(query).join(" ");
        embedder
            .embed_query(if text.is_empty() { query } else { &text })
            .map_err(IndexError::Embedding)
    }

    /// [`Index::hybrid_search`] with the query already embedded (by
    /// [`Index::embed_query`], for `model`), so a caller that needs the
    /// vector for something else too — `mct-mcp-server`'s query cache —
    /// embeds it once. `None` is the lexical ranking.
    pub fn hybrid_search_with_vector(
        &self,
        query: &str,
        query_vector: Option<(&[f32], &str)>,
        alpha: f64,
        scope: QueryScope<'_>,
    ) -> Result<Vec<HybridHit>> {
        semantic::hybrid_search(
            &self.conn,
            query,
            query_vector,
            alpha,
            self.resolve_scope(scope),
        )
    }

    /// Every symbol defined in any of `paths` — exact relative paths, never
    /// prefixes — ordered by path then line. One query however many paths;
    /// `mct-mcp-server`'s query cache uses it to check a cached result's
    /// symbols still exist as they were.
    /// Sets how many threads a full reindex parses on (1 parses on the
    /// writing thread); the rows written are the same for any count.
    pub fn set_parse_workers(&mut self, workers: usize) {
        self.parse_workers = Some(workers.clamp(1, 64));
    }

    /// What the change from the merge base of `base` and `head` (the
    /// working tree when `None`) to `head` touches (issue #632): changed
    /// definitions with their callers, tests and unproven referrers,
    /// removed definitions still named, and changed files the index does
    /// not hold as the head has them. Excluded paths are left out.
    pub fn diff_impact(
        &self,
        registry: &mct_core::LanguageRegistry,
        base: &str,
        head: Option<&str>,
    ) -> Result<(GitDiff, DiffImpact)> {
        let mut diff = diff_impact::git_diff(&self.root, base, head)?;
        diff.files
            .retain(|file| !self.exclude.is_excluded(&file.path));
        let report = diff_impact::diff_impact(self, registry, &diff)?;
        Ok((diff, report))
    }

    pub fn symbols_in_files(&self, paths: &[&str]) -> Result<Vec<SymbolHit>> {
        queries::symbols_in_files(&self.conn, paths)
    }

    /// The symbols declared at each `(relative_path, line, column)` of
    /// `places`, ordered by path then line, like [`Index::symbols_in_files`].
    pub fn symbols_at(&self, places: &[(&str, u32, u32)]) -> Result<Vec<SymbolHit>> {
        queries::symbols_at(&self.conn, places)
    }

    /// Every indexed file's `(relative_path, content_hash)`, sorted by path —
    /// the index's view of the repository state. `mct-mcp-server`'s query
    /// cache fingerprints it to tell whether a cached result was computed
    /// against the index as it is now, and diffs two of them to find which
    /// files a reindex changed.
    pub fn file_hashes(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT relative_path, content_hash FROM files ORDER BY relative_path",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Whether these exact source bytes match this file's indexed revision.
    /// Callers applying indexed ranges must hold a read snapshot across the
    /// symbol lookup and this check, then render these same bytes, not reread.
    /// Missing index rows are unverifiable and therefore never match.
    pub fn source_matches_index(&self, relative_path: &str, bytes: &[u8]) -> Result<bool> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT content_hash FROM files WHERE relative_path = ?1")?;
        let expected: Option<String> = stmt
            .query_row([relative_path], |row| row.get(0))
            .optional()?;
        let actual = git2::Oid::hash_object(git2::ObjectType::Blob, bytes)?;
        Ok(expected.as_deref() == Some(actual.to_string().as_str()))
    }

    /// Bulk navigation metadata from one read transaction. The number of
    /// queries is independent of the number of files and directories.
    /// Current exclusions also hide stale rows before the next reindex.
    pub fn navigation_snapshot(&self) -> Result<NavigationSnapshot> {
        self.exclude.try_reload()?;
        self.navigation_rows()
    }

    fn navigation_rows(&self) -> Result<NavigationSnapshot> {
        // A caller may already have pinned a wider read operation with
        // `read_snapshot`. Reuse that transaction instead of attempting a
        // nested BEGIN; standalone callers still get this method's original
        // atomic read boundary.
        let transaction = if self.conn.is_autocommit() {
            Some(self.conn.unchecked_transaction()?)
        } else {
            None
        };
        let mut files = self.indexed_files()?;
        let mut symbols = {
            let mut statement = self.conn.prepare_cached(
                "SELECT s.name, s.kind, f.language, f.relative_path, s.line, s.end_line, s.parent, s.level
                 FROM symbols s JOIN files f ON f.id = s.file_id
                 ORDER BY f.relative_path, s.line, s.name, s.kind, s.parent, s.id",
            )?;
            let rows = statement
                .query_map([], |row| {
                    Ok(SymbolListEntry {
                        name: row.get(0)?,
                        kind: row.get(1)?,
                        language: row.get(2)?,
                        relative_path: row.get(3)?,
                        line: row.get(4)?,
                        end_line: row.get(5)?,
                        parent: row.get(6)?,
                        level: row.get(7)?,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        let mut imports = self.direct_file_imports()?;
        if let Some(transaction) = transaction {
            transaction.commit()?;
        }
        files.retain(|file| !self.exclude.is_excluded(&file.relative_path));
        let visible: std::collections::HashSet<_> = files
            .iter()
            .map(|file| file.relative_path.as_str())
            .collect();
        symbols.retain(|symbol| visible.contains(symbol.relative_path.as_str()));
        imports.retain(|edge| {
            visible.contains(edge.from.as_str()) && visible.contains(edge.to.as_str())
        });
        Ok(NavigationSnapshot {
            files,
            symbols,
            imports,
        })
    }

    /// Every indexed file's path, language and content hash, sorted by path.
    /// Unlike [`Index::file_hashes`] it also names the language, so a file
    /// with no symbols still has one.
    pub fn indexed_files(&self) -> Result<Vec<IndexedFile>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT relative_path, language, content_hash FROM files ORDER BY relative_path",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(IndexedFile {
                relative_path: row.get(0)?,
                language: row.get(1)?,
                content_hash: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// A cheap marker that changes whenever the database may have changed:
    /// this connection's own row writes (`total_changes()`) plus
    /// `PRAGMA data_version`, which moves when another connection (e.g. a
    /// `mct-cli reindex` in another process) commits. Equal markers mean
    /// [`Index::file_hashes`] can't have changed, so a caller can skip
    /// re-reading it; different markers only mean it *might* have.
    pub fn change_marker(&self) -> Result<(i64, i64)> {
        let own: i64 = self
            .conn
            .query_row("SELECT total_changes()", [], |row| row.get(0))?;
        let others: i64 = self
            .conn
            .pragma_query_value(None, "data_version", |row| row.get(0))?;
        Ok((own, others))
    }

    /// Every indexed prose string literal holding `phrase` as consecutive
    /// words, narrowed to `scope` — `hybrid_search`'s exact-phrase mode
    /// reports these alongside matching symbol names. See
    /// [`search::search_literals`].
    pub fn search_literals(&self, phrase: &str, scope: QueryScope<'_>) -> Result<Vec<LiteralHit>> {
        search::search_literals(&self.conn, phrase, self.resolve_scope(scope))
    }

    /// Every place `symbol` is referenced: calls, imports, extends/implements,
    /// and plain references — a superset of [`Index::find_calls`].
    pub fn find_references(&self, symbol: &str) -> Result<Vec<RelationHit>> {
        self.find_references_scoped(symbol, QueryScope::default())
    }

    /// Calls made *by* `function` (its callees).
    pub fn find_calls(&self, function: &str) -> Result<Vec<RelationHit>> {
        self.find_calls_scoped(function, QueryScope::default())
    }

    /// Calls made *of* `function` (its callers) — the inverse of [`Index::find_calls`].
    pub fn find_callers(&self, function: &str) -> Result<Vec<RelationHit>> {
        self.find_callers_scoped(function, QueryScope::default())
    }

    /// [`Index::find_symbol`] narrowed to `scope`. `QueryScope::default()` is
    /// the unscoped query, hit for hit. `Type.member` finds that member when
    /// no symbol is named so as written.
    pub fn find_symbol_scoped(&self, name: &str, scope: QueryScope<'_>) -> Result<Vec<SymbolHit>> {
        queries::symbols_or_members_named(&self.conn, name, self.resolve_scope(scope))
    }

    /// [`Index::find_references`] narrowed to `scope`.
    ///
    /// The scope matches the file holding the *referring* symbol — the file
    /// the caller is scoping to — not the file the reference resolves to.
    /// Hits are matched by spelling (`to_name`), so without a scope a query
    /// for a common name (`main`, `new`, `run`) also lists relations to other
    /// same-named symbols; each hit's [`RelationHit::resolution`] says which
    /// definition, if any, it was proven to denote (§B1 of `investigacion.md`).
    pub fn find_references_scoped(
        &self,
        symbol: &str,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        queries::find_references_scoped(&self.conn, symbol, self.resolve_scope(scope))
    }

    /// [`Index::find_calls`] narrowed to `scope`. See
    /// [`Index::find_references_scoped`] for which file the scope matches.
    pub fn find_calls_scoped(
        &self,
        function: &str,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        queries::find_calls_scoped(&self.conn, function, self.resolve_scope(scope))
    }

    /// The first `limit` of [`Index::find_callers`], in the same order,
    /// without reading the rest.
    pub fn find_callers_first(&self, function: &str, limit: usize) -> Result<Vec<RelationHit>> {
        queries::find_callers_first(&self.conn, function, limit)
    }

    /// [`Index::find_callers`] narrowed to `scope`. See
    /// [`Index::find_references_scoped`] for which file the scope matches.
    pub fn find_callers_scoped(
        &self,
        function: &str,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        queries::find_callers_scoped(&self.conn, function, self.resolve_scope(scope))
    }

    /// Non-call relations made *by* `symbol`: what it imports, extends,
    /// implements or otherwise references. See
    /// [`Index::find_references_scoped`] for which file the scope matches.
    pub fn find_dependencies_scoped(
        &self,
        symbol: &str,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        queries::find_dependencies_scoped(&self.conn, symbol, self.resolve_scope(scope))
    }

    /// The `(relation, symbol, side)` rows where the stored candidates differ
    /// from `relation_candidates_view`, the oracle they must equal (empty when
    /// they do). `side` is `"missing"` or `"extra"`. Evaluates the view: slow
    /// on a large index, for tests and diagnosis.
    #[doc(hidden)]
    pub fn relation_candidate_differences(&self) -> Result<Vec<(i64, i64, &'static str)>> {
        candidates::differences_from_view(&self.conn)
    }

    /// Recomputes every relation's stored candidates, for a test that wrote
    /// rows by hand instead of through a reindex.
    #[doc(hidden)]
    pub fn refresh_relation_candidates(&self) -> Result<()> {
        candidates::refresh_all(&self.conn)
    }

    /// The candidate definitions of one relation ([`RelationHit::relation_id`]):
    /// its single target when resolved, every remaining candidate when
    /// ambiguous, none when unresolved or external.
    pub fn relation_candidates(&self, relation_id: i64) -> Result<Vec<SymbolHit>> {
        queries::relation_candidates(&self.conn, relation_id)
    }

    /// The symbols with the given row ids ([`SymbolHit::id`],
    /// [`RelationHit::target_id`], [`RelationHit::from_symbol_id`]), in id
    /// order. Ids from before a reindex of their file are simply absent.
    /// The shortest path from a definition of `from` to one of `to`, each
    /// narrowed by its scope, at most `max_hops` relations long, over calls
    /// only or calls and references (issue #633): confirmed when every
    /// relation resolved, else possible through ambiguous ones. Also returns
    /// how many definitions each name has.
    pub fn find_path(
        &self,
        (from, from_scope): (&str, QueryScope<'_>),
        (to, to_scope): (&str, QueryScope<'_>),
        (max_hops, calls_only): (u32, bool),
    ) -> Result<(usize, usize, PathSearch)> {
        let start = queries::symbol_ids_named(&self.conn, from, self.resolve_scope(from_scope))?;
        let end = queries::symbol_ids_named(&self.conn, to, self.resolve_scope(to_scope))?;
        let search = if start.is_empty() || end.is_empty() {
            PathSearch::default()
        } else {
            path_search::find_path(self, &start, &end, max_hops, calls_only)?
        };
        Ok((start.len(), end.len(), search))
    }

    pub fn symbols_by_ids(&self, ids: &[i64]) -> Result<Vec<SymbolHit>> {
        queries::symbols_by_ids(&self.conn, ids)
    }

    /// The declaring syntax (`#[test]`) of every declared test among `ids`.
    pub fn declared_tests(&self, ids: &[i64]) -> Result<std::collections::HashMap<i64, String>> {
        queries::declared_tests(&self.conn, ids)
    }

    /// Calls made by the exact symbol rows `start` (not by every definition
    /// sharing their name), walked forward along resolved callees only, up
    /// to `depth` hops and `limit` hits. See `traversal.rs`.
    pub fn find_calls_from_symbols(
        &self,
        start: &[i64],
        depth: u32,
        limit: usize,
    ) -> Result<Vec<RelationHit>> {
        traversal::find_calls_from(self, start, depth, limit)
    }

    /// Calls that may reach the exact symbol rows `start` — resolved to one
    /// of them, or ambiguous with one among the candidates — walked backward
    /// from proven callers only, up to `depth` hops and `limit` hits.
    pub fn find_callers_of_symbols(
        &self,
        start: &[i64],
        depth: u32,
        limit: usize,
    ) -> Result<Vec<RelationHit>> {
        traversal::find_referrers_of(self, start, true, depth, limit)
    }

    /// [`Index::find_callers_of_symbols`] over every relation kind.
    pub fn find_references_of_symbols(
        &self,
        start: &[i64],
        depth: u32,
        limit: usize,
    ) -> Result<Vec<RelationHit>> {
        traversal::find_referrers_of(self, start, false, depth, limit)
    }

    /// Non-call relations made by the exact symbol rows `start`.
    pub fn find_dependencies_of_symbols(&self, start: &[i64]) -> Result<Vec<RelationHit>> {
        let mut hits = Vec::new();
        for &id in start {
            hits.extend(queries::dependencies_of_symbol(&self.conn, id)?);
        }
        Ok(hits)
    }

    /// Direct-caller counts for every called name, in one aggregate query.
    ///
    /// Replaces the one-`find_callers`-per-candidate-symbol fan-in ranking in
    /// `get_project_overview`, which cost >1.800 queries on this repo (§C4 of
    /// `investigacion.md`). A name absent from the map has zero direct callers.
    pub fn fan_in_counts(&self) -> Result<std::collections::HashMap<String, usize>> {
        queries::fan_in_counts(&self.conn)
    }

    /// Total reference counts for every referenced name, across every
    /// relation kind, without language partitioning. A name absent from the map has zero
    /// references of any kind anywhere in the index.
    pub fn reference_counts(&self) -> Result<std::collections::HashMap<String, usize>> {
        queries::reference_counts(&self.conn)
    }

    /// The stored declaration details (ADR-034) of the symbol named `name`
    /// declared at `relative_path:line`; `None` when its parser recorded none.
    pub fn symbol_details(
        &self,
        relative_path: &str,
        line: u32,
        name: &str,
    ) -> Result<Option<queries::DeclarationDetails>> {
        queries::symbol_details(&self.conn, relative_path, line, name)
    }

    /// The types that only group declarations (`mct_core::Modifier::Namespace`)
    /// by file, in `relative_path` or everywhere.
    pub fn namespace_types(
        &self,
        relative_path: Option<&str>,
    ) -> Result<std::collections::HashMap<String, std::collections::HashSet<String>>> {
        queries::namespace_types(&self.conn, relative_path)
    }

    /// The stored declaration header (ADR-034) of each symbol in `ids` that
    /// has one, keyed by [`SymbolHit::id`].
    pub fn stored_signatures(&self, ids: &[i64]) -> Result<std::collections::HashMap<i64, String>> {
        queries::stored_signatures(&self.conn, ids)
    }

    /// How many symbols have stored declaration details.
    pub fn symbol_detail_count(&self) -> Result<usize> {
        queries::symbol_detail_count(&self.conn)
    }

    /// Symbols of `kinds` referenced anywhere in the index other than by a
    /// function's call to itself, counted by resolution (see
    /// [`queries::referenced_symbols`]). A symbol it does not contain is a
    /// dead-code candidate's "zero references".
    pub fn referenced_symbols(&self, kinds: &[&str]) -> Result<queries::ReferencedSymbols> {
        queries::referenced_symbols(&self.conn, kinds)
    }

    /// Multi-hop [`Index::find_calls`]: walks the call graph forward up to
    /// `depth` hops (1 = identical to [`Index::find_calls`] — the full,
    /// uncapped direct-hit list, so a caller that always passes `depth: 1`
    /// sees the exact same total it always has). Beyond depth 1, stops once
    /// `limit + offset` hits are collected, since an unbounded multi-hop
    /// walk has no equivalent "true total" to preserve. `depth` beyond
    /// [`mct_core::MAX_QUERY_DEPTH`] is clamped. Hops past the first follow
    /// only resolved callees (by symbol id, never by name); ambiguous and
    /// unresolved calls are reported but not expanded — see `traversal.rs`.
    pub fn find_calls_bfs(
        &self,
        function: &str,
        depth: u32,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<RelationHit>> {
        self.find_calls_bfs_scoped(function, depth, limit, offset, QueryScope::default())
    }

    /// [`Index::find_calls_bfs`] narrowed to `scope` at the start definitions
    /// and hop 1 only; later hops follow exact symbol ids across files, so
    /// the walk may leave the scope.
    pub fn find_calls_bfs_scoped(
        &self,
        function: &str,
        depth: u32,
        limit: usize,
        offset: usize,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        traversal::find_calls_bfs(
            self,
            function,
            depth,
            bfs_budget(depth, limit, offset),
            self.resolve_scope(scope),
        )
    }

    /// Multi-hop [`Index::find_callers`]: walks the call graph backward up
    /// to `depth` hops (1 = identical to [`Index::find_callers`]). See
    /// [`Index::find_calls_bfs`] for the shared semantics of `depth`/`limit`/`offset`.
    pub fn find_callers_bfs(
        &self,
        function: &str,
        depth: u32,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<RelationHit>> {
        self.find_callers_bfs_scoped(function, depth, limit, offset, QueryScope::default())
    }

    /// [`Index::find_callers_bfs`] narrowed to `scope` at the start and hop 1 only —
    /// see [`Index::find_calls_bfs_scoped`].
    pub fn find_callers_bfs_scoped(
        &self,
        function: &str,
        depth: u32,
        limit: usize,
        offset: usize,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        traversal::find_callers_bfs(
            self,
            function,
            depth,
            bfs_budget(depth, limit, offset),
            self.resolve_scope(scope),
        )
    }

    /// Multi-hop [`Index::find_references`]: walks the reference graph
    /// backward (any relation kind) up to `depth` hops (1 = identical to
    /// [`Index::find_references`]). See [`Index::find_calls_bfs`] for the
    /// shared semantics of `depth`/`limit`/`offset`.
    pub fn find_references_bfs(
        &self,
        symbol: &str,
        depth: u32,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<RelationHit>> {
        self.find_references_bfs_scoped(symbol, depth, limit, offset, QueryScope::default())
    }

    /// [`Index::find_references_bfs`] narrowed to `scope` at the start and hop 1
    /// only — see [`Index::find_calls_bfs_scoped`].
    pub fn find_references_bfs_scoped(
        &self,
        symbol: &str,
        depth: u32,
        limit: usize,
        offset: usize,
        scope: QueryScope<'_>,
    ) -> Result<Vec<RelationHit>> {
        traversal::find_references_bfs(
            self,
            symbol,
            depth,
            bfs_budget(depth, limit, offset),
            self.resolve_scope(scope),
        )
    }

    /// Bounded relation page used by tools. Direct queries count in SQL;
    /// multihop queries fetch one extra hit and report an unknown total
    /// while more hits exist. Legacy BFS methods still return prefixes.
    pub fn relation_page(
        &self,
        name: &str,
        direction: RelationDirection,
        depth: u32,
        window: (usize, usize),
        scope: QueryScope<'_>,
    ) -> Result<RelationPage> {
        let (limit, offset) = window;
        let scope = self.resolve_scope(scope);
        // The one-query form reads the caller by its stored name, which
        // `Type.member` is not.
        let by_id = matches!(direction, RelationDirection::Calls)
            && name.contains('.')
            && queries::find_symbol_scoped(&self.conn, name, scope)?.is_empty();
        if depth <= 1 && !by_id {
            let start = match direction {
                RelationDirection::Calls => None,
                _ => Some(traversal::scoped_start(self, name, scope)?),
            };
            return queries::direct_relation_page(
                &self.conn,
                direction,
                start.as_ref().map_or(name, |start| start.name),
                scope,
                start.as_ref(),
                limit,
                offset,
            );
        }
        let budget = offset.saturating_add(limit);
        let sentinel = budget.saturating_add(1);
        let hits = match direction {
            RelationDirection::Calls => {
                traversal::find_calls_bfs(self, name, depth, sentinel, scope)?
            }
            RelationDirection::Callers => {
                traversal::find_callers_bfs(self, name, depth, sentinel, scope)?
            }
            RelationDirection::References => {
                traversal::find_references_bfs(self, name, depth, sentinel, scope)?
            }
        };
        let has_more = hits.len() > budget;
        let total = (!has_more).then_some(hits.len());
        Ok(RelationPage {
            hits: hits.into_iter().skip(offset).take(limit).collect(),
            total,
            has_more,
            offset,
        })
    }

    /// Tests are filtered and deduplicated before their own page is cut.
    /// Increase the reference prefix only when non-test hits consumed it.
    /// Each hit's `test` says why it is one: a declared test first (a
    /// `#[test]` join point), then the path, then the name convention.
    pub fn affected_test_page(
        &self,
        name: &str,
        depth: u32,
        window: (usize, usize),
        scope: QueryScope<'_>,
    ) -> Result<RelationPage> {
        let (limit, offset) = window;
        let needed = offset.saturating_add(limit).saturating_add(1);
        let mut budget = needed.max(64);
        loop {
            let refs = traversal::find_references_bfs(
                self,
                name,
                depth,
                budget,
                self.resolve_scope(scope),
            )?;
            let exhausted = refs.len() < budget || budget == usize::MAX;
            let from: Vec<_> = refs.iter().map(|hit| hit.from_symbol_id).collect();
            let declared = queries::declared_tests(&self.conn, &from)?;
            let mut seen = std::collections::HashSet::new();
            let mut tests: Vec<_> = refs
                .into_iter()
                .filter_map(|mut hit| {
                    hit.test = test_evidence(
                        declared.get(&hit.from_symbol_id).map(String::as_str),
                        &hit.from_symbol,
                        &hit.relative_path,
                    );
                    hit.test.is_some().then_some(hit)
                })
                .filter(|h| seen.insert(h.from_symbol_id))
                .collect();
            // File-root modules in test paths own imports, but they are
            // not executable tests. Keep distinct callable identities.
            let ids: Vec<_> = tests.iter().map(|hit| hit.from_symbol_id).collect();
            let modules: std::collections::HashSet<_> = self
                .symbols_by_ids(&ids)?
                .into_iter()
                .filter(|symbol| symbol.kind == "module")
                .map(|symbol| symbol.id)
                .collect();
            tests.retain(|hit| !modules.contains(&hit.from_symbol_id));
            if tests.len() >= needed || exhausted {
                let total = exhausted.then_some(tests.len());
                let has_more = tests.len() > offset.saturating_add(limit);
                return Ok(RelationPage {
                    hits: tests.into_iter().skip(offset).take(limit).collect(),
                    total,
                    has_more,
                    offset,
                });
            }
            budget = budget.saturating_mul(2);
        }
    }

    /// Every test under `path` (the whole project when `None`), optionally
    /// in one `language`: the functions and methods [`test_evidence`] calls
    /// tests. Declared tests come first, then the path convention, then the
    /// name convention; each group in path and line order.
    pub fn test_page(
        &self,
        path: Option<&str>,
        language: Option<&str>,
        window: (usize, usize),
    ) -> Result<TestPage> {
        const TEST_KINDS: [&str; 2] = ["function", "method"];
        let (limit, offset) = window;
        let mut symbols = self.list_symbols_with_ids(path, language)?;
        symbols.retain(|(_, symbol)| TEST_KINDS.contains(&symbol.kind.as_str()));
        let ids: Vec<_> = symbols.iter().map(|(id, _)| *id).collect();
        let declared = queries::declared_tests(&self.conn, &ids)?;
        let mut tests: Vec<_> = symbols
            .into_iter()
            .filter_map(|(id, symbol)| {
                let evidence = test_evidence(
                    declared.get(&id).map(String::as_str),
                    &symbol.name,
                    &symbol.relative_path,
                )?;
                Some(TestEntry { symbol, evidence })
            })
            .collect();
        tests.sort_by(|a, b| {
            (a.evidence.rank(), &a.symbol.relative_path, a.symbol.line).cmp(&(
                b.evidence.rank(),
                &b.symbol.relative_path,
                b.symbol.line,
            ))
        });
        let total = tests.len();
        Ok(TestPage {
            tests: tests.into_iter().skip(offset).take(limit).collect(),
            total,
            offset,
        })
    }

    /// The inheritance tree of `name` in `direction`, up to `depth` levels:
    /// each `extends`/`implements` edge with the level it was found at, in
    /// level then path order. `scope` narrows which definitions of `name`
    /// the walk starts from, not where it goes. A parent is followed
    /// through each of its candidates, so an ambiguous one still leads on;
    /// an unresolved or external one ends its branch. Each type is visited
    /// once, and the walk stops after `max_edges` edges (`truncated`).
    pub fn type_hierarchy(
        &self,
        name: &str,
        direction: HierarchyDirection,
        depth: u32,
        max_edges: usize,
        scope: QueryScope<'_>,
    ) -> Result<Hierarchy> {
        let roots: Vec<i64> = self
            .find_symbol_scoped(name, scope)?
            .into_iter()
            .map(|symbol| symbol.id)
            .collect();
        let mut hierarchy = Hierarchy {
            roots: roots.len(),
            ..Hierarchy::default()
        };
        let mut seen: std::collections::HashSet<i64> = roots.iter().copied().collect();
        let mut edges_seen = std::collections::HashSet::new();
        let mut frontier = roots;
        for level in 1..=depth {
            if frontier.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for hit in queries::hierarchy_edges(&self.conn, direction, &frontier)? {
                if !edges_seen.insert(hit.relation_id) {
                    continue;
                }
                if hierarchy.edges.len() == max_edges {
                    hierarchy.truncated = true;
                    return Ok(hierarchy);
                }
                let reached = match direction {
                    HierarchyDirection::Children => vec![hit.from_symbol_id],
                    HierarchyDirection::Parents if hit.candidate_count > 0 => self
                        .relation_candidates(hit.relation_id)?
                        .into_iter()
                        .map(|symbol| symbol.id)
                        .collect(),
                    HierarchyDirection::Parents => Vec::new(),
                };
                next.extend(reached.into_iter().filter(|id| seen.insert(*id)));
                hierarchy.edges.push(HierarchyEdge { hit, level });
            }
            frontier = next;
        }
        Ok(hierarchy)
    }

    /// Lists symbol definitions under `path` (a single file or a
    /// directory/crate prefix), optionally filtered by `kind` and/or
    /// `language`. See [`queries::list_symbols`] for the exact matching
    /// rules; whether `path` is a file or a directory is decided by
    /// [`Index::resolve_is_file`], not by the shape of the string.
    pub fn list_symbols(
        &self,
        path: &str,
        kind: Option<&str>,
        language: Option<&str>,
    ) -> Result<Vec<SymbolListEntry>> {
        // `.`/`./` is the whole project, which only `list_symbols_all` lists.
        let Some(path) = queries::scope_path(path) else {
            let mut all = self.list_symbols_all(None, language)?;
            if let Some(kind) = kind {
                all.retain(|entry| entry.kind == kind);
            }
            return Ok(all);
        };
        Ok(
            queries::list_symbols(&self.conn, path, self.resolve_is_file(path), kind, language)?
                .into_iter()
                .map(|(_, symbol)| symbol)
                .collect(),
        )
    }

    /// How many symbols [`Index::list_symbols`] lists and its first `limit`,
    /// in the same order, without reading the rest of a long listing.
    pub fn list_symbols_page(
        &self,
        path: &str,
        kind: Option<&str>,
        language: Option<&str>,
        limit: usize,
    ) -> Result<(usize, Vec<SymbolListEntry>)> {
        let Some(path) = queries::scope_path(path) else {
            // The whole project is a union of per-entry listings.
            let mut all = self.list_symbols(path, kind, language)?;
            let total = all.len();
            all.truncate(limit);
            return Ok((total, all));
        };
        queries::list_symbols_page(
            &self.conn,
            path,
            self.resolve_is_file(path),
            kind,
            language,
            limit,
        )
    }

    /// [`Index::list_symbols`], but `path` is optional: `None` lists every
    /// symbol in the whole project.
    ///
    /// `Index::list_symbols`'s directory-prefix matching has no way to
    /// express "everything" on its own — its `LIKE` pattern is always
    /// anchored to a specific prefix, and an empty prefix produces `/%%`
    /// which matches nothing, since stored `relative_path`s never start with
    /// a leading slash. So instead, when `path` is omitted, this walks the
    /// project root's own top-level directory entries (skipping
    /// dotfiles/dot-directories, e.g. `.git`/`.mct-index`) and unions one
    /// `list_symbols` call per entry — each entry is itself a valid
    /// file-or-prefix path, so no new query semantics are needed.
    pub fn list_symbols_all(
        &self,
        path: Option<&str>,
        language: Option<&str>,
    ) -> Result<Vec<SymbolListEntry>> {
        Ok(self
            .list_symbols_with_ids(path, language)?
            .into_iter()
            .map(|(_, symbol)| symbol)
            .collect())
    }

    fn list_symbols_with_ids(
        &self,
        path: Option<&str>,
        language: Option<&str>,
    ) -> Result<Vec<(i64, SymbolListEntry)>> {
        if let Some(path) = path.and_then(queries::scope_path) {
            return queries::list_symbols(
                &self.conn,
                path,
                self.resolve_is_file(path),
                None,
                language,
            );
        }
        let mut top_level: Vec<String> = std::fs::read_dir(&self.root)
            .map_err(|source| IndexError::Io {
                path: self.root.display().to_string(),
                source,
            })?
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                (!name.starts_with('.')).then_some(name)
            })
            .collect();
        top_level.sort();

        let mut entries = Vec::new();
        for name in &top_level {
            entries.extend(queries::list_symbols(
                &self.conn,
                name,
                self.resolve_is_file(name),
                None,
                language,
            )?);
        }
        Ok(entries)
    }

    /// Directory tree rooted at `path` (defaults to the project root), down
    /// to `depth` levels of nesting, pruned by the same [`ExcludeSet`]
    /// `reindex` uses. Pure filesystem listing — never touches the symbol
    /// index — so it stays cheap and correct even for a file the parser
    /// doesn't support. `depth` is clamped to `[1, mct_core::MAX_QUERY_DEPTH]`.
    pub fn file_tree(&self, path: Option<&str>, depth: u32) -> Result<FileTreeNode> {
        self.file_tree_prefix(path, depth, usize::MAX)
    }

    /// Bound the walk by the entry lines in an indented listing. Retains
    /// the first entry beyond `byte_budget` so rendering detects truncation.
    pub fn file_tree_prefix(
        &self,
        path: Option<&str>,
        depth: u32,
        byte_budget: usize,
    ) -> Result<FileTreeNode> {
        let depth = depth.clamp(1, mct_core::MAX_QUERY_DEPTH);
        let relative_start = path.map(str::trim).filter(|p| !p.is_empty()).unwrap_or(".");
        file_tree::file_tree(
            &self.root,
            &self.exclude,
            relative_start,
            depth,
            byte_budget,
        )
    }
}

#[cfg(test)]
mod generation_metadata_tests {
    use super::parse_published_generation;

    #[test]
    fn missing_generation_is_legacy_zero_but_invalid_values_fail_closed() {
        assert!(parse_published_generation(None).is_ok_and(|generation| generation == 0));
        assert!(
            parse_published_generation(Some("12".into())).is_ok_and(|generation| generation == 12)
        );
        assert!(parse_published_generation(Some("-1".into())).is_err());
        assert!(parse_published_generation(Some("broken".into())).is_err());
    }
}

#[cfg(test)]
mod page_cache_tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::{ExcludeSet, Index, PAGE_CACHE_KIB};

    fn cache_size(index: &Index) -> i64 {
        index
            .conn
            .query_row("PRAGMA cache_size", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn file_backed_connections_get_the_large_page_cache() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.sqlite3");
        let index = Index::open(dir.path(), &db, ExcludeSet::default()).unwrap();
        assert_eq!(cache_size(&index), -PAGE_CACHE_KIB);
        drop(index);
        let read_only =
            Index::open_existing_read_only(dir.path(), &db, ExcludeSet::default()).unwrap();
        assert_eq!(cache_size(&read_only), -PAGE_CACHE_KIB);
    }
}
