//! Keeps the stored `relation_candidates` table equal to what the
//! `relation_candidates_view` of migration 42 would return (ADR-056).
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
//!   name in one of those columns.
//! * the inheritance chain of `r.qualifier`: an `extends`/`implements`
//!   relation that changed, or a symbol that defines a type, reaches the
//!   relations whose qualifier inherits from it, up to the view's depth.
//!   A change to what some type inherits also reaches the symbols declared in
//!   it (the view's `sr` test).
//! * paths: a file added or removed can be `r.target_path` or a Svelte config;
//!   a module symbol in the run reaches the `@/` and `#` imports, which
//!   resolve through files by path.
//! * a file's language or role changing in place.
//! * the config tables in [`CONFIG_TABLES`]: their digest is stored, and a
//!   different one rebuilds everything.
//!
//! Rules of the view that look at other symbols of the same file (shadowed
//! modules, local scopes, parent types) are covered because a changed file
//! replaces all its symbols, so every one of its names is in the run.

use rusqlite::{Connection, OptionalExtension};

use crate::schema::STORE_CANDIDATES_SQL;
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
    DROP TABLE IF EXISTS temp.cand_new_rel;
    DROP TABLE IF EXISTS temp.cand_inh;
    DROP TABLE IF EXISTS temp.cand_paths;
    DROP TABLE IF EXISTS temp.cand_files;
    DROP TABLE IF EXISTS temp.cand_flags;
    CREATE TEMP TABLE cand_names (name TEXT);
    CREATE TEMP TABLE cand_new_rel (id INTEGER);
    CREATE TEMP TABLE cand_inh (from_name TEXT, to_name TEXT);
    CREATE TEMP TABLE cand_paths (path TEXT);
    CREATE TEMP TABLE cand_files (id INTEGER);
    CREATE TEMP TABLE cand_flags (flag TEXT);
    CREATE TEMP TRIGGER cand_symbol_added AFTER INSERT ON main.symbols
    BEGIN
        INSERT INTO cand_names VALUES (NEW.name);
        INSERT INTO cand_flags SELECT 'module' WHERE NEW.kind = 'module';
    END;
    CREATE TEMP TRIGGER cand_symbol_removed AFTER DELETE ON main.symbols
    BEGIN
        INSERT INTO cand_names VALUES (OLD.name);
        INSERT INTO cand_flags SELECT 'module' WHERE OLD.kind = 'module';
    END;
    CREATE TEMP TRIGGER cand_alias_added AFTER INSERT ON main.symbol_aliases
    BEGIN
        INSERT INTO cand_names VALUES (NEW.alias);
    END;
    CREATE TEMP TRIGGER cand_alias_removed AFTER DELETE ON main.symbol_aliases
    BEGIN
        INSERT INTO cand_names VALUES (OLD.alias);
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
    DROP TABLE IF EXISTS temp.cand_new_rel;
    DROP TABLE IF EXISTS temp.cand_inh;
    DROP TABLE IF EXISTS temp.cand_paths;
    DROP TABLE IF EXISTS temp.cand_files;
    DROP TABLE IF EXISTS temp.cand_flags;
    DROP TABLE IF EXISTS temp.cand_scope;
    DROP TABLE IF EXISTS temp.cand_desc;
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
/// table only). Empty when they are equal. Evaluates the view, so it is slow
/// on a large index: for tests.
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
    ] {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, side)))?;
        for row in rows {
            out.push(row?);
        }
    }
    Ok(out)
}

fn state(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM relation_candidates_state WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?)
}

fn set_state(conn: &Connection, key: &str, value: &str) -> Result<()> {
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
         -- Symbols of a file whose language or role changed in place.
         INSERT INTO cand_names SELECT name FROM main.symbols
             WHERE file_id IN (SELECT id FROM cand_files);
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
             DROP TABLE temp.cand_edges;",
        )?;
        terms.push("to_name IN (SELECT name FROM temp.cand_names)");
        terms.push("target_module IN (SELECT name FROM temp.cand_names)");
        terms.push("qualifier IN (SELECT name FROM temp.cand_desc)");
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
             DELETE FROM main.relation_candidates;
             -- Rebuilt in key order after the fill: inserting millions of rows
             -- into it one by one is most of the fill's time.
             DROP INDEX IF EXISTS main.idx_relation_candidates_symbol;",
        )?;
    } else {
        conn.execute_batch(
            "DELETE FROM main.relation_candidates
             WHERE relation_id IN (SELECT id FROM temp.cand_scope);",
        )?;
    }
    // The view re-derives, for every candidate, two things that depend on the
    // relation alone: which symbols share the name (the planner finds them by
    // scanning every homonym) and the qualifier's inheritance chain (a
    // recursive query). Both are computed once here.
    conn.execute_batch(
        "DROP TABLE IF EXISTS temp.cs;
         DROP TABLE IF EXISTS temp.qa;
         DROP TABLE IF EXISTS temp.cand_combos;
         DROP TABLE IF EXISTS temp.cand_inh_edges;
         DROP TABLE IF EXISTS temp.cand_anc;
         DROP TABLE IF EXISTS temp.cand_own;
         CREATE TEMP TABLE cs AS
             SELECT id, name, parent FROM main.symbols
             WHERE name IN (SELECT to_name FROM main.relations
                            WHERE id IN (SELECT id FROM temp.cand_scope));
         CREATE INDEX temp.cs_name_parent ON cs(name, parent);
         CREATE TEMP TABLE cand_combos AS
             SELECT DISTINCT r.qualifier AS q, r.to_name AS n,
                             COALESCE(r.target_language, cf.language) AS lang
             FROM main.relations r
             JOIN main.symbols c ON c.id = r.from_symbol_id
             JOIN main.files cf ON cf.id = c.file_id
             WHERE r.qualifier IS NOT NULL AND r.targets_parsed = 1
               AND r.id IN (SELECT id FROM temp.cand_scope);
         CREATE TEMP TABLE cand_inh_edges AS
             SELECT DISTINCT t.name AS from_name, tf.language AS lang, ir.to_name AS to_name
             FROM main.relations ir
             JOIN main.symbols t ON t.id = ir.from_symbol_id
             JOIN main.files tf ON tf.id = t.file_id
             WHERE ir.kind IN ('extends', 'implements');
         CREATE INDEX temp.cand_inh_edges_from ON cand_inh_edges(from_name, lang);
         CREATE TEMP TABLE cand_anc AS
             WITH RECURSIVE anc(q, lang, name, depth) AS (
                 SELECT DISTINCT q, lang, q, 0 FROM cand_combos
                 UNION
                 SELECT a.q, a.lang, e.to_name, a.depth + 1
                 FROM anc a JOIN cand_inh_edges e ON e.from_name = a.name AND e.lang = a.lang
                 WHERE a.depth < 8)
             SELECT q, lang, name, depth FROM anc;
         CREATE INDEX temp.cand_anc_q ON cand_anc(q, lang, depth);
         CREATE TEMP TABLE cand_own AS
             SELECT DISTINCT own.name AS name, own.parent AS parent, ownf.language AS lang
             FROM main.symbols own JOIN main.files ownf ON ownf.id = own.file_id
             WHERE own.parent IS NOT NULL;
         CREATE INDEX temp.cand_own_key ON cand_own(name, parent, lang);
         CREATE TEMP TABLE qa AS
             SELECT DISTINCT c.q, c.n, c.lang, a.name
             FROM cand_combos c
             JOIN cand_anc a ON a.q = c.q AND a.lang = c.lang AND a.depth > 0
             WHERE NOT EXISTS (
                 SELECT 1 FROM cand_anc b
                 JOIN cand_own o ON o.name = c.n AND o.parent = b.name AND o.lang = c.lang
                 WHERE b.q = c.q AND b.lang = c.lang AND b.depth < a.depth);
         CREATE INDEX temp.qa_key ON qa(q, n, lang);",
    )?;
    conn.execute_batch(STORE_CANDIDATES_SQL)?;
    if all {
        conn.execute_batch(
            "CREATE INDEX main.idx_relation_candidates_symbol ON relation_candidates(symbol_id);",
        )?;
    }
    conn.execute_batch(
        "DROP TABLE temp.cs; DROP TABLE temp.qa; DROP TABLE temp.cand_combos;
         DROP TABLE temp.cand_inh_edges; DROP TABLE temp.cand_anc; DROP TABLE temp.cand_own;
         DROP TABLE IF EXISTS temp.cand_desc; DROP TABLE temp.cand_scope;",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use rusqlite::Connection;

    use super::{begin, differences_from_view, finish, Run};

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
}
