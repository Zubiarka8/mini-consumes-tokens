//! Keeps the stored `relation_candidates` table equal to what the
//! `relation_candidates_view` of migration 45 would return (ADR-056).
//!
//! A reindex calls [`begin`] before it writes and [`finish`] after. A fresh
//! table (migration 42 leaves it empty and `ready` unset) is filled in full.
//! Afterwards `TEMP` triggers record what the run touched, and [`finish`]
//! recomputes the candidates of the relations those changes can reach, with
//! the view's own rules ([`crate::schema::STORE_CANDIDATES_SQL`]). A change it
//! cannot bound (the project-config tables) recomputes everything. The
//! candidates of a deleted relation or symbol leave by `ON DELETE CASCADE`.
//!
//! What a candidate `(r, s)` depends on, and so what a change must reach:
//!
//! * `r` itself: a relation inserted by the run is always computed.
//! * the names of symbols and aliases: `s` is named `r.to_name`, or aliased
//!   so (and `r.target_module` / `r.qualifier` name other symbols the rules
//!   look at). A symbol inserted or deleted reaches every relation with its
//!   name in one of those columns, except that a name carried only by
//!   variables local to a function (or by deleted symbols) skips the
//!   unqualified relations of other files, which the view's scope rule keeps
//!   them from: a deleted candidate reaches its relations through its set.
//! * the inheritance chain of `r.qualifier`: an `extends`/`implements`
//!   relation that changed, or a symbol that defines a type, reaches the
//!   relations whose qualifier inherits from it, up to the view's depth.
//!   A change to what some type inherits also reaches the symbols declared in
//!   it (the view's `sr` test).
//! * paths: a file added or removed can be `r.target_path` or a Svelte config;
//!   a module symbol in the run reaches the `@/` and `#` imports, which
//!   resolve through files by path.
//! * a file's language, role or project changing in place, which reaches the
//!   relations with the name or an alias of one of its symbols.
//! * the config tables in [`CONFIG_TABLES`]: their digest is stored, and a
//!   different one rebuilds everything.
//!
//! Rules of the view that look at other symbols of the same file (shadowed
//! modules, local scopes, parent types) are covered because a changed file
//! replaces all its symbols, so every one of its names is in the run.

use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OptionalExtension};

use crate::schema::{STORE_CANDIDATES_SQL, STORE_TS_ALIASES_SQL};
use crate::Result;

/// Tables the view reads through paths, directories or manifests rather than
/// through names. Changing any of them can change any relation's candidates.
const CONFIG_TABLES: [&str; 9] = [
    "cargo_packages",
    "cargo_renames",
    "package_manifests",
    "package_imports",
    "include_dirs",
    "web_roots",
    "ts_configs",
    "ts_paths",
    "vite_aliases",
];

/// What [`begin`] decided about the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Run {
    /// The table is not filled yet: [`finish`] computes it for every relation.
    Full,
    /// The run is tracked: [`finish`] recomputes the relations it reached.
    Incremental,
}

const TRACKING: &str = "
    DROP TRIGGER IF EXISTS temp.cand_symbol_added;
    DROP TRIGGER IF EXISTS temp.cand_symbol_removed;
    DROP TRIGGER IF EXISTS temp.cand_alias_added;
    DROP TRIGGER IF EXISTS temp.cand_alias_removed;
    DROP TRIGGER IF EXISTS temp.cand_relation_added;
    DROP TRIGGER IF EXISTS temp.cand_relation_removed;
    DROP TRIGGER IF EXISTS temp.cand_file_added;
    DROP TRIGGER IF EXISTS temp.cand_file_removed;
    DROP TRIGGER IF EXISTS temp.cand_file_changed;
    DROP TABLE IF EXISTS temp.cand_names;
    DROP TABLE IF EXISTS temp.cand_born;
    DROP TABLE IF EXISTS temp.cand_touched;
    DROP TABLE IF EXISTS temp.cand_wide;
    DROP TABLE IF EXISTS temp.cand_new_rel;
    DROP TABLE IF EXISTS temp.cand_inh;
    DROP TABLE IF EXISTS temp.cand_paths;
    DROP TABLE IF EXISTS temp.cand_files;
    DROP TABLE IF EXISTS temp.cand_flags;
    DROP TABLE IF EXISTS temp.cand_stale;
    DROP TABLE IF EXISTS temp.cand_orphans;
    DROP TRIGGER IF EXISTS temp.cand_member_removed;
    DROP TRIGGER IF EXISTS temp.cand_mapping_removed;
    CREATE TEMP TABLE cand_stale (set_id INTEGER);
    CREATE TEMP TABLE cand_orphans (set_id INTEGER);
    -- A set that lost a member (its symbol was deleted) no longer matches its
    -- hash; the relations that used it are recomputed, so it is dropped.
    CREATE TEMP TRIGGER cand_member_removed AFTER DELETE ON main.candidate_set_members
    BEGIN
        INSERT INTO cand_stale VALUES (OLD.set_id);
    END;
    -- A set a relation stops using may be unused afterwards.
    CREATE TEMP TRIGGER cand_mapping_removed AFTER DELETE ON main.relation_candidate_sets
    BEGIN
        INSERT INTO cand_orphans VALUES (OLD.set_id);
    END;
    CREATE TEMP TABLE cand_names (name TEXT);
    -- Symbols the run inserted, and names that reach other files whatever
    -- the symbols carrying them are (aliases): see `reached`.
    CREATE TEMP TABLE cand_born (id INTEGER);
    CREATE TEMP TABLE cand_touched (file_id INTEGER);
    CREATE TEMP TABLE cand_wide (name TEXT);
    CREATE TEMP TABLE cand_new_rel (id INTEGER);
    CREATE TEMP TABLE cand_inh (from_name TEXT, to_name TEXT);
    CREATE TEMP TABLE cand_paths (path TEXT);
    CREATE TEMP TABLE cand_files (id INTEGER);
    CREATE TEMP TABLE cand_flags (flag TEXT);
    CREATE TEMP TRIGGER cand_symbol_added AFTER INSERT ON main.symbols
    BEGIN
        INSERT INTO cand_names VALUES (NEW.name);
        INSERT INTO cand_born VALUES (NEW.id);
        INSERT INTO cand_touched VALUES (NEW.file_id);
        INSERT INTO cand_flags SELECT 'module' WHERE NEW.kind = 'module';
    END;
    CREATE TEMP TRIGGER cand_symbol_removed AFTER DELETE ON main.symbols
    BEGIN
        INSERT INTO cand_names VALUES (OLD.name);
        INSERT INTO cand_touched VALUES (OLD.file_id);
        INSERT INTO cand_flags SELECT 'module' WHERE OLD.kind = 'module';
    END;
    CREATE TEMP TRIGGER cand_alias_added AFTER INSERT ON main.symbol_aliases
    BEGIN
        INSERT INTO cand_names VALUES (NEW.alias);
        INSERT INTO cand_wide VALUES (NEW.alias);
        INSERT INTO cand_touched SELECT file_id FROM main.symbols WHERE id = NEW.symbol_id;
    END;
    CREATE TEMP TRIGGER cand_alias_removed AFTER DELETE ON main.symbol_aliases
    BEGIN
        INSERT INTO cand_names VALUES (OLD.alias);
        INSERT INTO cand_wide VALUES (OLD.alias);
        INSERT INTO cand_touched SELECT file_id FROM main.symbols WHERE id = OLD.symbol_id;
    END;
    CREATE TEMP TRIGGER cand_relation_added AFTER INSERT ON main.relations
    BEGIN
        INSERT INTO cand_new_rel VALUES (NEW.id);
        INSERT INTO cand_inh
        SELECT (SELECT name FROM main.symbols WHERE id = NEW.from_symbol_id), NEW.to_name
        WHERE NEW.kind IN ('extends', 'implements');
    END;
    -- A removed relation's own candidates leave by cascade. Its from-symbol
    -- is mostly gone already (the cascade runs from the symbol), whose name
    -- the symbol trigger has.
    CREATE TEMP TRIGGER cand_relation_removed AFTER DELETE ON main.relations
    BEGIN
        INSERT INTO cand_inh
        SELECT (SELECT name FROM main.symbols WHERE id = OLD.from_symbol_id), OLD.to_name
        WHERE OLD.kind IN ('extends', 'implements');
    END;
    CREATE TEMP TRIGGER cand_file_added AFTER INSERT ON main.files
    BEGIN
        INSERT INTO cand_paths VALUES (NEW.relative_path);
    END;
    CREATE TEMP TRIGGER cand_file_removed AFTER DELETE ON main.files
    BEGIN
        INSERT INTO cand_paths VALUES (OLD.relative_path);
    END;
    CREATE TEMP TRIGGER cand_file_changed AFTER UPDATE ON main.files
    WHEN NEW.language IS NOT OLD.language OR NEW.role IS NOT OLD.role
        OR NEW.relative_path IS NOT OLD.relative_path
        OR NEW.project IS NOT OLD.project
    BEGIN
        INSERT INTO cand_files VALUES (NEW.id);
        INSERT INTO cand_paths VALUES (OLD.relative_path), (NEW.relative_path);
    END;
";

const UNTRACK: &str = "
    DROP TRIGGER IF EXISTS temp.cand_symbol_added;
    DROP TRIGGER IF EXISTS temp.cand_symbol_removed;
    DROP TRIGGER IF EXISTS temp.cand_alias_added;
    DROP TRIGGER IF EXISTS temp.cand_alias_removed;
    DROP TRIGGER IF EXISTS temp.cand_relation_added;
    DROP TRIGGER IF EXISTS temp.cand_relation_removed;
    DROP TRIGGER IF EXISTS temp.cand_file_added;
    DROP TRIGGER IF EXISTS temp.cand_file_removed;
    DROP TRIGGER IF EXISTS temp.cand_file_changed;
    DROP TABLE IF EXISTS temp.cand_names;
    DROP TABLE IF EXISTS temp.cand_born;
    DROP TABLE IF EXISTS temp.cand_touched;
    DROP TABLE IF EXISTS temp.cand_wide;
    DROP TABLE IF EXISTS temp.cand_new_rel;
    DROP TABLE IF EXISTS temp.cand_inh;
    DROP TABLE IF EXISTS temp.cand_paths;
    DROP TABLE IF EXISTS temp.cand_files;
    DROP TABLE IF EXISTS temp.cand_flags;
    DROP TABLE IF EXISTS temp.cand_scope;
    DROP TABLE IF EXISTS temp.cand_desc;
    DROP TABLE IF EXISTS temp.cand_near;
    DROP TRIGGER IF EXISTS temp.cand_member_removed;
    DROP TRIGGER IF EXISTS temp.cand_mapping_removed;
    DROP TABLE IF EXISTS temp.cand_stale;
    DROP TABLE IF EXISTS temp.cand_orphans;
";

/// Starts tracking the run's changes, unless the table has to be filled first.
pub(crate) fn begin(conn: &Connection) -> Result<Run> {
    if state(conn, "ready")?.as_deref() == Some("1") {
        conn.execute_batch(TRACKING)?;
        Ok(Run::Incremental)
    } else {
        Ok(Run::Full)
    }
}

/// Brings the table in step with what the run wrote. A run that changed no
/// row the candidates depend on writes nothing.
pub(crate) fn finish(conn: &Connection, run: Run) -> Result<()> {
    let digest = config_digest(conn)?;
    let rebuild = run == Run::Full || state(conn, "config_digest")?.as_deref() != Some(&digest);
    if rebuild {
        refresh_all(conn)?;
        set_state(conn, "config_digest", &digest)?;
        set_state(conn, "ready", "1")?;
    } else if reached(conn)? {
        store(conn, false)?;
    } else {
        drop_unused_sets(conn)?;
    }
    conn.execute_batch(UNTRACK)?;
    Ok(())
}

/// Recomputes the candidates of every relation. For a database that was
/// written without tracking (a test that inserts rows by hand).
pub(crate) fn refresh_all(conn: &Connection) -> Result<()> {
    store(conn, true)
}

/// The rows of the table that differ from the view, as `(relation, symbol,
/// side)` with `side` `"missing"` (in the view only) or `"extra"` (in the
/// table only). Empty when they are equal. Also reports, as `(set, 0, side)`,
/// a stored set no relation uses (`"unused_set"`), one with no member
/// (`"empty_set"`), and, as `(set, other, "duplicate_set")`, two sets with the
/// same members. Evaluates the view, so it is slow on a large index: for
/// tests.
pub(crate) fn differences_from_view(conn: &Connection) -> Result<Vec<(i64, i64, &'static str)>> {
    let mut out = Vec::new();
    for (side, sql) in [
        (
            "missing",
            "SELECT relation_id, symbol_id FROM relation_candidates_view
             EXCEPT SELECT relation_id, symbol_id FROM relation_candidates",
        ),
        (
            "extra",
            "SELECT relation_id, symbol_id FROM relation_candidates
             EXCEPT SELECT relation_id, symbol_id FROM relation_candidates_view",
        ),
        (
            "unused_set",
            "SELECT id, 0 FROM candidate_sets
             WHERE id NOT IN (SELECT set_id FROM relation_candidate_sets)",
        ),
        (
            "empty_set",
            "SELECT id, 0 FROM candidate_sets
             WHERE id NOT IN (SELECT set_id FROM candidate_set_members)",
        ),
        (
            "duplicate_set",
            "SELECT MIN(set_id), MAX(set_id) FROM (
                 SELECT set_id, group_concat(symbol_id) AS ids FROM (
                     SELECT set_id, symbol_id FROM candidate_set_members
                     ORDER BY set_id, symbol_id)
                 GROUP BY set_id)
             GROUP BY ids HAVING COUNT(*) > 1",
        ),
    ] {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, side)))?;
        for row in rows {
            out.push(row?);
        }
    }
    Ok(out)
}

pub(crate) fn state(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM relation_candidates_state WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?)
}

pub(crate) fn set_state(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO relation_candidates_state (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value WHERE value <> excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// A digest of the rows of [`CONFIG_TABLES`].
fn config_digest(conn: &Connection) -> Result<String> {
    let mut hash = hmac_sha256::Hash::new();
    for table in CONFIG_TABLES {
        let columns: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?
            .query_map([table], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let row = columns
            .iter()
            .map(|c| format!("quote(\"{c}\")"))
            .collect::<Vec<_>>()
            .join(" || char(31) || ");
        let mut stmt = conn.prepare(&format!("SELECT {row} AS r FROM {table} ORDER BY r"))?;
        hash.update(table.as_bytes());
        for line in stmt.query_map([], |r| r.get::<_, String>(0))? {
            hash.update(line?.as_bytes());
            hash.update(b"\n");
        }
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Fills `temp.cand_scope` with the relations the run's changes can reach.
/// Whether there are any.
fn reached(conn: &Connection) -> Result<bool> {
    conn.execute_batch(
        "DROP TABLE IF EXISTS temp.cand_scope;
         CREATE TEMP TABLE cand_scope (id INTEGER PRIMARY KEY);
         -- Symbols of a file whose language, role or project changed in place,
         -- under every name a relation can use for them.
         CREATE TEMP TABLE cand_moved AS
             SELECT name FROM main.symbols
                 WHERE file_id IN (SELECT id FROM cand_files)
             UNION
             SELECT a.alias FROM main.symbol_aliases a
                 JOIN main.symbols s ON s.id = a.symbol_id
                 WHERE s.file_id IN (SELECT id FROM cand_files);
         INSERT INTO cand_names SELECT name FROM cand_moved;
         INSERT INTO cand_wide SELECT name FROM cand_moved;
         DROP TABLE cand_moved;
         -- A name reaches every relation of that name when an inserted symbol
         -- carrying it is visible from other files: anything but a variable
         -- local to a function, by the view's `local_scope_predicate`.
         INSERT INTO cand_wide SELECT s.name FROM main.symbols s
             WHERE s.id IN (SELECT id FROM cand_born)
               AND (s.kind <> 'variable'
                    OR s.parent IS NULL
                    OR NOT EXISTS (SELECT 1 FROM main.symbols p
                                   WHERE p.file_id = s.file_id AND p.name = s.parent
                                     AND p.kind IN ('function', 'method'))
                    OR EXISTS (SELECT 1 FROM main.symbols p
                               WHERE p.file_id = s.file_id AND p.name = s.parent
                                 AND p.kind NOT IN ('function', 'method', 'variable',
                                                    'constant', 'field')));
         -- A variable the run kept may change scope when a symbol named like
         -- its parent comes or goes in its file.
         INSERT INTO cand_wide SELECT s.name FROM main.symbols s
             WHERE s.kind = 'variable'
               AND s.file_id IN (SELECT file_id FROM cand_touched)
               AND s.parent IN (SELECT name FROM cand_names)
               AND s.id NOT IN (SELECT id FROM cand_born);
         INSERT OR IGNORE INTO cand_scope
             SELECT id FROM main.relations WHERE id IN (SELECT id FROM cand_new_rel);",
    )?;
    let any = |table: &str| -> Result<bool> {
        Ok(
            conn.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {table})"), [], |r| {
                r.get(0)
            })?,
        )
    };
    let mut terms: Vec<&str> = Vec::new();
    if any("cand_names")? || any("cand_inh")? {
        // Subtypes of every changed name: their members' lookups walk through it.
        conn.execute_batch(
            "DROP TABLE IF EXISTS temp.cand_desc;
             DROP TABLE IF EXISTS temp.cand_near;
             CREATE TEMP TABLE cand_edges AS
                 SELECT DISTINCT t.name AS from_name, ir.to_name AS to_name
                 FROM main.relations ir JOIN main.symbols t ON t.id = ir.from_symbol_id
                 WHERE ir.kind IN ('extends', 'implements');
             CREATE INDEX temp.cand_edges_to ON cand_edges(to_name);
             CREATE TEMP TABLE cand_desc (name TEXT PRIMARY KEY);
             INSERT OR IGNORE INTO cand_desc
                 WITH RECURSIVE d(name, depth) AS (
                     SELECT name, 0 FROM cand_names
                     UNION SELECT from_name, 0 FROM cand_inh
                     UNION SELECT to_name, 0 FROM cand_inh
                     UNION SELECT e.from_name, d.depth + 1
                           FROM d JOIN cand_edges e ON e.to_name = d.name
                           WHERE d.depth < 9)
                 SELECT name FROM d WHERE name IS NOT NULL;
             DROP TABLE temp.cand_edges;
             -- What a file whose module came or went declares, or declared.
             CREATE TEMP TABLE cand_near (name TEXT PRIMARY KEY);
             INSERT OR IGNORE INTO cand_near
                 SELECT name FROM cand_names WHERE name IS NOT NULL
                 UNION ALL
                 SELECT name FROM main.symbols
                 WHERE file_id IN (SELECT file_id FROM cand_touched)
                   AND id NOT IN (SELECT id FROM cand_born)
                 UNION ALL
                 SELECT a.alias FROM main.symbols s
                 JOIN main.symbol_aliases a ON a.symbol_id = s.id
                 WHERE s.file_id IN (SELECT file_id FROM cand_touched)
                   AND s.id NOT IN (SELECT id FROM cand_born);",
        )?;
        // Every other changed name (a local variable inserted, any symbol
        // deleted) reaches a relation of another file only through the rules
        // that do not filter by scope: as a member `own` of its qualifier's
        // types, or through the `@/`/`#` alias branch. A deleted symbol that
        // was a candidate emptied a set member, so its relations are in
        // `cand_stale`. The run's own files' relations are all new.
        terms.push("to_name IN (SELECT name FROM temp.cand_wide)");
        terms.push(
            "(to_name IN (SELECT name FROM temp.cand_names)
              AND (qualifier IS NOT NULL
                   OR substr(module, 1, 2) = '@/' OR substr(module, 1, 1) = '#'))",
        );
        // The view reads a pinned module only in the file of the candidate or
        // of the qualifier's type. Every PHP file without a namespace declares
        // the same one, so the module alone would reach most of a project.
        terms.push(
            "(target_module IN (SELECT name FROM temp.cand_names)
              AND (to_name IN (SELECT name FROM temp.cand_near)
                   OR qualifier IN (SELECT name FROM temp.cand_near)
                   OR substr(module, 1, 2) = '@/' OR substr(module, 1, 1) = '#'))",
        );
        terms.push("qualifier IN (SELECT name FROM temp.cand_desc)");
    }
    if any("cand_stale")? {
        terms.push(
            "id IN (SELECT relation_id FROM main.relation_candidate_sets
                    WHERE set_id IN (SELECT set_id FROM temp.cand_stale))",
        );
    }
    if any("cand_flags")? {
        terms.push("substr(module, 1, 2) = '@/' OR substr(module, 1, 1) = '#'");
    }
    if any("cand_paths")? {
        terms.push("target_path IN (SELECT path FROM temp.cand_paths)");
        if conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM cand_paths
                            WHERE path LIKE 'svelte.config.%' OR path LIKE '%/svelte.config.%')",
            [],
            |r| r.get(0),
        )? {
            terms.push("web_app IS NOT NULL");
        }
    }
    if any("cand_files")? {
        terms.push(
            "from_symbol_id IN (SELECT id FROM main.symbols
                                WHERE file_id IN (SELECT id FROM temp.cand_files))",
        );
    }
    if !terms.is_empty() {
        conn.execute_batch(&format!(
            "INSERT OR IGNORE INTO temp.cand_scope
                 SELECT id FROM main.relations WHERE {};",
            terms.join(" OR ")
        ))?;
    }
    any("cand_scope")
}

/// Replaces the stored candidates of the relations in `temp.cand_scope` (every
/// relation when `all`) with the view's.
fn store(conn: &Connection, all: bool) -> Result<()> {
    if all {
        conn.execute_batch(
            "DROP TABLE IF EXISTS temp.cand_scope;
             CREATE TEMP TABLE cand_scope (id INTEGER PRIMARY KEY);
             INSERT INTO cand_scope SELECT id FROM main.relations;
             DELETE FROM main.relation_candidate_sets;
             DELETE FROM main.candidate_sets;",
        )?;
    } else {
        conn.execute_batch(
            "DELETE FROM main.candidate_sets WHERE id IN (SELECT set_id FROM temp.cand_stale);
             DELETE FROM main.relation_candidate_sets
             WHERE relation_id IN (SELECT id FROM temp.cand_scope);",
        )?;
    }
    // The view re-derives, for every candidate, two things that depend on the
    // relation alone: which symbols share the name (the planner finds them by
    // scanning every homonym) and the qualifier's inheritance chain (a
    // recursive query). Both are computed once here.
    conn.execute_batch(
        "DROP TABLE IF EXISTS temp.cs;
         DROP TABLE IF EXISTS temp.cand_targets;
         DROP TABLE IF EXISTS temp.cand_scoped;
         DROP TABLE IF EXISTS temp.cand_callers;
         DROP TABLE IF EXISTS temp.cand_ranges;
         DROP TABLE IF EXISTS temp.cand_nested;
         DROP TABLE IF EXISTS temp.ts_alias_candidates;
         DROP TABLE IF EXISTS temp.qa;
         DROP TABLE IF EXISTS temp.cand_combos;
         DROP TABLE IF EXISTS temp.cand_inh_edges;
         DROP TABLE IF EXISTS temp.cand_anc;
         DROP TABLE IF EXISTS temp.cand_own;
         DROP TABLE IF EXISTS temp.cs_mod;
         DROP TABLE IF EXISTS temp.cand_mod;
         DROP TABLE IF EXISTS temp.cand_mod_types;
         -- The symbols of a kind with a scope that some relation can reach, by
         -- name or alias: the scopes below are read for these only. `CROSS JOIN`
         -- fixes the order, so that a small refresh does not read every symbol.
         CREATE TEMP TABLE cand_targets (name TEXT PRIMARY KEY) WITHOUT ROWID;
         INSERT INTO cand_targets
             SELECT DISTINCT to_name FROM main.relations
             WHERE id IN (SELECT id FROM temp.cand_scope);
         CREATE TEMP TABLE cand_scoped AS
             SELECT s.file_id, s.kind, CASE WHEN s.kind = 'variable' THEN s.parent END AS parent,
                    CASE WHEN s.kind = 'function' THEN s.id END AS id
             FROM temp.cand_targets t CROSS JOIN main.symbols s ON s.name = t.name
             WHERE s.kind IN ('variable', 'function')
             UNION
             SELECT s.file_id, s.kind, CASE WHEN s.kind = 'variable' THEN s.parent END,
                    CASE WHEN s.kind = 'function' THEN s.id END
             FROM temp.cand_targets t CROSS JOIN main.symbol_aliases a ON a.alias = t.name
             CROSS JOIN main.symbols s ON s.id = a.symbol_id
             WHERE s.kind IN ('variable', 'function');
         -- The names whose variables are local to a function, per file, and the
         -- lines of those functions: `local_scope_predicate`, grouped once.
         CREATE TEMP TABLE cand_callers AS
             SELECT p.file_id, p.name FROM temp.cand_scoped v
             CROSS JOIN main.symbols p ON p.name = v.parent AND p.file_id = v.file_id
             WHERE v.kind = 'variable'
             GROUP BY p.file_id, p.name
             HAVING MAX(p.kind IN ('function', 'method'))
                AND NOT MAX(p.kind NOT IN ('function', 'method', 'variable',
                                           'constant', 'field'));
         CREATE UNIQUE INDEX temp.cand_callers_key ON cand_callers(file_id, name);
         CREATE TEMP TABLE cand_ranges AS
             SELECT DISTINCT p.file_id, p.name, p.line, COALESCE(p.end_line, p.line) AS end_line
             FROM temp.cand_callers c
             CROSS JOIN main.symbols p ON p.name = c.name AND p.file_id = c.file_id
             WHERE p.kind IN ('function', 'method');
         CREATE INDEX temp.cand_ranges_key ON cand_ranges(file_id, name, line, end_line);
         -- The functions written inside another function or method, which the
         -- view hides from other files: an earlier one ends on a later line,
         -- or both are on one line and the earlier one ends no sooner. Sorting
         -- all functions of a file pays off when many of them are in scope; for
         -- a few, as after a small edit, each one is looked up as the view does.
         CREATE TEMP TABLE cand_nested (id INTEGER PRIMARY KEY);
         INSERT INTO cand_nested
             SELECT s.id
             FROM (SELECT file_id AS scoped FROM temp.cand_scoped
                   WHERE kind = 'function' GROUP BY file_id HAVING COUNT(*) <= 4)
             CROSS JOIN temp.cand_scoped f ON f.file_id = scoped AND f.kind = 'function'
             CROSS JOIN main.symbols s ON s.id = f.id
             WHERE EXISTS (SELECT 1 FROM main.symbols p
                           WHERE p.file_id = s.file_id AND p.kind IN ('function', 'method')
                             AND (p.line < s.line OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len)));
         INSERT INTO cand_nested
             SELECT id FROM (
                 SELECT id, kind, line, end_line, column + byte_len AS stop,
                        MAX(end_line) OVER (PARTITION BY file_id ORDER BY line, column
                            GROUPS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS outer_line,
                        MAX(CASE WHEN end_line = line THEN column + byte_len END)
                            OVER (PARTITION BY file_id, line ORDER BY column
                            GROUPS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS outer_stop
                 FROM (SELECT file_id AS scoped FROM temp.cand_scoped
                       WHERE kind = 'function' GROUP BY file_id HAVING COUNT(*) > 4)
                 CROSS JOIN main.symbols ON file_id = scoped
                 WHERE kind IN ('function', 'method'))
             WHERE kind = 'function'
               AND (outer_line > end_line OR (end_line = line AND outer_stop >= stop));
         -- `only_file` is the file of a variable local to a function, which the
         -- view's `local_scope_predicate` hides from every other file, so an
         -- unqualified relation never tests the locals of other files. Names
         -- such as `child` or `context` are mostly locals.
         CREATE TEMP TABLE cs AS
             SELECT id, name, parent, file_id,
                    CASE WHEN kind = 'variable' AND parent IS NOT NULL
                          AND EXISTS (SELECT 1 FROM temp.cand_callers p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent)
                         THEN file_id END AS only_file
             FROM main.symbols s
             WHERE name IN (SELECT to_name FROM main.relations
                            WHERE id IN (SELECT id FROM temp.cand_scope));
         CREATE INDEX temp.cs_name_parent ON cs(name, parent);
         CREATE INDEX temp.cs_name_file ON cs(name, only_file);
         -- The files that declare each module a relation pins its target to.
         CREATE TEMP TABLE cand_mod AS
             WITH pinned(name) AS (
                 SELECT DISTINCT target_module FROM main.relations
                 WHERE target_module IS NOT NULL
                   AND id IN (SELECT id FROM temp.cand_scope))
             SELECT m.file_id AS file_id, p.name AS name
             FROM pinned p JOIN main.symbols m ON m.name = p.name AND m.kind = 'module'
             UNION
             SELECT m.file_id, p.name
             FROM pinned p JOIN main.symbol_aliases a ON a.alias = p.name
             JOIN main.symbols m ON m.id = a.symbol_id AND m.kind = 'module';
         CREATE UNIQUE INDEX temp.cand_mod_key ON cand_mod(file_id, name);
         CREATE INDEX temp.cand_mod_name ON cand_mod(name);
         CREATE TEMP TABLE cs_mod AS
             SELECT s.id AS id, s.name AS name, m.name AS module, s.parent AS parent
             FROM temp.cs s JOIN temp.cand_mod m ON m.file_id = s.file_id;
         CREATE INDEX temp.cs_mod_key ON cs_mod(name, module, parent);
         -- The qualifiers whose type is declared in the module pinned with them.
         CREATE TEMP TABLE cand_mod_types AS
             SELECT DISTINCT qt.name AS q, m.name AS module
             FROM main.symbols qt JOIN temp.cand_mod m ON m.file_id = qt.file_id
             WHERE qt.parent IS NULL
               AND qt.name IN (SELECT qualifier FROM main.relations
                               WHERE target_module IS NOT NULL AND qualifier IS NOT NULL
                                 AND id IN (SELECT id FROM temp.cand_scope));
         CREATE INDEX temp.cand_mod_types_key ON cand_mod_types(q, module);
         CREATE TEMP TABLE cand_combos AS
             SELECT DISTINCT r.qualifier AS q, r.to_name AS n,
                             COALESCE(r.target_language, cf.language) AS lang,
                             cf.project AS project
             FROM main.relations r
             JOIN main.symbols c ON c.id = r.from_symbol_id
             JOIN main.files cf ON cf.id = c.file_id
             WHERE r.qualifier IS NOT NULL AND r.targets_parsed = 1
               AND r.id IN (SELECT id FROM temp.cand_scope);
         CREATE TEMP TABLE cand_inh_edges AS
             SELECT DISTINCT t.name AS from_name, tf.language AS lang, tf.project AS project,
                             ir.to_name AS to_name
             FROM main.relations ir
             JOIN main.symbols t ON t.id = ir.from_symbol_id
             JOIN main.files tf ON tf.id = t.file_id
             WHERE ir.kind IN ('extends', 'implements');
         CREATE INDEX temp.cand_inh_edges_from ON cand_inh_edges(from_name, lang);
         CREATE TEMP TABLE cand_anc AS
             WITH RECURSIVE anc(q, lang, project, name, depth) AS (
                 SELECT DISTINCT q, lang, project, q, 0 FROM cand_combos
                 UNION
                 SELECT a.q, a.lang, a.project, e.to_name, a.depth + 1
                 FROM anc a JOIN cand_inh_edges e ON e.from_name = a.name AND e.lang = a.lang
                  AND (a.project IS NULL OR e.project IS NULL OR e.project = a.project)
                 WHERE a.depth < 8)
             SELECT q, lang, project, name, depth FROM anc;
         CREATE INDEX temp.cand_anc_q ON cand_anc(q, lang, depth);
         -- Read only for the names of the relations in scope, which `cs` holds.
         CREATE TEMP TABLE cand_own AS
             SELECT DISTINCT own.name AS name, own.parent AS parent, ownf.language AS lang,
                             ownf.project AS project
             FROM main.symbols own JOIN main.files ownf ON ownf.id = own.file_id
             WHERE own.parent IS NOT NULL
               AND own.name IN (SELECT name FROM temp.cs);
         CREATE INDEX temp.cand_own_key ON cand_own(name, parent, lang);
         CREATE TEMP TABLE qa AS
             SELECT DISTINCT c.q, c.n, c.lang, c.project, a.name
             FROM cand_combos c
             JOIN cand_anc a ON a.q = c.q AND a.lang = c.lang AND a.project IS c.project
                             AND a.depth > 0
             WHERE NOT EXISTS (
                 SELECT 1 FROM cand_anc b
                 JOIN cand_own o ON o.name = c.n AND o.parent = b.name AND o.lang = c.lang
                  AND (c.project IS NULL OR o.project IS NULL OR o.project = c.project)
                 WHERE b.q = c.q AND b.lang = c.lang AND b.project IS c.project
                   AND b.depth < a.depth);
         CREATE INDEX temp.qa_key ON qa(q, n, lang);
         DROP TABLE IF EXISTS temp.cand_rc;
         DROP TABLE IF EXISTS temp.cand_keys;
         DROP TABLE IF EXISTS temp.cand_rep;
         DROP TABLE IF EXISTS temp.cand_vars;
         DROP TABLE IF EXISTS temp.cand_spans;
         -- The view reads a relation's own columns, the language, role and
         -- project of its caller's file, and which file that is only
         --   * to offer the symbols other files cannot see (a variable or a
         --     function inside a function, a file-scoped symbol), which
         --     matters only when the file declares one of that name;
         --   * to place the file under a manifest or an include directory,
         --     for a relation with a `module` or an `include_spec`. A Go
         --     `module` is an import path, which means the same in every file.
         -- It reads the line only to place the relation inside a function that
         -- declares a variable of that name. A pinned module says nothing about
         -- a member its qualifier can only inherit: once the type is known to
         -- be in the module, the ancestors are found by name alone. So relations that agree on all of
         -- those have the same candidates, whatever their files: evaluate one
         -- per group. A name defined hundreds of times is written in
         -- thousands of places, many of them alike.
         CREATE TEMP TABLE cand_vars AS
             SELECT file_id, name, MAX(kind = 'variable') AS variable
             FROM (SELECT file_id, name, kind FROM main.symbols
                   WHERE (kind IN ('variable', 'function') OR file_scoped <> 0)
                     AND name IN (SELECT name FROM temp.cs)
                   UNION ALL
                   SELECT s.file_id, a.alias, s.kind FROM main.symbol_aliases a
                   JOIN main.symbols s ON s.id = a.symbol_id
                   WHERE s.kind IN ('variable', 'function') OR s.file_scoped <> 0)
             GROUP BY file_id, name;
         CREATE UNIQUE INDEX temp.cand_vars_key ON cand_vars(file_id, name);
         -- Two lines with the same last function start before them and the same
         -- first function end after them are inside the same functions.
         CREATE TEMP TABLE cand_spans AS
             SELECT file_id, line, COALESCE(end_line, line) AS end_line FROM main.symbols
             WHERE kind IN ('function', 'method')
               AND file_id IN (SELECT file_id FROM temp.cand_vars WHERE variable);
         CREATE INDEX temp.cand_spans_start ON cand_spans(file_id, line);
         CREATE INDEX temp.cand_spans_end ON cand_spans(file_id, end_line);
         CREATE TEMP TABLE cand_rep AS
             SELECT r.id AS id,
                    MIN(r.id) OVER (PARTITION BY r.to_name, r.kind, r.qualifier,
                        CASE WHEN v.name IS NOT NULL OR r.include_spec IS NOT NULL
                                  OR (r.module IS NOT NULL AND cf.language <> 'go')
                             THEN c.file_id END,
                        CASE WHEN v.variable
                             THEN (SELECT MAX(line) FROM temp.cand_spans
                                   WHERE file_id = c.file_id AND line <= r.line) END,
                        CASE WHEN v.variable
                             THEN (SELECT MIN(end_line) FROM temp.cand_spans
                                   WHERE file_id = c.file_id AND end_line >= r.line) END,
                        cf.language, cf.role, cf.project,
                        r.target_path, r.target_language, r.external, r.targets_parsed,
                        r.module, r.member, r.target_kind,
                        CASE WHEN mt.q IS NULL
                                  OR EXISTS (SELECT 1 FROM temp.cand_own o
                                             WHERE o.name = r.to_name AND o.parent = r.qualifier)
                             THEN r.target_module END,
                        r.not_field,
                        r.top_level, r.web_app, r.include_spec, r.package) AS rep
             FROM main.relations r
             JOIN main.symbols c ON c.id = r.from_symbol_id
             JOIN main.files cf ON cf.id = c.file_id
             LEFT JOIN temp.cand_vars v ON v.file_id = c.file_id AND v.name = r.to_name
             LEFT JOIN temp.cand_mod_types mt ON mt.q = r.qualifier
                                             AND mt.module = r.target_module
             WHERE r.id IN (SELECT id FROM temp.cand_scope);
         CREATE INDEX temp.cand_rep_rep ON cand_rep(rep);
         CREATE TEMP TABLE cand_rc (
             relation_id INTEGER NOT NULL, symbol_id INTEGER NOT NULL,
             PRIMARY KEY (relation_id, symbol_id)) WITHOUT ROWID;",
    )?;
    conn.execute_batch(STORE_TS_ALIASES_SQL)?;
    conn.execute_batch(STORE_CANDIDATES_SQL)?;
    store_sets(conn, all)?;
    conn.execute_batch(
        "DROP TABLE temp.cand_rc; DROP TABLE temp.cand_keys; DROP TABLE temp.cand_rep; DROP TABLE temp.cand_vars;
         DROP TABLE temp.cand_spans;
         DROP TABLE temp.cs; DROP TABLE temp.cand_targets; DROP TABLE temp.cand_scoped;
         DROP TABLE temp.cand_callers; DROP TABLE temp.cand_ranges;
         DROP TABLE temp.cand_nested; DROP TABLE temp.ts_alias_candidates; DROP TABLE temp.qa; DROP TABLE temp.cand_combos;
         DROP TABLE temp.cand_inh_edges; DROP TABLE temp.cand_anc; DROP TABLE temp.cand_own;
         DROP TABLE temp.cs_mod; DROP TABLE temp.cand_mod; DROP TABLE temp.cand_mod_types;
         DROP TABLE IF EXISTS temp.cand_desc; DROP TABLE IF EXISTS temp.cand_near;
         DROP TABLE temp.cand_scope;",
    )?;
    Ok(())
}

/// Stores `temp.cand_rc` as sets: one set per distinct list of symbols, and one
/// `relation_candidate_sets` row per relation in it (`cand_rc` holds the
/// representatives of `cand_rep`; every relation takes its representative's). A relation with no
/// candidate has no row.
fn store_sets(conn: &Connection, all: bool) -> Result<()> {
    conn.create_scalar_function(
        "mct_set_hash",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let ids: String = ctx.get(0)?;
            Ok(hmac_sha256::Hash::hash(ids.as_bytes())[..16].to_vec())
        },
    )?;
    // `cand_rc` is read in key order, so `group_concat` lists the ids sorted.
    conn.execute_batch(
        "CREATE TEMP TABLE cand_keys AS
             SELECT relation_id, mct_set_hash(group_concat(symbol_id)) AS hash
             FROM (SELECT relation_id, symbol_id FROM temp.cand_rc ORDER BY relation_id, symbol_id)
             GROUP BY relation_id;
         CREATE INDEX temp.cand_keys_hash ON cand_keys(hash);",
    )?;
    let before: i64 = conn.query_row(
        "SELECT COALESCE(MAX(id), 0) FROM main.candidate_sets",
        [],
        |r| r.get(0),
    )?;
    conn.execute_batch(
        "INSERT OR IGNORE INTO main.candidate_sets (hash) SELECT DISTINCT hash FROM temp.cand_keys;",
    )?;
    // Members of the sets just created, read from one relation that has each.
    conn.execute(
        "INSERT INTO main.candidate_set_members (set_id, symbol_id)
         SELECT s.id, rc.symbol_id
         FROM main.candidate_sets s
         JOIN (SELECT hash, MIN(relation_id) AS rep FROM temp.cand_keys GROUP BY hash) k
              ON k.hash = s.hash
         JOIN temp.cand_rc rc ON rc.relation_id = k.rep
         WHERE s.id > ?1",
        [before],
    )?;
    conn.execute_batch(
        "INSERT INTO main.relation_candidate_sets (relation_id, set_id)
         SELECT m.id, s.id FROM temp.cand_rep m
         JOIN temp.cand_keys k ON k.relation_id = m.rep
         JOIN main.candidate_sets s ON s.hash = k.hash;",
    )?;
    // A full refresh emptied the tables first, so nothing is left unused.
    if all {
        Ok(())
    } else {
        drop_unused_sets(conn)
    }
}

/// Deletes the sets that relations stopped using during the run.
fn drop_unused_sets(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM main.candidate_sets
         WHERE id IN (SELECT set_id FROM temp.cand_orphans)
           AND NOT EXISTS (SELECT 1 FROM main.relation_candidate_sets
                           WHERE set_id = candidate_sets.id);",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use rusqlite::Connection;

    use super::{begin, differences_from_view, finish, refresh_all, Run};

    fn database() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        crate::search::register_functions(&conn).unwrap();
        crate::schema::migrations().to_latest(&mut conn).unwrap();
        conn
    }

    fn candidates(conn: &Connection) -> Vec<(i64, i64)> {
        conn.prepare("SELECT relation_id, symbol_id FROM relation_candidates ORDER BY 1, 2")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// Fills the table, then runs `change` as a tracked reindex would.
    fn fill_then_change(conn: &Connection, change: &str) {
        let first = begin(conn).unwrap();
        assert_eq!(first, Run::Full);
        finish(conn, first).unwrap();
        let run = begin(conn).unwrap();
        assert_eq!(run, Run::Incremental);
        conn.execute_batch(change).unwrap();
        finish(conn, run).unwrap();
        assert_eq!(differences_from_view(conn).unwrap(), vec![]);
    }

    /// Runs `change` as a tracked reindex and checks the table against the view.
    fn tracked(conn: &Connection, change: &str) {
        let run = begin(conn).unwrap();
        assert_eq!(run, Run::Incremental);
        conn.execute_batch(change).unwrap();
        finish(conn, run).unwrap();
        assert_eq!(
            differences_from_view(conn).unwrap(),
            vec![],
            "after: {change}"
        );
    }

    /// Replaces file `f`'s symbols (and so its relations) as a reparse does,
    /// with new ids from `id`: a function `work` holding `kind`, whose parent
    /// is `parent`, and a class `C` with a variable `v`.
    fn reparse(f: i64, id: i64, work_kind: &str, parent: &str) -> String {
        format!(
            "DELETE FROM symbols WHERE file_id = {f};
             INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len) VALUES
                 ({id}, {f}, 'work', '{work_kind}', NULL, 1, 10, 1, 1),
                 ({}, {f}, 'kind', 'variable', {parent}, 2, 2, 1, 1),
                 ({}, {f}, 'C', 'class', NULL, 11, 20, 1, 1),
                 ({}, {f}, 'v', 'variable', 'C', 12, 12, 1, 1);
             INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len, targets_parsed)
                 VALUES ({id}, 'references', 'kind', 3, 1, 1, 1), ({id}, 'references', 'top', 3, 1, 1, 1);",
            id + 1,
            id + 2,
            id + 3
        )
    }

    /// A reparse gives every symbol of a file a new id. A name carried only by
    /// variables local to a function then skips other files' unqualified
    /// relations; every scope transition must still match the view.
    #[test]
    fn local_variable_edits_keep_the_table_equal_to_the_view() {
        let conn = database();
        let mut files = String::new();
        for f in 1..=52 {
            files.push_str(&format!(
                "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                     VALUES ({f}, 'src/f{f}.rs', 'rust', '', 0);"
            ));
        }
        conn.execute_batch(&files).unwrap();
        let mut setup = String::new();
        for f in 1..=50 {
            setup.push_str(&reparse(f, f * 10, "function", "'work'"));
        }
        // File 51 reads the names from outside, plainly and qualified.
        setup.push_str(
            "INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len) VALUES
                 (1001, 51, 'user', 'function', NULL, 1, 9, 1, 1),
                 (1002, 52, 'kind', 'function', NULL, 1, 2, 1, 1),
                 (1003, 52, 'top', 'variable', NULL, 3, 3, 1, 1);
             INSERT INTO relations (from_symbol_id, kind, to_name, qualifier, target_path, line, column, byte_len, targets_parsed) VALUES
                 (1001, 'references', 'kind', NULL, NULL, 2, 1, 1, 1),
                 (1001, 'references', 'kind', 'work', NULL, 3, 1, 1, 1),
                 (1001, 'references', 'v', 'C', NULL, 4, 1, 1, 1),
                 (1001, 'references', 'v', NULL, NULL, 5, 1, 1, 1),
                 (1001, 'references', 'top', NULL, NULL, 6, 1, 1, 1),
                 (1001, 'references', 'kindly', NULL, 'src/f1.rs', 7, 1, 1, 1),
                 (1001, 'references', 'x', 'Sub', NULL, 8, 1, 1, 1);
             -- `Sub.x` reaches `Base.x` through inheritance unless some `x`
             -- has the parent `Sub`, whatever its scope.
             INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len) VALUES
                 (1005, 52, 'Sub', 'class', NULL, 5, 6, 1, 1),
                 (1006, 52, 'Base', 'class', NULL, 7, 9, 1, 1),
                 (1007, 52, 'x', 'field', 'Base', 8, 8, 1, 1);
             INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len, targets_parsed)
                 VALUES (1005, 'extends', 'Base', 5, 1, 1, 1);",
        );
        conn.execute_batch(&setup).unwrap();
        let first = begin(&conn).unwrap();
        finish(&conn, first).unwrap();
        assert_eq!(differences_from_view(&conn).unwrap(), vec![]);
        let mut id = 2000;
        let mut next = || {
            id += 10;
            id
        };
        // One file edited: new ids, same shape.
        tracked(&conn, &reparse(1, next(), "function", "'work'"));
        // Local to visible and back: a missing parent, then a class parent.
        tracked(&conn, &reparse(1, next(), "function", "'gone'"));
        tracked(&conn, &reparse(1, next(), "function", "'work'"));
        tracked(&conn, &reparse(1, next(), "class", "'work'"));
        tracked(&conn, &reparse(1, next(), "function", "'work'"));
        // Visible to local: a top-level variable moves into a function.
        tracked(
            &conn,
            "DELETE FROM symbols WHERE id = 1003;
             INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len)
                 VALUES (1004, 52, 'top', 'variable', 'kind', 2, 2, 1, 1);",
        );
        // A deleted candidate, then a local variable gaining an alias.
        tracked(&conn, "DELETE FROM symbols WHERE id = 1002;");
        let local = conn
            .query_row(
                "SELECT id FROM symbols WHERE file_id = 1 AND name = 'kind'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap();
        tracked(
            &conn,
            &format!("INSERT INTO symbol_aliases (symbol_id, alias) VALUES ({local}, 'kindly');"),
        );
        // A local `x` of a function `Sub` hides the inherited member, and
        // leaves.
        // `x` alone changes, so only its name reaches `Sub.x`.
        tracked(
            &conn,
            "INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len)
                 VALUES (1010, 1, 'Sub', 'function', NULL, 30, 40, 1, 1);",
        );
        let inherited = candidates(&conn);
        tracked(
            &conn,
            "INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len)
                 VALUES (1011, 1, 'x', 'variable', 'Sub', 31, 31, 1, 1);",
        );
        assert_ne!(
            candidates(&conn),
            inherited,
            "the scenario must move a candidate"
        );
        tracked(&conn, "DELETE FROM symbols WHERE id = 1011;");
        tracked(&conn, "DELETE FROM symbols WHERE id = 1010;");
        // Renamed and renamed back.
        tracked(
            &conn,
            "UPDATE files SET relative_path = 'src/moved.rs' WHERE id = 1;",
        );
        tracked(
            &conn,
            "UPDATE files SET relative_path = 'src/f1.rs' WHERE id = 1;",
        );
        // A burst of 50 reparses in one run, overlapping a scope change.
        let mut burst = String::new();
        for f in 1..=50 {
            let parent = if f == 7 { "NULL" } else { "'work'" };
            burst.push_str(&reparse(f, next(), "function", parent));
        }
        tracked(&conn, &burst);
        // The file reading them is deleted.
        tracked(&conn, "DELETE FROM files WHERE id = 51;");
    }

    /// An include directory offers `b.x` only while no file `b.x` stands
    /// beside the includer. The file that appears holds no symbol named like
    /// the relation, so only its path tells the refresh to look again.
    #[test]
    fn a_file_appearing_at_an_include_path_withdraws_the_directory_candidate() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'src/c.x', 'alpha', '', 0), (2, 'inc/dir/b.x', 'alpha', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len) VALUES
                 (1, 1, 'caller', 'function', 1, 1, 1), (2, 2, 'get', 'function', 1, 1, 1);
             INSERT INTO include_dirs (manifest_path, directory, position, include_path)
                 VALUES ('CMakeLists.txt', '', 0, 'inc/dir');
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_path, include_spec)
                 VALUES (1, 1, 'calls', 'get', 1, 1, 1, 1, 'b.x', 'b.x');",
        )
        .unwrap();
        fill_then_change(
            &conn,
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (3, 'b.x', 'alpha', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (3, 3, 'other', 'function', 1, 1, 1);",
        );
        assert_eq!(candidates(&conn), vec![]);
    }

    /// A `@/` import resolves to the module symbol of a file by path, whatever
    /// the symbol is named, so a new module symbol must reach the import.
    #[test]
    fn a_new_module_symbol_reaches_an_alias_import_that_resolves_to_its_file() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'app/main.ts', 'javascript_typescript', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (1, 1, 'main', 'function', 1, 1, 1);
             INSERT INTO ts_configs (manifest_path, directory) VALUES ('app/tsconfig.json', 'app');
             INSERT INTO ts_paths (manifest_path, position, pattern, target)
                 VALUES ('app/tsconfig.json', 0, '@/*', 'app/src/*');
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_kind, module)
                 VALUES (1, 1, 'imports', 'x', 1, 1, 1, 1, 'module', '@/lib/x');",
        )
        .unwrap();
        fill_then_change(
            &conn,
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (2, 'app/src/lib/x.ts', 'javascript_typescript', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (2, 2, 'x.ts', 'module', 1, 1, 1);",
        );
        assert_eq!(candidates(&conn), vec![(1, 2)]);
    }

    /// Project-config tables are not tracked row by row: a different digest
    /// recomputes everything.
    #[test]
    fn a_changed_project_config_table_recomputes_every_relation() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'pkg/src/c.rs', 'rust', '', 0), (2, 'pkg/src/lib.rs', 'rust', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len) VALUES
                 (1, 1, 'caller', 'function', 1, 1, 1), (2, 2, 'get', 'function', 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, module)
                 VALUES (1, 1, 'calls', 'get', 1, 1, 1, 1, 'pkg_name');",
        )
        .unwrap();
        fill_then_change(
            &conn,
            "INSERT INTO cargo_packages (manifest_path, directory, crate_name)
                 VALUES ('pkg/Cargo.toml', 'pkg', 'pkg_name');",
        );
        assert_eq!(candidates(&conn), vec![(1, 2)]);
    }
    /// Relations that agree on every column but their line share one
    /// evaluation, except where the line decides: a local variable is a
    /// candidate only inside its function.
    #[test]
    fn alike_relations_share_candidates_unless_the_line_places_them_in_a_function() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'a.x', 'alpha', '', 0), (2, 'b.x', 'alpha', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len, end_line)
                 VALUES (1, 1, 'f', 'function', 1, 1, 1, 5), (2, 1, 'g', 'function', 10, 1, 1, 20),
                        (4, 2, 'get', 'function', 1, 1, 1, 1);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len)
                 VALUES (3, 1, 'v', 'variable', 'f', 2, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 1, 'calls', 'v', 2, 1, 1, 1), (2, 2, 'calls', 'v', 15, 1, 1, 1),
                 (3, 1, 'calls', 'get', 2, 1, 1, 1), (4, 1, 'calls', 'get', 3, 1, 1, 1);",
        )
        .unwrap();
        fill_then_change(&conn, "UPDATE files SET content_hash = 'x' WHERE id = 2;");
        refresh_all(&conn).unwrap();
        assert_eq!(differences_from_view(&conn).unwrap(), vec![]);
        assert_eq!(candidates(&conn), vec![(1, 3), (3, 4), (4, 4)]);
        // Relations 3 and 4 are alike and share one stored set.
        let sets: i64 = conn
            .query_row("SELECT COUNT(*) FROM candidate_sets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sets, 2);
    }

    /// Relations grouped by the functions around their line, at every edge: the
    /// first and last line of a function, two on one line, a nested one, one
    /// without an end, and the lines between them.
    #[test]
    fn a_line_groups_with_the_lines_inside_the_same_functions() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'a.x', 'alpha', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len, end_line) VALUES
                 (1, 1, 'f', 'function', 2, 1, 1, 9), (2, 1, 'inner', 'method', 4, 1, 1, 6),
                 (3, 1, 'g', 'function', 9, 5, 1, 12), (4, 1, 'open', 'function', 14, 1, 1, NULL),
                 (5, 1, 'm', 'module', 1, 1, 1, 16);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (11, 1, 'v', 'variable', 'f', 3, 1, 1), (12, 1, 'v', 'variable', 'inner', 5, 1, 1),
                 (13, 1, 'v', 'variable', 'g', 10, 1, 1), (14, 1, 'v', 'variable', 'open', 14, 1, 1);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 16)
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed)
                 SELECT i, 5, 'references', 'v', i, 1, 1, 1 FROM n;",
        )
        .unwrap();
        refresh_all(&conn).unwrap();
        assert_eq!(differences_from_view(&conn).unwrap(), vec![]);
        let of = |line: i64| -> Vec<i64> {
            candidates(&conn)
                .into_iter()
                .filter_map(|(r, s)| (r == line).then_some(s))
                .collect()
        };
        let none: Vec<i64> = vec![];
        assert_eq!([of(1), of(13), of(15)], [none.clone(), none.clone(), none]);
        assert_eq!([of(3), of(5), of(7)], [vec![11], vec![11, 12], vec![11]]);
        assert_eq!([of(9), of(12), of(14)], [vec![11, 13], vec![13], vec![14]]);
    }

    /// Relations of different files share one evaluation, except where the
    /// caller's file decides: a symbol only its own file sees, the file's
    /// language or role, or its place under a manifest or include directory.
    #[test]
    fn alike_relations_of_different_files_share_candidates_unless_the_file_decides() {
        let conn = database();
        let mut setup = String::new();
        for (f, path, language, role) in [
            (1, "a/one.rs", "rust", "production"),
            (2, "b/two.rs", "rust", "production"),
            (3, "c/three.rs", "rust", "test"),
            (4, "d/four.x", "alpha", "production"),
            (5, "e/five.rs", "rust", "fixture"),
            (6, "f/six.rs", "rust", "production"),
        ] {
            setup.push_str(&format!(
                "INSERT INTO files (id, relative_path, language, role, content_hash, last_indexed_at)
                     VALUES ({f}, '{path}', '{language}', '{role}', '', 0);
                 INSERT INTO symbols (id, file_id, name, kind, line, end_line, column, byte_len)
                     VALUES ({f}00, {f}, 'user{f}', 'function', 1, 90, 1, 1);"
            ));
            for name in ["shared", "fixed", "hidden", "nested", "local", "short"] {
                setup.push_str(&format!(
                    "INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len,
                                            targets_parsed)
                         VALUES ({f}00, 'calls', '{name}', 5, 1, 1, 1);"
                ));
            }
            setup.push_str(&format!(
                "INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len,
                                        targets_parsed, module, target_path, include_spec) VALUES
                     ({f}00, 'calls', 'shared', 6, 1, 1, 1, 'ren', NULL, NULL),
                     ({f}00, 'calls', 'shared', 7, 1, 1, 1, NULL, 'inc.x', 'one.rs'),
                     ({f}00, 'calls', 'short', 8, 1, 1, 1, NULL, 'a/one.rs', NULL);"
            ));
        }
        setup.push_str(
            "INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len,
                                  file_scoped) VALUES
                 (1, 1, 'shared', 'function', NULL, 91, 92, 1, 1, 0),
                 (2, 3, 'shared', 'function', NULL, 91, 92, 1, 1, 0),
                 (3, 5, 'fixed', 'function', NULL, 91, 92, 1, 1, 0),
                 (4, 1, 'hidden', 'constant', NULL, 93, 93, 1, 1, 1),
                 (5, 2, 'nested', 'function', NULL, 10, 12, 1, 1, 0),
                 (6, 1, 'local', 'variable', 'user1', 2, 2, 1, 1, 0),
                 (7, 1, 'long', 'variable', 'user1', 3, 3, 1, 1, 0);
             INSERT INTO symbol_aliases (symbol_id, alias) VALUES (7, 'short');
             INSERT INTO include_dirs (manifest_path, directory, position, include_path)
                 VALUES ('b/CMakeLists.txt', 'b', 0, 'a');
             INSERT INTO cargo_renames (manifest_path, alias, directory, target_directory)
                 VALUES ('b/Cargo.toml', 'ren', 'b', 'a');",
        );
        conn.execute_batch(&setup).unwrap();
        refresh_all(&conn).unwrap();
        assert_eq!(differences_from_view(&conn).unwrap(), vec![]);
        let callers = |symbol: i64, line: i64| -> Vec<i64> {
            conn.prepare(
                "SELECT r.from_symbol_id / 100 FROM relation_candidates c
                 JOIN relations r ON r.id = c.relation_id
                 WHERE c.symbol_id = ?1 AND r.line = ?2 ORDER BY 1",
            )
            .unwrap()
            .query_map([symbol, line], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
        };
        assert_eq!(
            callers(1, 5),
            vec![1, 2, 3, 5, 6],
            "other language left out"
        );
        assert_eq!(callers(3, 5), vec![3, 5], "a fixture, not from production");
        for symbol in [4, 6] {
            assert_eq!(callers(symbol, 5), vec![1], "only its own file sees it");
        }
        assert_eq!(callers(5, 5), vec![2], "a nested function");
        assert_eq!(callers(1, 6), vec![2], "the crate renamed by one manifest");
        assert_eq!(
            callers(1, 7),
            vec![2],
            "the include directory of one project"
        );
        assert_eq!(callers(7, 8), vec![1], "a local alias");
    }

    /// Two projects declare the same class and member: each sees its own, by
    /// name and through inheritance, and a file outside them sees both. Moving
    /// a file between projects in place recomputes what it reaches.
    #[test]
    fn a_name_reaches_no_symbol_of_another_project() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at, project) VALUES
                 (1, 'a/lib.x', 'alpha', '', 0, 'a'), (2, 'b/lib.x', 'alpha', '', 0, 'b'),
                 (3, 'a/use.x', 'alpha', '', 0, 'a'), (4, 'b/use.x', 'alpha', '', 0, 'b'),
                 (5, 'use.x', 'alpha', '', 0, NULL);
             -- In a, `Game` inherits `go`; in b it declares its own.
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'Game', 'class', NULL, 1, 1, 1), (2, 1, 'Base', 'class', NULL, 2, 1, 1),
                 (3, 1, 'go', 'method', 'Base', 3, 1, 1),
                 (4, 2, 'Game', 'class', NULL, 1, 1, 1), (5, 2, 'go', 'method', 'Game', 2, 1, 1),
                 (13, 3, 'u', 'function', NULL, 1, 1, 1), (14, 4, 'u', 'function', NULL, 1, 1, 1),
                 (15, 5, 'u', 'function', NULL, 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, qualifier, line, column,
                                    byte_len, targets_parsed) VALUES
                 (1, 1, 'extends', 'Base', NULL, 1, 1, 1, 1),
                 (31, 13, 'references', 'Game', NULL, 5, 1, 1, 1),
                 (32, 13, 'calls', 'go', 'Game', 6, 1, 1, 1),
                 (41, 14, 'references', 'Game', NULL, 5, 1, 1, 1),
                 (42, 14, 'calls', 'go', 'Game', 6, 1, 1, 1),
                 (51, 15, 'references', 'Game', NULL, 5, 1, 1, 1);
             -- a's library is also a module that b imports by an alias.
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (6, 1, 'lib.x', 'module', 1, 1, 1);
             INSERT INTO symbol_aliases (symbol_id, alias) VALUES (6, 'id://lib');
             INSERT INTO relations (id, from_symbol_id, kind, to_name, target_kind, line, column,
                                    byte_len, targets_parsed)
                 VALUES (43, 14, 'imports', 'id://lib', 'module', 7, 1, 1, 1);",
        )
        .unwrap();
        refresh_all(&conn).unwrap();
        assert_eq!(differences_from_view(&conn).unwrap(), vec![]);
        assert_eq!(
            candidates(&conn),
            [(1, 2), (31, 1), (32, 3), (41, 4), (42, 5), (51, 1), (51, 4)]
        );
        let run = begin(&conn).unwrap();
        finish(&conn, run).unwrap();
        tracked(&conn, "UPDATE files SET project = 'b' WHERE id = 3;");
        assert!(candidates(&conn).contains(&(32, 5)));
        tracked(&conn, "UPDATE files SET project = NULL WHERE id = 2;");
        tracked(&conn, "UPDATE files SET project = 'a' WHERE id IN (2, 3);");
        // Only the aliased file moves: out of every project, then into another.
        tracked(&conn, "UPDATE files SET project = NULL WHERE id = 1;");
        assert!(candidates(&conn).contains(&(43, 6)));
        tracked(&conn, "UPDATE files SET project = 'c' WHERE id = 1;");
        assert!(!candidates(&conn).contains(&(43, 6)));
    }

    /// A set that lost a member is not reused when a new symbol takes the
    /// deleted symbol's id, and a set no relation uses any more is deleted.
    #[test]
    fn a_set_that_lost_a_member_is_dropped_and_an_unused_set_is_deleted() {
        let conn = database();
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'a.x', 'alpha', '', 0), (2, 'b.x', 'alpha', '', 0), (3, 'c.x', 'alpha', '', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len) VALUES
                 (1, 1, 'caller', 'function', 1, 1, 1), (2, 2, 'get', 'function', 1, 1, 1),
                 (3, 3, 'get', 'function', 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES (1, 1, 'calls', 'get', 1, 1, 1, 1);",
        )
        .unwrap();
        // The deleted symbol's id comes back as another `get` in the same run.
        fill_then_change(
            &conn,
            "DELETE FROM symbols WHERE id = 3;
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (3, 3, 'get', 'method', 1, 1, 1);",
        );
        assert_eq!(candidates(&conn), vec![(1, 2), (1, 3)]);
        let run = begin(&conn).unwrap();
        conn.execute_batch("DELETE FROM symbols WHERE id = 1;")
            .unwrap();
        finish(&conn, run).unwrap();
        assert_eq!(differences_from_view(&conn).unwrap(), vec![]);
        let sets: i64 = conn
            .query_row("SELECT COUNT(*) FROM candidate_sets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sets, 0);
    }

    /// SQLite operations (in thousands) of a full refresh over `n` modules
    /// that each declare a class `Item` with a method `hit` and use both,
    /// pinned to their own module.
    fn pinned_homonyms_cost(n: usize) -> usize {
        let mut conn = database();
        let mut setup = String::from("BEGIN;");
        for f in 1..=n {
            setup.push_str(&format!(
                "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                     VALUES ({f}, 'p{f}/Item.x', 'alpha', '', 0);
                 INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len)
                     VALUES ({f}0, {f}, 'p{f}', 'module', NULL, 1, 1, 1, 1),
                            ({f}1, {f}, 'Item', 'class', NULL, 2, 5, 1, 1),
                            ({f}2, {f}, 'hit', 'method', 'Item', 3, 3, 1, 1),
                            ({f}3, {f}, 'use{f}', 'function', NULL, 6, 9, 1, 1);
                 INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len,
                                        targets_parsed, qualifier, target_module)
                     VALUES ({f}3, 'references', 'Item', 7, 1, 1, 1, NULL, 'p{f}'),
                            ({f}3, 'calls', 'hit', 8, 1, 1, 1, 'Item', 'p{f}');"
            ));
        }
        conn.execute_batch(&(setup + "COMMIT;")).unwrap();
        let ticks = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&ticks);
        conn.progress_handler(
            1000,
            Some(move || {
                counter.fetch_add(1, Ordering::Relaxed);
                false
            }),
        )
        .unwrap();
        refresh_all(&conn).unwrap();
        let cost = ticks.load(Ordering::Relaxed);
        conn.progress_handler(0, None::<fn() -> bool>).unwrap();
        assert_eq!(candidates(&conn).len(), 2 * n, "one target per relation");
        cost
    }

    /// Four times the modules may cost about four times the work, not sixteen:
    /// a relation pinned to a module must not test the homonyms of the others.
    #[test]
    fn pinned_relations_do_not_test_the_homonyms_of_other_modules() {
        let (small, large) = (pinned_homonyms_cost(100), pinned_homonyms_cost(400));
        assert!(small > 0, "nothing was counted");
        assert!(
            large < small * 7,
            "100 modules: {small}k operations, 400 modules: {large}k"
        );
    }

    /// VM operations of one full refresh over `n` files that each declare
    /// `README` and link the next file's by its path.
    fn pinned_refresh_work(n: i64) -> usize {
        let mut conn = database();
        conn.execute_batch(&format!(
            "WITH RECURSIVE k(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < {n})
             INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 SELECT i, 'p' || i || '/README.md', 'markdown', '', 0 FROM k;
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 SELECT id, id, 'README', 'module', 1, 1, 1 FROM files;
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_kind, target_path)
                 SELECT id, id, 'references', 'README', 1, 1, 1, 1, 'module',
                        'p' || (id % {n} + 1) || '/README.md' FROM files;
             ANALYZE;"
        ))
        .unwrap();
        let ticks = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&ticks);
        conn.progress_handler(
            100,
            Some(move || {
                counter.fetch_add(1, Ordering::Relaxed);
                false
            }),
        )
        .unwrap();
        refresh_all(&conn).unwrap();
        conn.progress_handler(0, None::<fn() -> bool>).unwrap();
        let expected: Vec<_> = (1..=n).map(|id| (id, id % n + 1)).collect();
        assert_eq!(candidates(&conn), expected);
        ticks.load(Ordering::Relaxed)
    }

    /// A relation that names its target's file does not test the homonyms of
    /// every other file: four times the files cost about four times the work.
    #[test]
    fn relations_pinned_to_a_file_do_not_test_homonyms_of_other_files() {
        let (small, large) = (pinned_refresh_work(200), pinned_refresh_work(800));
        assert!(large < small * 6, "{small} -> {large}");
    }

    /// SQLite operations (in hundreds) of one full refresh of `setup`.
    fn refresh_work(setup: &str) -> (Connection, usize) {
        let mut conn = database();
        conn.execute_batch(setup).unwrap();
        let ticks = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&ticks);
        conn.progress_handler(
            100,
            Some(move || {
                counter.fetch_add(1, Ordering::Relaxed);
                false
            }),
        )
        .unwrap();
        refresh_all(&conn).unwrap();
        conn.progress_handler(0, None::<fn() -> bool>).unwrap();
        (conn, ticks.load(Ordering::Relaxed))
    }

    /// A minified file: `n` functions `e` on one line, each with a local `t`
    /// that it reads, and `n` more functions that another file calls.
    fn minified_work(n: i64) -> usize {
        let (conn, work) = refresh_work(&format!(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'a.min.js', 'javascript_typescript', '', 0),
                        (2, 'b.js', 'javascript_typescript', '', 0);
             CREATE TEMP TABLE k AS
                 WITH RECURSIVE k(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < {n})
                 SELECT i FROM k;
             INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len)
                 SELECT i, 1, 'e', 'function', NULL, 1, 1, i * 10, 5 FROM k
                 UNION ALL SELECT {n} + i, 1, 't', 'variable', 'e', 1, 1, i * 10 + 1, 1 FROM k
                 UNION ALL SELECT 2 * {n} + i, 1, 'f' || i, 'function', NULL, 2, 2, i * 10, 5 FROM k
                 UNION ALL SELECT 3 * {n} + 1, 2, 'main', 'function', NULL, 1, 9, 1, 1;
             INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed)
                 SELECT i, 'references', 't', 1, i * 10 + 2, 1, 1 FROM k
                 UNION ALL SELECT 3 * {n} + 1, 'calls', 'f' || i, 2, i, 1, 1 FROM k;"
        ));
        let n = usize::try_from(n).unwrap();
        assert_eq!(candidates(&conn).len(), n * n + n);
        work
    }

    #[test]
    fn homonyms_of_a_minified_file_are_not_tested_against_each_other() {
        let (small, large) = (minified_work(100), minified_work(400));
        assert!(large < small * 7, "{small} -> {large}");
    }

    /// `n` files that import the next one through `@/`.
    fn alias_work(n: i64) -> usize {
        let (conn, work) = refresh_work(&format!(
            "WITH RECURSIVE k(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < {n})
             INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 SELECT i, 'src/m' || i || '.ts', 'javascript_typescript', '', 0 FROM k;
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 SELECT id, id, 'm' || id || '.ts', 'module', 1, 1, 1 FROM files;
             INSERT INTO ts_configs (manifest_path, directory) VALUES ('tsconfig.json', '');
             INSERT INTO ts_paths (manifest_path, position, pattern, target)
                 VALUES ('tsconfig.json', 0, '@/*', 'src/*');
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_kind, module)
                 SELECT id, id, 'imports', 'x', 1, 1, 1, 1, 'module', '@/m' || (id % {n} + 1)
                 FROM files;"
        ));
        let expected: Vec<_> = (1..=n).map(|id| (id, id % n + 1)).collect();
        assert_eq!(candidates(&conn), expected);
        work
    }

    #[test]
    fn an_alias_import_does_not_test_every_file() {
        let (small, large) = (alias_work(100), alias_work(400));
        assert!(large < small * 7, "{small} -> {large}");
    }

    /// PHP files without a namespace all declare the module `\\`: parsing one
    /// again reaches the relations that name what it declares, not every
    /// relation pinned to the module.
    #[test]
    fn a_file_of_a_shared_module_reaches_only_the_names_it_declares() {
        let conn = database();
        conn.execute_batch(
            "WITH RECURSIVE k(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < 50)
             INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 SELECT i, 'f' || i || '.php', 'php', '', 0 FROM k;
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 SELECT id, id, '\\', 'module', 1, 1, 1 FROM files
                 UNION ALL SELECT 100 + id, id, 'f' || id, 'function', 2, 1, 1 FROM files;
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_module)
                 SELECT id, 100 + id, 'calls', 'f' || (id % 50 + 1), 2, 5, 1, 1, '\\' FROM files;",
        )
        .unwrap();
        let first = begin(&conn).unwrap();
        finish(&conn, first).unwrap();
        assert_eq!(candidates(&conn).len(), 50);
        begin(&conn).unwrap();
        conn.execute_batch(
            "DELETE FROM symbols WHERE file_id = 7;
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (207, 7, '\\', 'module', 1, 1, 1), (307, 7, 'f7', 'function', 2, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_module)
                 VALUES (407, 307, 'calls', 'f8', 2, 5, 1, 1, '\\');",
        )
        .unwrap();
        assert!(super::reached(&conn).unwrap());
        let scope: Vec<i64> = conn
            .prepare("SELECT id FROM temp.cand_scope ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(scope, vec![6, 407], "the call to `f7` and the file's own");
    }

    /// Files that share modules, some under an alias, with relations pinned to
    /// them by name, by qualifier and through inheritance: whatever part of a
    /// file a run changes, the table equals the view.
    #[test]
    fn changes_to_shared_modules_keep_the_table_equal_to_the_view() {
        let mut state = 11_u64;
        let mut below = |n: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695);
            usize::try_from(state >> 33).unwrap() % n
        };
        let mut next = 0;
        // A module, sometimes known only by an alias, a class, sometimes with
        // a base, members and functions, and relations pinned to a module.
        let mut contents = |file: usize, below: &mut dyn FnMut(usize) -> usize| {
            next += 100;
            let (module, class) = (["m", "n"][below(2)], ["P", "Q"][below(2)]);
            let named = if below(3) == 0 { "other" } else { module };
            let mut sql = format!(
                "INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len, end_line)
                     VALUES ({next}, {file}, '{named}', 'module', 1, 1, 1, 9),
                            ({next} + 1, {file}, '{class}', 'class', 2, 1, 1, 9);
                 INSERT INTO symbol_aliases (symbol_id, alias) VALUES ({next}, '{module}');"
            );
            if below(2) == 0 {
                sql.push_str(&format!(
                    "INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len, targets_parsed)
                         VALUES ({next} + 1, 'extends', '{}', 2, 1, 1, 1);",
                    ["P", "Q"][below(2)]
                ));
            }
            for i in 2..6 {
                let parent = ["NULL", "'P'", "'Q'"][below(3)];
                let kind = ["function", "method", "variable"][below(3)];
                sql.push_str(&format!(
                    "INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len, end_line)
                         VALUES ({next} + {i}, {file}, '{}', '{kind}', {parent}, {i}, 1, 1, {i});
                     INSERT INTO relations (from_symbol_id, kind, to_name, qualifier, target_module,
                                            line, column, byte_len, targets_parsed)
                         VALUES ({next} + {i}, 'calls', '{}', {}, {}, {i}, 2, 1, 1);",
                    ["a", "b", "c"][below(3)],
                    ["a", "b", "c", "P"][below(4)],
                    ["NULL", "'P'", "'Q'"][below(3)],
                    ["NULL", "'m'", "'n'", "'other'"][below(4)],
                ));
            }
            sql
        };
        let mut stored = 0;
        for _ in 0..25 {
            let conn = database();
            for file in 1..=4 {
                conn.execute_batch(&format!(
                    "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                         VALUES ({file}, 'f{file}.php', 'php', '', 0);{}",
                    contents(file, &mut below)
                ))
                .unwrap();
            }
            let first = begin(&conn).unwrap();
            finish(&conn, first).unwrap();
            for _ in 0..12 {
                let file = 1 + below(4);
                let any = |filter: &str| {
                    format!("(SELECT id FROM symbols WHERE file_id = {file} AND {filter} LIMIT 1)")
                };
                let change = match below(5) {
                    0 => format!(
                        "DELETE FROM symbols WHERE file_id = {file};{}",
                        contents(file, &mut below)
                    ),
                    1 => format!("DELETE FROM symbols WHERE id = {};", any("kind = 'module'")),
                    2 => format!(
                        "DELETE FROM symbols WHERE id = {};",
                        any("kind <> 'module'")
                    ),
                    3 => format!(
                        "DELETE FROM symbol_aliases WHERE symbol_id = {};",
                        any("kind = 'module'")
                    ),
                    _ => format!(
                        "INSERT INTO symbols (file_id, name, kind, line, column, byte_len)
                             VALUES ({file}, '{}', 'module', 1, 1, 1);",
                        ["m", "n"][below(2)]
                    ),
                };
                tracked(&conn, &change);
                stored += candidates(&conn).len();
            }
        }
        assert!(stored > 1000, "the projects produced {stored} candidates");
    }

    /// Functions and variables whose names, lines, columns and ends collide in
    /// every way the grouped scope rules must tell apart, one-line files and
    /// unknown end lines included.
    #[test]
    fn colliding_scopes_keep_the_table_equal_to_the_view() {
        let mut state = 7_u64;
        let mut below = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695);
            (state >> 33) % n
        };
        let mut stored = 0;
        for seed in 0..60 {
            let mut sql = String::from(
                "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                     VALUES (1, 'a.x', 'alpha', '', 0), (2, 'b.x', 'alpha', '', 0);",
            );
            let lines = if seed % 3 == 0 { 1 } else { 5 };
            for id in 1..=24 {
                let kind = [
                    "function", "function", "method", "variable", "variable", "class", "field",
                ][usize::try_from(below(7)).unwrap()];
                let name = ["a", "b", "c"][usize::try_from(below(3)).unwrap()];
                let parent = ["NULL", "'a'", "'b'", "'d'"][usize::try_from(below(4)).unwrap()];
                let line = 1 + below(lines);
                let end = match below(5) {
                    0 => "NULL".to_string(),
                    1 | 2 => line.to_string(),
                    _ => (line + below(lines)).to_string(),
                };
                sql.push_str(&format!(
                    "INSERT INTO symbols (id, file_id, name, kind, parent, line, end_line, column, byte_len)
                         VALUES ({id}, {}, '{name}', '{kind}', {parent}, {line}, {end}, {}, {});
                     INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len, targets_parsed)
                         VALUES ({id}, 'calls', '{}', {}, 1, 1, 1);",
                    1 + below(2),
                    1 + below(4),
                    1 + below(6),
                    ["a", "b", "c"][usize::try_from(below(3)).unwrap()],
                    1 + below(lines + 2),
                ));
            }
            let conn = database();
            conn.execute_batch(&sql).unwrap();
            refresh_all(&conn).unwrap();
            assert_eq!(differences_from_view(&conn).unwrap(), vec![], "seed {seed}");
            stored += candidates(&conn).len();
        }
        assert!(stored > 1000, "the projects produced {stored} candidates");
    }
}
