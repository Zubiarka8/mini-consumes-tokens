//! Import paths of Go packages, from the `go.mod` above each file.
//!
//! The parser sees one file, so it can only name an imported package by the
//! last element of its path, which unrelated packages share. With a `go.mod`
//! the index knows each file's import path: it becomes the `parent` of the
//! file's package symbol and an alias of it, and a relation that names a package by path states
//! that path as its `module`, which the candidate rules match exactly. A file
//! under no `go.mod` of the project keeps the parser's own evidence.

use std::collections::HashMap;
use std::path::Path;

use mct_core::{ParsedFile, SymbolAlias, SymbolKind};

use crate::manifests::go::module_path;
use crate::{Index, Result};

const MANIFEST: &str = "go.mod";

/// The import path of the package in `directory` (relative to `root`), by
/// the nearest `go.mod` at or above it inside `root`. A vendored package
/// goes by the path it is imported with.
fn package_path(root: &Path, directory: &Path) -> Option<String> {
    let (module_directory, module) = directory.ancestors().find_map(|ancestor| {
        let bytes = crate::read_repository_file(&root.join(ancestor).join(MANIFEST)).ok()?;
        Some((ancestor, module_path(&String::from_utf8_lossy(&bytes))?))
    })?;
    let mut path = module;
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
    (!path.is_empty()).then_some(path)
}

fn directory_of(relative_path: &str) -> &Path {
    Path::new(relative_path).parent().unwrap_or(Path::new(""))
}

/// `package app_test` beside `package app` is a package of its own, which
/// the toolchain names `<path>_test`.
fn own_path(directory_path: &str, package: &str, relative_path: &str) -> String {
    if package.ends_with("_test") && relative_path.ends_with("_test.go") {
        format!("{directory_path}_test")
    } else {
        directory_path.to_string()
    }
}

/// States import paths in `parsed`, the Go file at `relative_path`.
pub(crate) fn qualify(root: &Path, relative_path: &str, parsed: &mut ParsedFile) {
    let directory_path = package_path(root, directory_of(relative_path));
    // The first module symbol is the file's own, the second its package's.
    let package = parsed
        .symbols
        .iter_mut()
        .filter(|s| s.kind == SymbolKind::Module)
        .nth(1);
    let own = match (directory_path, package) {
        (Some(directory_path), Some(package)) => {
            let path = own_path(&directory_path, &package.name, relative_path);
            package.parent = Some(path.clone());
            // An import names the path, whatever the package calls itself.
            parsed.symbol_aliases.push(SymbolAlias {
                symbol: package.id,
                name: path.clone(),
            });
            Some((package.name.clone(), path))
        }
        _ => None,
    };
    for target in &mut parsed.relation_targets {
        // Not stored: the column is matched against npm package names.
        let imported = target.package.take();
        let Some((name, path)) = &own else {
            continue;
        };
        if let Some(imported) = imported {
            target.module = Some(imported);
            target.qualifier = None;
        } else if target.module.is_none() && target.qualifier.as_deref() == Some(name) {
            // A name of this package, not of another that shares its name.
            target.module = Some(path.clone());
        }
    }
}

/// Forgets the content hash of every indexed Go file whose stored import
/// path is not the one its `go.mod` gives now, so that this run parses it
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
    let mut paths: HashMap<&Path, Option<String>> = HashMap::new();
    let mut moved = false;
    for (relative_path, stored, package) in &rows {
        let directory = directory_of(relative_path);
        let expected = paths
            .entry(directory)
            .or_insert_with(|| package_path(&index.root, directory))
            .as_deref()
            .map(|path| own_path(path, package.as_deref().unwrap_or_default(), relative_path));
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
                package_path(root.path(), Path::new(directory)).as_deref(),
                path,
                "{directory}"
            );
        }
    }
}
