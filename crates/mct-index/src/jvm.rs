//! `Type.member` across Java and Kotlin, which call each other's types.
//!
//! Relations resolve inside one language, so a Kotlin call of a Java method
//! has no candidate. What the files say about the written type decides here:
//! their packages, their imports and the supertypes they declare.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension};

use crate::error::Result;
use crate::queries::SymbolHit;

const LANGUAGES: [&str; 2] = ["java", "kotlin"];

/// A type that has the member: the one asked for, or one that inherits it.
struct Type {
    name: String,
    file_id: i64,
    package: Option<String>,
}

/// The relations without a proven target that reach `member` of `owner` from
/// Java or Kotlin: written on the type, on a renamed import of it or on a
/// subtype that does not declare the member, or unqualified in such a subtype.
/// Empty unless the project holds both languages.
pub(crate) fn relations_written_on(
    conn: &Connection,
    owner: &str,
    member: &str,
    members: &[SymbolHit],
) -> Result<HashSet<i64>> {
    let mut found = HashSet::new();
    let both: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM files WHERE language = ?1)
            AND EXISTS (SELECT 1 FROM files WHERE language = ?2)",
        LANGUAGES,
        |row| row.get(0),
    )?;
    if !both {
        return Ok(found);
    }
    let mut types = Vec::new();
    for hit in members {
        if LANGUAGES.contains(&hit.language.as_str()) {
            let file_id = conn.query_row(
                "SELECT file_id FROM symbols WHERE id = ?1",
                [hit.id],
                |row| row.get(0),
            )?;
            types.push(Type {
                name: owner.to_string(),
                file_id,
                package: package(conn, file_id)?,
            });
        }
    }
    let mut seen = HashSet::new();
    while let Some(ty) = types.pop() {
        let imported = imports_of(conn, &ty)?;
        let names: HashSet<&str> = imported
            .iter()
            .map(|(_, name)| name.as_str())
            .chain([ty.name.as_str()])
            .collect();
        for name in names {
            let mut calls = conn.prepare_cached(
                "SELECT r.id, s.file_id FROM relations r
                 JOIN symbols s ON s.id = r.from_symbol_id
                 JOIN files f ON f.id = s.file_id
                 WHERE r.to_name = ?1 AND r.qualifier = ?2 AND r.external = 0
                   AND f.language IN ('java', 'kotlin')",
            )?;
            let rows = calls.query_map([member, name], |row| Ok((row.get(0)?, row.get(1)?)))?;
            for row in rows {
                let (relation, file_id) = row?;
                if names_type(conn, name, file_id, &ty, &imported)? {
                    found.insert(relation);
                }
            }
            let mut subtypes = conn.prepare_cached(
                "SELECT s.id, s.name, s.file_id FROM relations r
                 JOIN symbols s ON s.id = r.from_symbol_id
                 JOIN files f ON f.id = s.file_id
                 WHERE r.to_name = ?1 AND r.kind IN ('extends', 'implements')
                   AND f.language IN ('java', 'kotlin')
                   AND NOT EXISTS (SELECT 1 FROM symbols own
                                   WHERE own.name = ?2 AND own.file_id = s.file_id
                                     AND own.parent = s.name)",
            )?;
            let rows = subtypes.query_map([name, member], |row| {
                Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?))
            })?;
            for row in rows {
                let (id, subtype, file_id): (i64, _, _) = row?;
                if seen.contains(&id) || !names_type(conn, name, file_id, &ty, &imported)? {
                    continue;
                }
                seen.insert(id);
                // `member = 1` is a call on a receiver of unknown type.
                let mut bare = conn.prepare_cached(
                    "SELECT r.id FROM relations r JOIN symbols s ON s.id = r.from_symbol_id
                     WHERE r.to_name = ?1 AND r.qualifier IS NULL AND r.external = 0
                       AND r.member <> 1 AND s.parent = ?2 AND s.file_id = ?3",
                )?;
                for relation in bare
                    .query_map(rusqlite::params![member, subtype, file_id], |row| {
                        row.get(0)
                    })?
                {
                    found.insert(relation?);
                }
                types.push(Type {
                    name: subtype,
                    file_id,
                    package: package(conn, file_id)?,
                });
            }
        }
    }
    Ok(found)
}

/// The package a file declares: its module symbol after the file's own.
fn package(conn: &Connection, file_id: i64) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT name FROM symbols WHERE file_id = ?1 AND kind = 'module'
             ORDER BY id LIMIT 1 OFFSET 1",
        )?
        .query_row([file_id], |row| row.get(0))
        .optional()?)
}

/// The files that import `ty` by name, with the name each gives it. An import
/// is stored as two relations at one place: the type with the last segment of
/// its package, and the name it binds. A nested type's holds the outer type.
fn imports_of(conn: &Connection, ty: &Type) -> Result<HashSet<(i64, String)>> {
    let Some(package) = ty.package.as_deref().and_then(|p| p.rsplit('.').next()) else {
        return Ok(HashSet::new());
    };
    let mut stmt = conn.prepare_cached(
        "SELECT s.file_id, bound.to_name FROM relations r
         JOIN symbols s ON s.id = r.from_symbol_id
         JOIN relations bound ON bound.from_symbol_id = r.from_symbol_id
              AND bound.kind = 'imports' AND bound.module IS NULL
              AND bound.line = r.line AND bound.column = r.column
         WHERE r.kind = 'imports' AND r.module = ?2
           AND (r.to_name = ?1
                OR (bound.to_name = ?1
                    AND r.to_name IN (SELECT name FROM symbols WHERE file_id = ?3)))",
    )?;
    let rows = stmt.query_map(rusqlite::params![ty.name, package, ty.file_id], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether `name`, written in a file, is `ty`: imported as such, or its own
/// name where no import and no type of the file's package takes it.
fn names_type(
    conn: &Connection,
    name: &str,
    file_id: i64,
    ty: &Type,
    imported: &HashSet<(i64, String)>,
) -> Result<bool> {
    if imported.contains(&(file_id, name.to_string())) {
        return Ok(true);
    }
    if name != ty.name {
        return Ok(false);
    }
    if file_id == ty.file_id {
        return Ok(true);
    }
    let bound: bool = conn
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM symbols s JOIN relations r ON r.from_symbol_id = s.id
                            WHERE s.file_id = ?1 AND r.kind = 'imports' AND r.to_name = ?2
                              AND r.module IS NULL)",
        )?
        .query_row(rusqlite::params![file_id, name], |row| row.get(0))?;
    if bound {
        return Ok(false);
    }
    let here = package(conn, file_id)?;
    if here == ty.package {
        return Ok(true);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT DISTINCT s.file_id FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE s.name = ?1 AND s.kind <> 'module' AND s.parent IS NULL
           AND f.language IN ('java', 'kotlin')",
    )?;
    let declaring = stmt
        .query_map([name], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    for file in declaring {
        if package(conn, file)? == here {
            return Ok(false);
        }
    }
    Ok(true)
}
