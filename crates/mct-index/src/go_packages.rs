//! Import paths of Go packages, from the `go.mod` above each file.
//!
//! The parser sees one file, so it can only name an imported package by the
//! last element of its path, which unrelated packages share. With a `go.mod`
//! the index knows each file's import path. The path becomes an alias of the
//! file's package symbol and, as an [`identity`], its `parent`. A relation that
//! names a package by path states the same identity as its `module`. A file
//! under no `go.mod` of the project keeps the parser's own evidence.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use mct_core::{ParsedFile, SymbolAlias, SymbolKind};
use rusqlite::Connection;

use crate::manifests::go::module_path;
use crate::{candidates, Index, Result};

const MANIFEST: &str = "go.mod";

/// Where a directory's packages are.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    /// The path of the module that holds the directory.
    module: String,
    /// The directory's import path.
    path: String,
}

/// The place of `directory` (relative to `root`), by the nearest `go.mod` at
/// or above it inside `root`. A vendored package goes by the path it is
/// imported with.
fn place_of(root: &Path, directory: &Path) -> Option<Place> {
    let (module_directory, module) = directory.ancestors().find_map(|ancestor| {
        let bytes = crate::read_repository_file(&root.join(ancestor).join(MANIFEST)).ok()?;
        Some((ancestor, module_path(&String::from_utf8_lossy(&bytes))?))
    })?;
    let mut path = module.clone();
    for component in directory.strip_prefix(module_directory).ok()?.iter() {
        let name = component.to_str()?;
        if name == "vendor" {
            path.clear();
            continue;
        }
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(name);
    }
    (!path.is_empty()).then_some(Place { module, path })
}

/// An import path as stored in `parent` and `module`. The candidate rules also
/// accept a file whose directories contain the `module`, which for a bare path
/// takes `testdata/src/dep.test/lib` for `dep.test/lib`; no file path contains
/// the tag, so only the equal identity matches.
fn identity(path: &str) -> String {
    format!("go:{path}")
}

/// The identity of a command. Go code cannot import one, and a generator
/// (`//go:build ignore`, `package main`) often shares the directory of a
/// package that code does import. No import path holds a `:`.
fn command_identity(directory_path: &str) -> String {
    identity(&format!("{directory_path}:main"))
}

fn directory_of(relative_path: &str) -> &Path {
    Path::new(relative_path).parent().unwrap_or(Path::new(""))
}

/// The identity of the package a file states. `package app_test` beside
/// `package app` is a package of its own, which the toolchain names
/// `<path>_test`.
fn own_identity(directory_path: &str, package: &str, relative_path: &str) -> String {
    if package.ends_with("_test") && relative_path.ends_with("_test.go") {
        identity(&format!("{directory_path}_test"))
    } else if package == "main" {
        command_identity(directory_path)
    } else {
        identity(directory_path)
    }
}

/// Whether the import path `path` is inside the module `module`.
fn is_within(path: &str, module: &str) -> bool {
    path.strip_prefix(module)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A name that several imports of a file may bind, as the parser states it
/// (`v2=m.test/b/v2 m.test/c/v2`) and, after the [`CLAIM`] tag and the file's
/// module, as `relations.package` stores it. Go binds the name to the import
/// whose `package` clause has it, which only the indexed packages tell:
/// [`settle`] looks after each run.
struct Claim<'c> {
    name: &'c str,
    paths: &'c str,
}

/// Starts a stored claim. No npm package name, which the column holds for
/// JS and TS, contains a `:`.
const CLAIM: &str = "go:";

/// The key of the claimed import paths in `relation_candidates_state`,
/// separated by spaces.
const CLAIMED_PATHS: &str = "go_claimed_paths";

impl<'c> Claim<'c> {
    /// `None` for a single import path, which holds no `=`.
    fn of(stated: &'c str) -> Option<Self> {
        let (name, paths) = stated.split_once('=')?;
        Some(Self { name, paths })
    }

    fn paths(&self) -> impl Iterator<Item = &'c str> {
        self.paths.split(' ')
    }

    /// The claimed paths whose package has the name. An ignored file
    /// (`//go:build ignore`) can give a directory a second name, so when
    /// several have it and only one has no other name, it is that one: Go
    /// lets no other import bind the name beside it.
    fn holders(&self, conn: &Connection) -> Result<Vec<&'c str>> {
        let mut names = conn.prepare_cached(
            "SELECT DISTINCT s.name FROM symbol_aliases a
             JOIN symbols s ON s.id = a.symbol_id AND s.kind = 'module'
             WHERE a.alias = ?1 AND s.parent = ?2",
        )?;
        let mut holders = Vec::new();
        let mut certain = Vec::new();
        for path in self.paths() {
            let found: Vec<String> = names
                .query_map([path, &identity(path)], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if found.iter().any(|name| name == self.name) {
                holders.push(path);
                if found.len() == 1 {
                    certain.push(path);
                }
            }
        }
        Ok(if certain.len() == 1 { certain } else { holders })
    }

    /// The identity a relation states while no package has the name: the
    /// relation states the name too, so it reaches nothing.
    fn unmet(&self) -> String {
        identity(self.paths().next().unwrap_or_default())
    }
}

/// States import paths in `parsed`, the Go file at `relative_path`.
pub(crate) fn qualify(root: &Path, relative_path: &str, parsed: &mut ParsedFile) {
    let place = place_of(root, directory_of(relative_path));
    // The first module symbol is the file's own, the second its package's.
    let package = parsed
        .symbols
        .iter_mut()
        .filter(|s| s.kind == SymbolKind::Module)
        .nth(1);
    let own = match (place, package) {
        (Some(place), Some(package)) => {
            let own = own_identity(&place.path, &package.name, relative_path);
            // An import names the path, whatever the package calls itself.
            parsed.symbol_aliases.push(SymbolAlias {
                symbol: package.id,
                name: place.path.clone(),
            });
            package.parent = Some(own.clone());
            Some((package.name.clone(), own, place))
        }
        _ => None,
    };
    for target in &mut parsed.relation_targets {
        // Only a claim is stored: the column is matched against npm package
        // names.
        let imported = target.package.take();
        let type_package = target.target_module.take();
        let Some((name, identity_here, place)) = &own else {
            continue;
        };
        // The method of an imported type is in that type's package, or, when
        // promoted, in another one of its module. The rule checks one package,
        // so it is stated only for another module's type.
        let stored = |stated: &str| Some(format!("{CLAIM}{} {stated}", place.module));
        if let Some(stated) = type_package {
            if let Some(claim) = Claim::of(&stated) {
                target.package = stored(&stated);
                target.target_module = Some(claim.unmet());
            } else if !is_within(&stated, &place.module) {
                target.target_module = Some(stated);
            }
        }
        if let Some(claim) = imported.as_deref().and_then(Claim::of) {
            target.package = imported.as_deref().and_then(stored);
            target.module = Some(claim.unmet());
        } else if let Some(imported) = imported.as_deref() {
            // The qualifier stays: an import without an alias binds the name
            // the package gives itself, so the package must have that name.
            // Only a command's own external test can import it.
            target.module = Some(if name == "main_test" && imported == place.path {
                command_identity(imported)
            } else {
                identity(imported)
            });
        } else if target.module.is_none() && target.qualifier.as_deref() == Some(name) {
            // A name of this package, not of another that shares its name.
            target.module = Some(identity_here.clone());
        }
    }
}

/// Points each relation with a stored [`Claim`] at the claimed package that
/// has the name. `tracked`: the run is incremental, and recomputes the
/// candidates of the relations it is told changed.
///
/// No index finds the claims, so the paths they name are kept in the state
/// table: a run that touches none of those packages looks at its own
/// relations only, not at the whole table.
pub(crate) fn settle(conn: &Connection, tracked: bool) -> Result<()> {
    let known = candidates::state(conn, CLAIMED_PATHS)?;
    let mut claimed: BTreeSet<String> = known
        .iter()
        .flat_map(|paths| paths.split_whitespace())
        .map(str::to_string)
        .collect();
    let own_only = tracked && known.is_some() && !any_changed(conn, &claimed)?;
    let of_run = if own_only {
        "AND id IN (SELECT id FROM temp.cand_new_rel)"
    } else {
        claimed.clear();
        ""
    };
    let rows: Vec<(i64, String, Option<String>, Option<String>)> = conn
        .prepare_cached(&format!(
            "SELECT id, package, module, target_module FROM relations
             WHERE package >= 'go:' AND package < 'go;' {of_run}",
        ))?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut settled: HashMap<String, (String, Option<String>)> = HashMap::new();
    for (id, stored, module, target_module) in rows {
        if !settled.contains_key(&stored) {
            let Some((own_module, claim)) = stored
                .strip_prefix(CLAIM)
                .and_then(|rest| rest.split_once(' '))
                .and_then(|(module, stated)| Some((module, Claim::of(stated)?)))
            else {
                continue;
            };
            claimed.extend(claim.paths().map(str::to_string));
            let targets = match claim.holders(conn)?[..] {
                [] => (claim.unmet(), Some(claim.unmet())),
                // As in `qualify`: a type's package is stated only when it is
                // in another module.
                [path] => (
                    identity(path),
                    (!is_within(path, own_module)).then(|| path.to_string()),
                ),
                // Nothing tells which: any package of the name may be meant.
                _ => (claim.name.to_string(), None),
            };
            settled.insert(stored.clone(), targets);
        }
        let (for_name, for_type) = &settled[&stored];
        // A name's relation states a module, a method's only its type's.
        let (new_module, new_target) = if module.is_some() {
            (Some(for_name), None)
        } else {
            (None, for_type.as_ref())
        };
        if (new_module, new_target) == (module.as_ref(), target_module.as_ref()) {
            continue;
        }
        conn.prepare_cached("UPDATE relations SET module = ?2, target_module = ?3 WHERE id = ?1")?
            .execute(rusqlite::params![id, new_module, new_target])?;
        if tracked {
            conn.prepare_cached("INSERT INTO temp.cand_new_rel VALUES (?1)")?
                .execute([id])?;
        }
    }
    let claimed: Vec<String> = claimed.into_iter().collect();
    candidates::set_state(conn, CLAIMED_PATHS, &claimed.join(" "))
}

/// Whether the run indexed or removed a file of a package at one of `paths`,
/// which are aliases of the package's symbols.
fn any_changed(conn: &Connection, paths: &BTreeSet<String>) -> Result<bool> {
    if paths.is_empty() {
        return Ok(false);
    }
    let mut changed = conn.prepare_cached("SELECT name FROM temp.cand_names")?;
    let mut rows = changed.query([])?;
    while let Some(row) = rows.next()? {
        if paths.contains(row.get_ref(0)?.as_str().unwrap_or_default()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Forgets the content hash of every indexed Go file whose stored identity
/// is not the one its `go.mod` gives now, so that this run parses it
/// again: the `go.mod` changed, or the index predates import paths.
pub(crate) fn expire_moved(index: &Index) -> Result<()> {
    let rows: Vec<(String, Option<String>, Option<String>)> = index
        .conn
        .prepare_cached(
            "SELECT f.relative_path, s.parent, s.name FROM files f
             JOIN symbols s ON s.file_id = f.id AND s.kind = 'module'
             WHERE f.language = 'go' AND s.id = (
                 SELECT id FROM symbols WHERE file_id = f.id AND kind = 'module'
                 ORDER BY id LIMIT 1 OFFSET 1)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut places: HashMap<&Path, Option<Place>> = HashMap::new();
    let mut moved = false;
    for (relative_path, stored, package) in &rows {
        let directory = directory_of(relative_path);
        let expected = places
            .entry(directory)
            .or_insert_with(|| place_of(&index.root, directory))
            .as_ref()
            .map(|place| {
                let package = package.as_deref().unwrap_or_default();
                own_identity(&place.path, package, relative_path)
            });
        if expected != *stored {
            moved = true;
            index
                .conn
                .prepare_cached("UPDATE files SET content_hash = '' WHERE relative_path = ?1")?
                .execute([relative_path])?;
        }
    }
    if moved {
        // An index from an earlier version: that parser rejected files this
        // one reads.
        index.conn.execute(
            "UPDATE index_issues SET content_hash = NULL
             WHERE issue_kind = 'syntax_error' AND relative_path LIKE '%.go'",
            [],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    // Test code: a panic here means a broken test precondition.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_package_goes_by_its_module_and_directory() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, contents: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        };
        write("a/go.mod", "go 1.26\nmodule\t`m.test/a` // main\n");
        write("a/tools/go.mod", "modules x\nmodule m.test/tools/v2\n");
        write("broken/go.mod", "go 1.26\n");
        for (directory, path) in [
            ("a", Some("m.test/a")),
            ("a/b/c", Some("m.test/a/b/c")),
            ("a/tools/gen", Some("m.test/tools/v2/gen")),
            ("a/vendor/dep.test/lib", Some("dep.test/lib")),
            ("a/vendor", None),
            ("broken/x", None),
            ("", None),
        ] {
            assert_eq!(
                place_of(root.path(), Path::new(directory))
                    .map(|place| place.path)
                    .as_deref(),
                path,
                "{directory}"
            );
        }
    }
}
