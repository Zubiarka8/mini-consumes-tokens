//! Module-level dependency graph built from resolved `Imports` relations.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use mct_core::MAX_QUERY_DEPTH;
use rusqlite::params;

use crate::{Index, Result};

/// One directed edge: file `from` imports file `to`, first reached at `depth` hops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyEdge {
    pub from: String,
    pub to: String,
    pub depth: u32,
}

/// Transitive dependencies of `root` up to the requested depth.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependencyGraph {
    /// Repository-relative path (forward slashes) the walk started from.
    pub root: String,
    /// Every reached module path, `root` first, then by depth, then by path.
    pub nodes: Vec<String>,
    pub edges: Vec<DependencyEdge>,
    /// Import names that matched no indexed module (third-party / stdlib).
    pub external: Vec<String>,
    /// The `limit` cut the walk short.
    pub truncated: bool,
}

/// Where one `imports` relation of a file points.
enum ImportTarget {
    /// Resolved to a definition in this indexed file.
    File(String),
    /// Resolved to a package of several files, all in this directory.
    Package(String, Vec<String>),
    /// Named something outside the index (proven external or unresolved).
    External(String),
    /// Several candidates remain: no edge, no external entry.
    Ambiguous,
    /// The path as written of a local import whose other relation, at the
    /// same spot, names the file (`./app.js` beside the `app` module): not
    /// external, and its edge comes from that relation.
    Restated,
}

impl Index {
    /// Every uniquely resolved, direct file-to-file import in one query.
    /// Multiple symbol-level import relations between the same pair of files
    /// collapse to one edge; ambiguous and external imports are omitted.
    pub fn direct_file_imports(&self) -> Result<Vec<DependencyEdge>> {
        self.direct_file_imports_with_cost().map(|(edges, _)| edges)
    }

    /// [`Self::direct_file_imports`] and the SQLite virtual-machine steps the
    /// query took: a deterministic work measure for regression tests.
    fn direct_file_imports_with_cost(&self) -> Result<(Vec<DependencyEdge>, i32)> {
        // A relation is an edge when all its candidates lie in one file. The
        // `LIMIT 2` stops at the second distinct file, so a name declared in
        // many files (`mod tests;`, `__init__`) costs a few candidates instead
        // of all of them; grouping every candidate made this quadratic.
        // Relations with the same candidates share a set, so each set is looked
        // up once however many files import it (a header, mostly), for both the
        // "one file?" test and the target. An import without one has no target.
        let mut imports = self.conn.prepare_cached(
            "SELECT c.set_id, source.relative_path
               FROM relations r
               JOIN relation_candidate_sets c ON c.relation_id = r.id
               JOIN symbols caller ON caller.id = r.from_symbol_id
               JOIN files source ON source.id = caller.file_id
              WHERE r.kind = 'imports'
                AND r.external = 0
                AND r.member = 0",
        )?;
        let mut targets = self.conn.prepare_cached(
            "SELECT DISTINCT target.relative_path
               FROM candidate_set_members c
               JOIN symbols target_symbol ON target_symbol.id = c.symbol_id
               JOIN files target ON target.id = target_symbol.file_id
              WHERE c.set_id = ?1
              LIMIT 2",
        )?;
        // Cached statements keep their counters between runs.
        imports.reset_status(rusqlite::StatementStatus::VmStep);
        targets.reset_status(rusqlite::StatementStatus::VmStep);
        let mut unique = BTreeSet::new();
        {
            // The single file each set's candidates lie in, if there is one.
            let mut target_of: HashMap<i64, Option<String>> = HashMap::new();
            let rows = imports.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get(1)?)))?;
            for row in rows {
                let (set, from): (i64, String) = row?;
                let to = match target_of.entry(set) {
                    Entry::Occupied(known) => known.into_mut(),
                    Entry::Vacant(new) => {
                        let mut found = targets
                            .query_map([set], |row| row.get::<_, String>(0))?
                            .collect::<std::result::Result<Vec<_>, _>>()?;
                        let only = if found.len() == 1 { found.pop() } else { None };
                        new.insert(only)
                    }
                };
                if let Some(to) = to.as_ref().filter(|to| **to != from) {
                    unique.insert((from, to.clone()));
                }
            }
        }
        let steps = imports.get_status(rusqlite::StatementStatus::VmStep)
            + targets.get_status(rusqlite::StatementStatus::VmStep);
        let edges = unique
            .into_iter()
            .map(|(from, to)| DependencyEdge { from, to, depth: 1 })
            .collect();
        Ok((edges, steps))
    }

    /// Direct and transitive dependencies of the module at `module` (a file
    /// path, or a directory prefix treated as one module), up to `depth` hops.
    ///
    /// A module is an indexed file; a directory prefix is the union of its
    /// files, reported under the prefix itself. A Go package of several files
    /// that its import path identifies is reached as its directory. Only resolved `imports`
    /// relations produce edges; imports into the module itself are dropped,
    /// back-edges to already-visited modules are kept. An unknown module
    /// yields an empty graph that still names the root.
    pub fn dependency_graph(
        &self,
        module: &str,
        depth: u32,
        limit: usize,
    ) -> Result<DependencyGraph> {
        Ok(self.walk_dependency_graph(module, depth, limit)?.0)
    }

    /// The walk behind [`Index::dependency_graph`], which also returns, for
    /// each external import name, the files that import it.
    pub(crate) fn walk_dependency_graph(
        &self,
        module: &str,
        depth: u32,
        limit: usize,
    ) -> Result<(DependencyGraph, BTreeMap<String, BTreeSet<String>>)> {
        let root = module.trim().replace('\\', "/");
        let root = root.trim_end_matches('/').to_string();
        let mut graph = DependencyGraph {
            root: root.clone(),
            ..DependencyGraph::default()
        };
        let root_files = self.module_files(&root)?;
        if root_files.is_empty() {
            return Ok((graph, BTreeMap::new()));
        }
        let depth = depth.clamp(1, MAX_QUERY_DEPTH);
        let limit = limit.max(1);
        let root_set: BTreeSet<&str> = root_files.iter().map(String::as_str).collect();
        let node_of = |path: &str| -> String {
            if root_set.contains(path) {
                root.clone()
            } else {
                path.to_string()
            }
        };

        let mut visited: BTreeMap<String, u32> = BTreeMap::new();
        visited.insert(root.clone(), 0);
        graph.nodes.push(root.clone());
        let mut external: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut frontier = vec![root.clone()];
        // The files of each reached node that is a package's directory.
        let mut packages: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for hop in 1..=depth {
            let mut next = Vec::new();
            for node in &frontier {
                let files = if *node == root {
                    root_files.clone()
                } else {
                    packages
                        .get(node)
                        .cloned()
                        .unwrap_or_else(|| vec![node.clone()])
                };
                let mut targets = BTreeSet::new();
                for file in &files {
                    for target in self.import_targets(file)? {
                        match target {
                            ImportTarget::File(path) => {
                                let to = node_of(&path);
                                if to != *node {
                                    targets.insert(to);
                                }
                            }
                            ImportTarget::Package(directory, files) => {
                                let to = if files.iter().any(|f| root_set.contains(f.as_str())) {
                                    root.clone()
                                } else {
                                    directory
                                };
                                if to != *node {
                                    packages.entry(to.clone()).or_insert(files);
                                    targets.insert(to);
                                }
                            }
                            ImportTarget::External(name) => {
                                external.entry(name).or_default().insert(file.clone());
                            }
                            ImportTarget::Ambiguous | ImportTarget::Restated => {}
                        }
                    }
                }
                for to in targets {
                    if !visited.contains_key(&to) {
                        if graph.nodes.len() >= limit {
                            graph.truncated = true;
                            continue;
                        }
                        visited.insert(to.clone(), hop);
                        graph.nodes.push(to.clone());
                        next.push(to.clone());
                    }
                    graph.edges.push(DependencyEdge {
                        from: node.clone(),
                        to,
                        depth: hop,
                    });
                }
            }
            if next.is_empty() {
                break;
            }
            next.sort();
            frontier = next;
        }

        // Nodes: root, then depth, then path (discovery order within a level
        // follows the sorted frontier, not the path, so sort explicitly).
        graph.nodes.sort_by(|a, b| {
            let key = |n: &String| (*n != root, visited.get(n).copied().unwrap_or(0), n.clone());
            key(a).cmp(&key(b))
        });
        graph
            .edges
            .sort_by(|a, b| (a.depth, &a.from, &a.to).cmp(&(b.depth, &b.from, &b.to)));
        graph.external = external.keys().cloned().collect();
        Ok((graph, external))
    }

    /// Indexed files making up the module `path`: the file itself, or every
    /// file under it when it is a directory prefix. Sorted.
    fn module_files(&self, path: &str) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT relative_path FROM files WHERE relative_path = ?1")?;
        let exact: Vec<String> = stmt
            .query_map(params![path], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !exact.is_empty() || path.is_empty() {
            return Ok(exact);
        }
        // Prefix match without LIKE so `%`/`_` in a path stay literal.
        let mut stmt = self.conn.prepare_cached(
            "SELECT relative_path FROM files
             WHERE substr(relative_path, 1, length(?1) + 1) = ?1 || '/'
             ORDER BY relative_path",
        )?;
        let rows = stmt
            .query_map(params![path], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Every `imports` relation made by a symbol of `file`, classified.
    fn import_targets(&self, file: &str) -> Result<Vec<ImportTarget>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT r.to_name, r.external, r.member,
                    (SELECT COUNT(DISTINCT s.file_id) FROM relation_candidates c
                       JOIN symbols s ON s.id = c.symbol_id
                      WHERE c.relation_id = r.id),
                    (SELECT COUNT(*) FROM relation_candidates c WHERE c.relation_id = r.id),
                    (SELECT sf.relative_path FROM relation_candidates c
                       JOIN symbols s ON s.id = c.symbol_id
                       JOIN files sf ON sf.id = s.file_id
                      WHERE c.relation_id = r.id
                      ORDER BY sf.relative_path LIMIT 1),
                    EXISTS (SELECT 1 FROM relations other
                             WHERE other.from_symbol_id = r.from_symbol_id
                               AND other.id <> r.id
                               AND other.kind = 'imports'
                               AND other.line = r.line
                               AND other.column = r.column
                               AND EXISTS (SELECT 1 FROM relation_candidates c
                                            WHERE c.relation_id = other.id)),
                    r.target_kind IS 'module' AND r.module IS NOT NULL
                        AND NOT EXISTS (SELECT 1 FROM relation_candidates c
                                          JOIN symbols s ON s.id = c.symbol_id
                                         WHERE c.relation_id = r.id
                                           AND s.parent IS NOT r.module),
                    r.id
             FROM relations r
             JOIN symbols caller ON caller.id = r.from_symbol_id
             JOIN files f ON f.id = caller.file_id
             WHERE f.relative_path = ?1 AND r.kind = 'imports'
             ORDER BY r.id",
        )?;
        let mut package_files = self.conn.prepare_cached(
            "SELECT DISTINCT f.relative_path FROM relation_candidates c
             JOIN symbols s ON s.id = c.symbol_id
             JOIN files f ON f.id = s.file_id
             WHERE c.relation_id = ?1 ORDER BY f.relative_path",
        )?;
        let rows = stmt
            .query_map(params![file], |row| {
                let name: String = row.get(0)?;
                let external: bool = row.get(1)?;
                let member: bool = row.get(2)?;
                let files: i64 = row.get(3)?;
                let count: i64 = row.get(4)?;
                let path: Option<String> = row.get(5)?;
                let restated: bool = row.get(6)?;
                // Every candidate is the package the import path names.
                let exact_package: bool = row.get(7)?;
                if !external && !member && files > 1 && exact_package {
                    let files: Vec<String> = package_files
                        .query_map([row.get::<_, i64>(8)?], |row| row.get(0))?
                        .collect::<rusqlite::Result<_>>()?;
                    if let Some(directory) = common_directory(&files) {
                        return Ok(ImportTarget::Package(directory, files));
                    }
                }
                // Several candidates inside one file (a class and its module
                // symbol, a Go package of one file) still denote that file.
                Ok(match (external, count, path) {
                    (false, 0, _) if restated => ImportTarget::Restated,
                    (true, _, _) | (false, 0, _) => ImportTarget::External(name),
                    (false, _, Some(path)) if !member && files == 1 => ImportTarget::File(path),
                    _ => ImportTarget::Ambiguous,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
}

/// The directory all of `files` are in (`.` for the project root).
fn common_directory(files: &[String]) -> Option<String> {
    let directory = |path: &str| path.rsplit_once('/').map_or(".", |(dir, _)| dir).to_owned();
    let first = directory(files.first()?);
    files.iter().all(|f| directory(f) == first).then_some(first)
}

#[cfg(test)]
mod tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use rusqlite::params;

    use super::DependencyEdge;
    use crate::{ExcludeSet, Index};

    /// `dirs` directories `dK/`, each with `mod.x` importing `shared` (defined
    /// in every directory's `shared.x`, so ambiguous) and `own_K` (defined
    /// only in its own `own.x`, so one resolved edge per directory).
    fn fan_out(dirs: usize) -> Index {
        let index = Index::open_in_memory(&std::env::temp_dir(), ExcludeSet::default()).unwrap();
        let conn = &index.conn;
        let add_symbol = |path: &str, name: &str| -> i64 {
            conn.execute(
                "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
                 VALUES (?1, 'alpha', '', 0)",
                params![path],
            )
            .unwrap();
            let file = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO symbols (file_id, name, kind, line, column, byte_len)
                 VALUES (?1, ?2, 'function', 1, 1, 1)",
                params![file, name],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        for k in 0..dirs {
            add_symbol(&format!("d{k}/shared.x"), "shared");
            add_symbol(&format!("d{k}/own.x"), &format!("own_{k}"));
            let importer = add_symbol(&format!("d{k}/mod.x"), "importer");
            for target in ["shared".to_string(), format!("own_{k}")] {
                conn.execute(
                    "INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len, targets_parsed)
                     VALUES (?1, 'imports', ?2, 1, 1, 1, 1)",
                    params![importer, target],
                )
                .unwrap();
            }
        }
        index.refresh_relation_candidates().unwrap();
        index
    }

    /// The single query `direct_file_imports` ran before it looked each
    /// relation's candidates up once: the reference its edges must equal.
    fn reference_edges(index: &Index) -> Vec<(String, String)> {
        let mut stmt = index
            .conn
            .prepare(
                "SELECT source.relative_path,
                        (SELECT target.relative_path
                           FROM relation_candidates c
                           JOIN symbols target_symbol ON target_symbol.id = c.symbol_id
                           JOIN files target ON target.id = target_symbol.file_id
                          WHERE c.relation_id = r.id
                          LIMIT 1)
                   FROM relations r
                   JOIN symbols caller ON caller.id = r.from_symbol_id
                   JOIN files source ON source.id = caller.file_id
                  WHERE r.kind = 'imports'
                    AND r.external = 0
                    AND r.member = 0
                    AND (SELECT COUNT(*)
                           FROM (SELECT DISTINCT target_symbol.file_id
                                   FROM relation_candidates c
                                   JOIN symbols target_symbol ON target_symbol.id = c.symbol_id
                                  WHERE c.relation_id = r.id
                                  LIMIT 2)) = 1",
            )
            .unwrap();
        let mut edges: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .filter(|(from, to)| from != to)
            .collect();
        edges.sort();
        edges.dedup();
        edges
    }

    #[test]
    fn the_single_lookup_per_import_gives_the_edges_of_the_reference_query() {
        let index = fan_out(6);
        let conn = &index.conn;
        // An importer file for each way an import can fail to make an edge or
        // make a special one: external, a member access, no target, a target
        // in its own file, a target in a second file of the same name.
        let add = |path: &str, name: &str| -> i64 {
            conn.execute(
                "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
                 VALUES (?1, 'alpha', '', 0)",
                params![path],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO symbols (file_id, name, kind, line, column, byte_len)
                 VALUES (?1, ?2, 'function', 1, 1, 1)",
                params![conn.last_insert_rowid(), name],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let importer = add("x/importer.x", "importer_x");
        add("x/target.x", "target_x");
        add("x/twin_a.x", "twin_x");
        add("x/twin_b.x", "twin_x");
        for (to_name, external, member) in [
            ("target_x", 0, 0),
            ("target_x", 1, 0),
            ("target_x", 0, 1),
            ("missing_x", 0, 0),
            ("importer_x", 0, 0),
            ("twin_x", 0, 0),
        ] {
            conn.execute(
                "INSERT INTO relations (from_symbol_id, kind, to_name, external, member,
                                        line, column, byte_len, targets_parsed)
                 VALUES (?1, 'imports', ?2, ?3, ?4, 1, 1, 1, 1)",
                params![importer, to_name, external, member],
            )
            .unwrap();
        }
        index.refresh_relation_candidates().unwrap();
        let want = reference_edges(&index);
        assert!(want.contains(&("x/importer.x".into(), "x/target.x".into())));
        assert!(want.len() > 6, "{want:?}");
        let got: Vec<(String, String)> = index
            .direct_file_imports()
            .unwrap()
            .into_iter()
            .map(|e| (e.from, e.to))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn ambiguous_imports_do_not_make_file_imports_quadratic() {
        let dirs = 200;
        let (edges, steps) = fan_out(dirs).direct_file_imports_with_cost().unwrap();
        let mut expected: Vec<DependencyEdge> = (0..dirs)
            .map(|k| DependencyEdge {
                from: format!("d{k}/mod.x"),
                to: format!("d{k}/own.x"),
                depth: 1,
            })
            .collect();
        expected.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
        assert_eq!(edges, expected);
        // Evaluating every candidate of the ambiguous `shared` took 2,430,454
        // steps here; stopping at the second file takes about 266,000. The
        // bound leaves room for SQLite upgrades and fails on the quadratic plan.
        assert!(
            steps <= 600_000,
            "direct_file_imports took {steps} SQLite VM steps for {dirs} directories"
        );
    }

    #[test]
    fn an_alias_import_checks_each_same_named_module_once() {
        let others = 300;
        let index = Index::open_in_memory(&std::env::temp_dir(), ExcludeSet::default()).unwrap();
        let conn = &index.conn;
        conn.execute_batch(
            "INSERT INTO ts_configs (manifest_path, directory) VALUES ('tsconfig.json', '');
             INSERT INTO ts_paths (manifest_path, position, pattern, target)
             VALUES ('tsconfig.json', 0, '@/*', 'src/*');",
        )
        .unwrap();
        let add_module = |path: &str, name: &str| -> i64 {
            conn.execute(
                "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
                 VALUES (?1, 'javascript_typescript', '', 0)",
                params![path],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO symbols (file_id, name, kind, line, column, byte_len)
                 VALUES (?1, ?2, 'module', 1, 1, 1)",
                params![conn.last_insert_rowid(), name],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let importer = add_module("app.ts", "app");
        add_module("src/lib/source.ts", "source");
        for k in 0..others {
            add_module(&format!("other/k{k}/source.ts"), "source");
        }
        conn.execute(
            "INSERT INTO relations (from_symbol_id, kind, to_name, module, target_kind,
                                    line, column, byte_len, targets_parsed)
             VALUES (?1, 'imports', 'source', '@/lib/source', 'module', 1, 1, 1, 1)",
            params![importer],
        )
        .unwrap();

        index.refresh_relation_candidates().unwrap();
        let (edges, steps) = index.direct_file_imports_with_cost().unwrap();
        assert_eq!(
            edges,
            vec![DependencyEdge {
                from: "app.ts".into(),
                to: "src/lib/source.ts".into(),
                depth: 1,
            }]
        );
        // Listing every alias target again for each same-named module took
        // 9,788,626 steps here; checking the one candidate takes about
        // 162,000. The bound leaves room for SQLite upgrades.
        assert!(
            steps <= 1_000_000,
            "alias import took {steps} SQLite VM steps for {others} same-named modules"
        );
    }

    #[test]
    fn a_module_import_finds_a_selective_candidate_parent_by_name_and_file() {
        let (files, fillers) = (40, 300);
        let index = Index::open_in_memory(&std::env::temp_dir(), ExcludeSet::default()).unwrap();
        let conn = &index.conn;
        let add_file = |path: &str| -> i64 {
            conn.execute(
                "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
                 VALUES (?1, 'alpha', '', 0)",
                params![path],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let add_symbol = |file: i64, name: &str, parent: Option<&str>| -> i64 {
            conn.execute(
                "INSERT INTO symbols (file_id, name, kind, parent, line, column, byte_len)
                 VALUES (?1, ?2, 'function', ?3, 1, 1, 1)",
                params![file, name, parent],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let importer = add_symbol(add_file("app.x"), "app", None);
        add_symbol(add_file("m/run.x"), "run", None);
        // Large files outside module `m`, each declaring a `run` method of a
        // type `T` whose own parent is not `m`.
        for k in 0..files {
            let file = add_file(&format!("other/k{k}.x"));
            add_symbol(file, "T", Some("x"));
            add_symbol(file, "run", Some("T"));
            for f in 0..fillers {
                add_symbol(file, &format!("filler_{f}"), None);
            }
        }
        conn.execute(
            "INSERT INTO relations (from_symbol_id, kind, to_name, module, line, column, byte_len, targets_parsed)
             VALUES (?1, 'imports', 'run', 'm', 1, 1, 1, 1)",
            params![importer],
        )
        .unwrap();

        index.refresh_relation_candidates().unwrap();
        let (edges, steps) = index.direct_file_imports_with_cost().unwrap();
        assert_eq!(
            edges,
            vec![DependencyEdge {
                from: "app.x".into(),
                to: "m/run.x".into(),
                depth: 1,
            }]
        );
        // Scanning every symbol of each candidate's file for the parent type
        // took 77,506 steps here (schema 38) and by name alone 14,627 (schema
        // 39); by name and file it takes about 5,200. The bound leaves room
        // for SQLite upgrades and fails on both.
        assert!(
            steps <= 10_500,
            "module import took {steps} SQLite VM steps for {files} files of {fillers} symbols"
        );
    }

    #[test]
    fn a_module_import_finds_a_common_candidate_parent_by_name_and_file() {
        let files = 300;
        let index = Index::open_in_memory(&std::env::temp_dir(), ExcludeSet::default()).unwrap();
        let conn = &index.conn;
        let add_file = |path: &str| -> i64 {
            conn.execute(
                "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
                 VALUES (?1, 'alpha', '', 0)",
                params![path],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let add_symbol = |file: i64, name: &str, parent: Option<&str>| -> i64 {
            conn.execute(
                "INSERT INTO symbols (file_id, name, kind, parent, line, column, byte_len)
                 VALUES (?1, ?2, 'function', ?3, 1, 1, 1)",
                params![file, name, parent],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let importer = add_symbol(add_file("app.x"), "app", None);
        add_symbol(add_file("m/run.x"), "run", None);
        // Small files outside module `m` that all declare a type `T` with a
        // `run` method: the parent name is common, each file is tiny.
        for k in 0..files {
            let file = add_file(&format!("other/k{k}.x"));
            add_symbol(file, "T", Some("x"));
            add_symbol(file, "run", Some("T"));
        }
        conn.execute(
            "INSERT INTO relations (from_symbol_id, kind, to_name, module, line, column, byte_len, targets_parsed)
             VALUES (?1, 'imports', 'run', 'm', 1, 1, 1, 1)",
            params![importer],
        )
        .unwrap();

        index.refresh_relation_candidates().unwrap();
        let (edges, steps) = index.direct_file_imports_with_cost().unwrap();
        assert_eq!(
            edges,
            vec![DependencyEdge {
                from: "app.x".into(),
                to: "m/run.x".into(),
                depth: 1,
            }]
        );
        // Looking the parent up by name alone (schema 39) took 572,587 steps
        // here; by name and file it takes about 34,100. The bound leaves room
        // for SQLite upgrades and fails on the name-only plan.
        assert!(
            steps <= 70_000,
            "module import took {steps} SQLite VM steps for {files} files sharing a parent name"
        );
    }
}
