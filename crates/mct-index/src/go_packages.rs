//! Import paths of Go packages, from the `go.mod` above each file.
//!
//! The parser sees one file, so it can only name an imported package by the
//! last element of its path, which unrelated packages share. With a `go.mod`
//! the index knows each file's import path. The path becomes an alias of the
//! file's package symbol and, as an [`identity`], its `parent`. A relation that
//! names a package by path states the same identity as its `module`. A file
//! under no `go.mod` of the project keeps the parser's own evidence.

use std::collections::HashMap;
use std::path::Path;

use mct_core::{ParsedFile, SymbolAlias, SymbolKind};

use crate::manifests::go::module_path;
use crate::{Index, Result};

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

/// The import that a name goes to, of the `paths` (separated by spaces) that
/// may bind it. Go lets one import bind a name and the relation states the
/// name too, so whichever is picked, a package that matches both is the right
/// one. `None` when several are in `module`: the picked one may be another.
fn picked<'p>(paths: &'p str, module: &str) -> Option<&'p str> {
    let mut within = paths.split(' ').filter(|path| is_within(path, module));
    match (within.next(), within.next()) {
        (Some(_), Some(_)) => None,
        (Some(path), None) => Some(path),
        _ => paths.split(' ').next(),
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
        // Not stored: the column is matched against npm package names.
        let imported = target.package.take();
        let type_package = target.target_module.take();
        let Some((name, identity_here, place)) = &own else {
            continue;
        };
        // The method of an imported type is in that type's package, or, when
        // promoted, in another one of its module. The rule checks one package,
        // so it is stated only for another module's type.
        target.target_module = type_package
            .as_deref()
            .and_then(|paths| picked(paths, &place.module))
            .filter(|path| !is_within(path, &place.module))
            .map(str::to_string);
        let imported = imported
            .as_deref()
            .and_then(|paths| picked(paths, &place.module));
        if let Some(imported) = imported {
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
