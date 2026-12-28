//! `Type.member` across Java and Kotlin, which call each other's types.
//!
//! Relations resolve inside one language, so a Kotlin call of a Java method
//! has no candidate. What the files say about the written type decides here:
//! their packages, their imports and the supertypes they declare.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;
use crate::queries::SymbolHit;

const LANGUAGES: [&str; 2] = ["java", "kotlin"];

/// The relations to `?1` that no candidate decides, from Java or Kotlin.
const UNDECIDED: &str = "FROM relations r
     JOIN symbols s ON s.id = r.from_symbol_id
     JOIN files f ON f.id = s.file_id
     WHERE r.to_name = ?1 AND r.external = 0 AND f.language IN ('java', 'kotlin')
       AND NOT EXISTS (SELECT 1 FROM relation_candidates c WHERE c.relation_id = r.id)";

/// A type that has the member: the one asked for, or one that inherits it.
struct Type {
    name: String,
    file_id: i64,
    package: Option<String>,
    /// The files that import it by name, with the name each gives it.
    imported: HashSet<(i64, String)>,
    /// The type it is nested in, which makes it visible as `Outer.Type`.
    outer: Option<Box<Type>>,
}

/// Unqualified relations by file, each with the type it is in.
type Bare = HashMap<i64, Vec<(i64, Option<String>)>>;

/// What one file says about the names it uses.
struct File {
    java: bool,
    package: Option<String>,
    /// The names its imports bind; a wildcard's is the package's last segment.
    bound: HashSet<String>,
    /// Some import may be a wildcard of a package.
    wildcard: bool,
}

/// Reads each file, and the packages declaring each name, once.
struct Reader<'c> {
    conn: &'c Connection,
    files: HashMap<i64, Rc<File>>,
    declaring: HashMap<String, Rc<HashSet<Option<String>>>>,
}

/// The relations without a proven target that reach `member` of `owner` from
/// Java or Kotlin: written on the type, on an import of it or of the member,
/// or on a subtype that does not declare the member, or unqualified in such a
/// subtype. Empty unless the project holds both languages.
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
    let mut reader = Reader {
        conn,
        files: HashMap::new(),
        declaring: HashMap::new(),
    };
    let mut types = Vec::new();
    // Overloads share one type.
    let mut declared = HashSet::new();
    for hit in members {
        if LANGUAGES.contains(&hit.language.as_str()) {
            let file_id = conn.query_row(
                "SELECT file_id FROM symbols WHERE id = ?1",
                [hit.id],
                |row| row.get(0),
            )?;
            if declared.insert(file_id) {
                types.push(reader.ty(owner.to_string(), file_id)?);
            }
        }
    }
    if types.is_empty() {
        return Ok(found);
    }
    let bare = bare_relations(conn, owner, member)?;
    let mut seen = HashSet::new();
    while let Some(ty) = types.pop() {
        for file_id in member_imports(conn, &ty, member)? {
            found.extend(bare.get(&file_id).into_iter().flatten().map(|(id, _)| id));
        }
        let names: HashSet<&str> = ty
            .imported
            .iter()
            .map(|(_, name)| name.as_str())
            .chain([ty.name.as_str()])
            .collect();
        for name in names {
            let mut calls = conn.prepare_cached(&format!(
                "SELECT r.id, s.file_id, r.module {UNDECIDED} AND r.qualifier = ?2"
            ))?;
            let mut rows = calls.query([member, name])?;
            let mut visible: HashMap<i64, bool> = HashMap::new();
            while let Some(row) = rows.next()? {
                let file_id = row.get(1)?;
                // A static import names the package at the call.
                let is_type = if let Some(module) = row.get::<_, Option<String>>(2)? {
                    name == ty.name && ty.package_segment() == Some(&module)
                } else if let Some(known) = visible.get(&file_id) {
                    *known
                } else {
                    let in_full = reader.file(file_id)?.java;
                    let is_type = reader.names_type(name, file_id, &ty, in_full)?;
                    visible.insert(file_id, is_type);
                    is_type
                };
                if is_type {
                    found.insert(row.get(0)?);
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
            let mut rows = subtypes.query([name, member])?;
            while let Some(row) = rows.next()? {
                let (id, subtype, file_id): (i64, String, i64) =
                    (row.get(0)?, row.get(1)?, row.get(2)?);
                if seen.contains(&id) || !reader.names_type(name, file_id, &ty, true)? {
                    continue;
                }
                seen.insert(id);
                found.extend(
                    bare.get(&file_id)
                        .into_iter()
                        .flatten()
                        .filter(|(_, parent)| parent.as_deref() == Some(&subtype))
                        .map(|(id, _)| id),
                );
                types.push(reader.ty(subtype, file_id)?);
            }
        }
    }
    Ok(found)
}

/// The unqualified relations to `member` by file, with the type each is in.
/// `member = 1` is a call on a receiver of unknown type.
///
/// Only a call reaches a constructor, which is named as its type: any other
/// use of the name is the type itself.
fn bare_relations(conn: &Connection, owner: &str, member: &str) -> Result<Bare> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT s.file_id, r.id, s.parent {UNDECIDED}
           AND r.qualifier IS NULL AND r.member <> 1 AND r.kind <> 'imports'
           AND (r.kind = 'calls' OR ?1 <> ?2)"
    ))?;
    let mut rows = stmt.query([member, owner])?;
    let mut bare = Bare::new();
    while let Some(row) = rows.next()? {
        bare.entry(row.get(0)?)
            .or_default()
            .push((row.get(1)?, row.get(2)?));
    }
    Ok(bare)
}

/// The files with `import p.Type.member`. An import is stored as two relations
/// at one place: the first type of its path with the last segment of the
/// package, and the name it binds.
fn member_imports(conn: &Connection, ty: &Type, member: &str) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare_cached(
        "SELECT DISTINCT s.file_id FROM relations bound
         JOIN symbols s ON s.id = bound.from_symbol_id
         JOIN relations r ON r.from_symbol_id = bound.from_symbol_id
              AND r.kind = 'imports' AND r.line = bound.line AND r.column = bound.column
         WHERE bound.to_name = ?1 AND bound.kind = 'imports' AND bound.module IS NULL
           AND r.to_name = ?2 AND r.module = ?3",
    )?;
    let first = ty.outer.as_ref().map_or(&ty.name, |outer| &outer.name);
    let rows = stmt.query_map(params![member, first, ty.package_segment()], |row| {
        row.get(0)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl Type {
    fn package_segment(&self) -> Option<&str> {
        self.package.as_deref()?.rsplit('.').next()
    }
}

impl Reader<'_> {
    fn ty(&mut self, name: String, file_id: i64) -> Result<Type> {
        let outer: Option<String> = self
            .conn
            .prepare_cached(
                "SELECT parent FROM symbols
                 WHERE name = ?1 AND file_id = ?2 AND kind <> 'module' AND parent IS NOT NULL
                   AND parent <> name AND EXISTS (SELECT 1 FROM symbols o
                       WHERE o.name = symbols.parent AND o.file_id = ?2 AND o.parent IS NULL
                         AND o.kind <> 'module')",
            )?
            .query_row(params![name, file_id], |row| row.get(0))
            .optional()?;
        let outer = match outer {
            Some(outer) => Some(Box::new(self.ty(outer, file_id)?)),
            None => None,
        };
        let mut ty = Type {
            name,
            file_id,
            package: self.file(file_id)?.package.clone(),
            imported: HashSet::new(),
            outer,
        };
        ty.imported = self.imports_of(&ty)?;
        Ok(ty)
    }

    fn file(&mut self, file_id: i64) -> Result<Rc<File>> {
        if let Some(file) = self.files.get(&file_id) {
            return Ok(Rc::clone(file));
        }
        let java = self
            .conn
            .prepare_cached("SELECT language = 'java' FROM files WHERE id = ?1")?
            .query_row([file_id], |row| row.get(0))?;
        // The file's own module symbol comes first and holds its imports; the
        // package it declares is the next one.
        let mut stmt = self.conn.prepare_cached(
            "SELECT r.to_name, EXISTS (SELECT 1 FROM relations t
                     WHERE t.from_symbol_id = r.from_symbol_id AND t.kind = 'imports'
                       AND t.module IS NOT NULL AND t.line = r.line AND t.column = r.column)
             FROM relations r
             WHERE r.from_symbol_id = (SELECT MIN(id) FROM symbols WHERE file_id = ?1)
               AND r.kind = 'imports' AND r.module IS NULL",
        )?;
        let mut rows = stmt.query([file_id])?;
        let mut bound = HashSet::new();
        let mut wildcard = false;
        while let Some(row) = rows.next()? {
            bound.insert(row.get(0)?);
            wildcard |= !row.get::<_, bool>(1)?;
        }
        let file = Rc::new(File {
            java,
            package: package(self.conn, file_id)?,
            bound,
            wildcard,
        });
        self.files.insert(file_id, Rc::clone(&file));
        Ok(file)
    }

    /// The packages that declare a top-level type `name`.
    fn declaring(&mut self, name: &str) -> Result<Rc<HashSet<Option<String>>>> {
        if let Some(packages) = self.declaring.get(name) {
            return Ok(Rc::clone(packages));
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT s.file_id FROM symbols s JOIN files f ON f.id = s.file_id
             WHERE s.name = ?1 AND s.kind <> 'module' AND s.parent IS NULL
               AND f.language IN ('java', 'kotlin')",
        )?;
        let mut rows = stmt.query([name])?;
        let mut packages = HashSet::new();
        while let Some(row) = rows.next()? {
            packages.insert(package(self.conn, row.get(0)?)?);
        }
        let packages = Rc::new(packages);
        self.declaring
            .insert(name.to_string(), Rc::clone(&packages));
        Ok(packages)
    }

    /// The files that import `ty`, with the name each gives it.
    fn imports_of(&self, ty: &Type) -> Result<HashSet<(i64, String)>> {
        let first = ty.outer.as_ref().map_or(&ty.name, |outer| &outer.name);
        let mut stmt = self.conn.prepare_cached(
            "SELECT s.file_id, bound.to_name FROM relations r
             JOIN symbols s ON s.id = r.from_symbol_id
             JOIN relations bound ON bound.from_symbol_id = r.from_symbol_id
                  AND bound.kind = 'imports' AND bound.module IS NULL
                  AND bound.line = r.line AND bound.column = r.column
             WHERE r.to_name = ?1 AND r.kind = 'imports' AND r.module = ?2
               AND (?1 = ?3 OR bound.to_name = ?3)",
        )?;
        let rows = stmt.query_map(params![first, ty.package_segment(), ty.name], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether `name`, written in a file, is `ty`: imported as such, or its
    /// own name where the file's package, a wildcard or its outer type makes
    /// it visible. `in_full`: a name written in full is stored without its
    /// package, so it may be one where the file could not see it otherwise.
    fn names_type(&mut self, name: &str, file_id: i64, ty: &Type, in_full: bool) -> Result<bool> {
        if ty.imported.contains(&(file_id, name.to_string())) {
            return Ok(true);
        }
        if name != ty.name {
            return Ok(false);
        }
        if file_id == ty.file_id {
            return Ok(true);
        }
        let file = self.file(file_id)?;
        if file.bound.contains(name) {
            return Ok(false);
        }
        if let Some(outer) = &ty.outer {
            return self.names_type(&outer.name, file_id, outer, in_full);
        }
        if file.package == ty.package {
            return Ok(true);
        }
        if self.declaring(name)?.contains(&file.package) {
            return Ok(false);
        }
        Ok(ty.package_segment().is_some_and(|p| file.bound.contains(p))
            || (in_full && !file.wildcard))
    }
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
