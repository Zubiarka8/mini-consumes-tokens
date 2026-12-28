//! `Type.member` across Java and Kotlin, which call each other's types.
//!
//! Relations resolve inside one language, so a Kotlin call of a Java method
//! has no candidate. What the files say about the written type decides here:
//! their packages, their imports and the supertypes they declare.
//!
//! A type may have thousands of subtypes, so the walk goes by levels: the
//! types of one level that share a name are looked up together, and the
//! relations to the member are read once.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use rusqlite::{Connection, OptionalExtension};

use crate::error::Result;
use crate::queries::SymbolHit;

const LANGUAGES: [&str; 2] = ["java", "kotlin"];

/// The types of `java.lang`, which every file sees without an import.
const JAVA_LANG: &str = "\
AbstractMethodError Appendable ArithmeticException ArrayIndexOutOfBoundsException \
ArrayStoreException AssertionError AutoCloseable Boolean BootstrapMethodError Byte CharSequence \
Character Class ClassCastException ClassCircularityError ClassFormatError ClassLoader \
ClassNotFoundException ClassValue CloneNotSupportedException Cloneable Comparable Deprecated \
Double Enum EnumConstantNotPresentException Error Exception ExceptionInInitializerError Float \
FunctionalInterface IllegalAccessError IllegalAccessException IllegalArgumentException \
IllegalCallerException IllegalMonitorStateException IllegalStateException \
IllegalThreadStateException IncompatibleClassChangeError IndexOutOfBoundsException \
InheritableThreadLocal InstantiationError InstantiationException Integer InternalError \
InterruptedException Iterable LayerInstantiationException LinkageError Long MatchException Math \
Module ModuleLayer NegativeArraySizeException NoClassDefFoundError NoSuchFieldError \
NoSuchFieldException NoSuchMethodError NoSuchMethodException NullPointerException Number \
NumberFormatException Object OutOfMemoryError Override Package Process ProcessBuilder \
ProcessHandle Readable Record ReflectiveOperationException Runnable Runtime RuntimeException \
RuntimePermission SafeVarargs SecurityException SecurityManager Short StackOverflowError \
StackTraceElement StackWalker StrictMath String StringBuffer StringBuilder \
StringIndexOutOfBoundsException SuppressWarnings System Thread ThreadDeath ThreadGroup \
ThreadLocal Throwable TypeNotPresentException UnknownError UnsatisfiedLinkError \
UnsupportedClassVersionError UnsupportedOperationException VerifyError VirtualMachineError Void \
WrongThreadException";

/// Supertypes a Kotlin file sees without an import, besides `java.lang`'s.
const KOTLIN_DEFAULT: &str = "\
AbstractCollection AbstractIterator AbstractList AbstractMap AbstractMutableCollection \
AbstractMutableList AbstractMutableMap AbstractMutableSet AbstractSet Annotation Any ArrayList \
Collection Comparator Function HashMap HashSet Iterator Lazy LinkedHashMap LinkedHashSet List \
ListIterator Map MutableCollection MutableIterable MutableIterator MutableList MutableListIterator \
MutableMap MutableSet RandomAccess Sequence Set";

/// The relations to `?1` that no candidate decides, from Java or Kotlin.
const UNDECIDED: &str = "FROM relations r
     JOIN symbols s ON s.id = r.from_symbol_id
     JOIN files f ON f.id = s.file_id
     WHERE r.to_name = ?1 AND r.external = 0 AND f.language IN ('java', 'kotlin')
       AND NOT EXISTS (SELECT 1 FROM relation_candidates c WHERE c.relation_id = r.id)";

/// A type that has the member: the one asked for, or one that inherits it.
struct Type {
    file_id: i64,
    package: Option<String>,
    /// Its name after the names of the types around it, outermost first.
    chain: Vec<String>,
    /// Its first and last line, when they are known.
    lines: Option<(u32, u32)>,
}

/// A type declaration of a file, as stored.
struct Declared {
    id: i64,
    name: String,
    parent: Option<String>,
    line: u32,
    end_line: Option<u32>,
}

/// An import, stored as two relations at one place: the first type of its path
/// with the last segment of the package, and the name it binds.
struct Import {
    file_id: i64,
    java: bool,
    segment: String,
    bound: String,
    /// How long the import is in the source.
    len: i64,
}

/// A call or reference of the member that no candidate decides.
struct Use {
    id: i64,
    file_id: i64,
    line: u32,
    /// The type it is in.
    parent: Option<String>,
    module: Option<String>,
}

type UsesByFile = HashMap<i64, Vec<Use>>;
type UsesByQualifier = HashMap<String, Vec<Use>>;

/// Types of one name, nested alike. Reaching any of them is enough.
struct Group {
    name: String,
    files: HashSet<i64>,
    packages: HashSet<Option<String>>,
    /// The last segments of the packages, which is what an import stores.
    segments: HashSet<String>,
    /// The files that import one of them, with the name each gives it.
    imported: HashSet<(i64, String)>,
    /// The types they are nested in, which make them visible as `Outer.Type`.
    outer: Option<Box<Group>>,
}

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
    types: HashMap<i64, Rc<Vec<Declared>>>,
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
        types: HashMap::new(),
        declaring: HashMap::new(),
    };
    let mut seen = HashSet::new();
    let mut level = Vec::new();
    for hit in members {
        if LANGUAGES.contains(&hit.language.as_str()) {
            level.extend(reader.owner_of(owner, hit, &mut seen)?);
        }
    }
    if level.is_empty() {
        return Ok(found);
    }
    let (bare, qualified) = undecided(conn, owner, member)?;
    let member_imports = imports_binding(conn, member)?;
    while !level.is_empty() {
        let mut groups: BTreeMap<Vec<String>, Vec<Type>> = BTreeMap::new();
        for ty in std::mem::take(&mut level) {
            groups.entry(ty.chain.clone()).or_default().push(ty);
        }
        for (chain, types) in groups {
            for import in member_imports.get(&chain[0]).into_iter().flatten() {
                if reader.imports_any(import, &types, chain.len(), Some(member))? {
                    let uses = bare.get(&import.file_id).into_iter().flatten();
                    found.extend(uses.map(|u| u.id));
                }
            }
            let Some(group) = reader.group(&types, chain.len())? else {
                continue;
            };
            let names: HashSet<&str> = group
                .imported
                .iter()
                .map(|(_, name)| name.as_str())
                .chain([group.name.as_str()])
                .collect();
            for name in names {
                let mut visible: HashMap<i64, bool> = HashMap::new();
                for call in qualified.get(name).into_iter().flatten() {
                    let is_type = if let Some(module) = &call.module {
                        // A static import stores what is written before the
                        // type at the call: its package or its outer type.
                        name == group.name
                            && match &group.outer {
                                Some(outer) => outer.name == *module,
                                None => group.segments.contains(module),
                            }
                    } else if let Some(known) = visible.get(&call.file_id) {
                        *known
                    } else {
                        let in_full = reader.file(call.file_id)?.java;
                        let is_type = reader.names_type(name, call.file_id, &group, in_full)?;
                        visible.insert(call.file_id, is_type);
                        is_type
                    };
                    if is_type {
                        found.insert(call.id);
                    }
                }
                for (id, file_id) in subtypes(conn, name, member)? {
                    if seen.contains(&id) || !reader.names_type(name, file_id, &group, true)? {
                        continue;
                    }
                    seen.insert(id);
                    let Some(subtype) = reader.declared(file_id, id)? else {
                        continue;
                    };
                    let inside = bare.get(&file_id).into_iter().flatten().filter(|u| {
                        u.parent.as_ref() == subtype.chain.last() && subtype.holds(u.line)
                    });
                    found.extend(inside.map(|u| u.id));
                    level.push(subtype);
                }
            }
        }
    }
    Ok(found)
}

/// The undecided uses of `member`: the unqualified ones by file, the others by
/// qualifier. `member = 1` is a call on a receiver of unknown type.
///
/// Only a call reaches a constructor, which is named as its type: any other
/// unqualified use of the name is the type itself.
fn undecided(
    conn: &Connection,
    owner: &str,
    member: &str,
) -> Result<(UsesByFile, UsesByQualifier)> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT r.id, s.file_id, r.line, s.parent, r.module, r.qualifier {UNDECIDED}
           AND (r.qualifier IS NOT NULL
                OR (r.member <> 1 AND r.kind <> 'imports' AND (r.kind = 'calls' OR ?1 <> ?2)))"
    ))?;
    let mut rows = stmt.query([member, owner])?;
    let mut bare = UsesByFile::new();
    let mut qualified = UsesByQualifier::new();
    while let Some(row) = rows.next()? {
        let found = Use {
            id: row.get(0)?,
            file_id: row.get(1)?,
            line: row.get(2)?,
            parent: row.get(3)?,
            module: row.get(4)?,
        };
        match row.get(5)? {
            Some(qualifier) => qualified.entry(qualifier).or_default().push(found),
            None => bare.entry(found.file_id).or_default().push(found),
        }
    }
    Ok((bare, qualified))
}

/// The imports that bind `name`, by the first type of their path.
fn imports_binding(conn: &Connection, name: &str) -> Result<HashMap<String, Vec<Import>>> {
    let mut stmt = conn.prepare_cached(
        "SELECT s.file_id, f.language = 'java', r.module, bound.to_name, r.byte_len, r.to_name
         FROM relations bound
         JOIN symbols s ON s.id = bound.from_symbol_id
         JOIN files f ON f.id = s.file_id
         JOIN relations r ON r.from_symbol_id = bound.from_symbol_id
              AND r.kind = 'imports' AND r.line = bound.line AND r.column = bound.column
         WHERE bound.to_name = ?1 AND bound.kind = 'imports' AND bound.module IS NULL
           AND r.module IS NOT NULL",
    )?;
    let mut rows = stmt.query([name])?;
    let mut imports: HashMap<String, Vec<Import>> = HashMap::new();
    while let Some(row) = rows.next()? {
        imports
            .entry(row.get(5)?)
            .or_default()
            .push(Import::read(row)?);
    }
    Ok(imports)
}

/// The imports whose path starts with the type `first`.
fn imports_through(conn: &Connection, first: &str) -> Result<Vec<Import>> {
    let mut stmt = conn.prepare_cached(
        "SELECT s.file_id, f.language = 'java', r.module, bound.to_name, r.byte_len
         FROM relations r
         JOIN symbols s ON s.id = r.from_symbol_id
         JOIN files f ON f.id = s.file_id
         JOIN relations bound ON bound.from_symbol_id = r.from_symbol_id
              AND bound.kind = 'imports' AND bound.module IS NULL
              AND bound.line = r.line AND bound.column = r.column
         WHERE r.to_name = ?1 AND r.kind = 'imports' AND r.module IS NOT NULL",
    )?;
    let mut rows = stmt.query([first])?;
    let mut imports = Vec::new();
    while let Some(row) = rows.next()? {
        imports.push(Import::read(row)?);
    }
    Ok(imports)
}

/// The types that extend or implement `name` without declaring `member`, with
/// their files.
fn subtypes(conn: &Connection, name: &str, member: &str) -> Result<Vec<(i64, i64)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT DISTINCT s.id, s.file_id FROM relations r
         JOIN symbols s ON s.id = r.from_symbol_id
         JOIN files f ON f.id = s.file_id
         WHERE r.to_name = ?1 AND r.kind IN ('extends', 'implements')
           AND f.language IN ('java', 'kotlin')
           AND NOT EXISTS (SELECT 1 FROM symbols own
                           WHERE own.name = ?2 AND own.file_id = s.file_id
                             AND own.parent = s.name AND own.line >= s.line
                             AND own.line <= COALESCE(s.end_line, own.line))",
    )?;
    let rows = stmt.query_map([name, member], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl Import {
    fn read(row: &rusqlite::Row) -> rusqlite::Result<Self> {
        Ok(Self {
            file_id: row.get(0)?,
            java: row.get(1)?,
            segment: row.get(2)?,
            bound: row.get(3)?,
            len: row.get(4)?,
        })
    }

    /// Whether the import is as long as one of `path`, written plainly.
    fn is_as_long_as(&self, path: &[&str], of_member: bool) -> bool {
        let mut len = "import ".len() + path.iter().map(|part| part.len() + 1).sum::<usize>() - 1;
        if self.java {
            len += ";".len() + if of_member { "static ".len() } else { 0 };
        } else if path.last() != Some(&self.bound.as_str()) {
            len += " as ".len() + self.bound.len();
        }
        i64::try_from(len) == Ok(self.len)
    }
}

impl Type {
    fn segment(&self) -> Option<&str> {
        self.package.as_deref()?.rsplit('.').next()
    }

    fn holds(&self, line: u32) -> bool {
        self.lines
            .is_none_or(|(first, last)| (first..=last).contains(&line))
    }
}

impl Declared {
    fn holds(&self, line: u32) -> bool {
        self.line <= line && self.end_line.is_none_or(|end| line <= end)
    }
}

/// The names from the outermost type around `types[at]` to its own.
fn chain(types: &[Declared], at: usize) -> Vec<String> {
    let mut chain = vec![types[at].name.clone()];
    let mut inner = at;
    // The types come in source order, so the nearest one around is before.
    while let Some(outer) = types[..inner].iter().rposition(|ty| {
        types[inner].parent.as_ref() == Some(&ty.name) && ty.holds(types[inner].line)
    }) {
        chain.insert(0, types[outer].name.clone());
        inner = outer;
    }
    chain
}

impl Reader<'_> {
    /// The type `owner` that declares the member `hit`, unless it was seen.
    fn owner_of(
        &mut self,
        owner: &str,
        hit: &SymbolHit,
        seen: &mut HashSet<i64>,
    ) -> Result<Option<Type>> {
        let file_id = self
            .conn
            .prepare_cached("SELECT file_id FROM symbols WHERE id = ?1")?
            .query_row([hit.id], |row| row.get(0))?;
        let types = self.types(file_id)?;
        let around = types
            .iter()
            .rfind(|ty| ty.name == owner && ty.holds(hit.line));
        if let Some(ty) = around {
            return if seen.insert(ty.id) {
                self.declared(file_id, ty.id)
            } else {
                Ok(None)
            };
        }
        Ok(Some(Type {
            file_id,
            package: self.file(file_id)?.package.clone(),
            chain: vec![owner.to_string()],
            lines: None,
        }))
    }

    fn declared(&mut self, file_id: i64, id: i64) -> Result<Option<Type>> {
        let types = self.types(file_id)?;
        let Some(at) = types.iter().position(|ty| ty.id == id) else {
            return Ok(None);
        };
        Ok(Some(Type {
            file_id,
            package: self.file(file_id)?.package.clone(),
            chain: chain(&types, at),
            lines: types[at].end_line.map(|end| (types[at].line, end)),
        }))
    }

    fn types(&mut self, file_id: i64) -> Result<Rc<Vec<Declared>>> {
        if let Some(types) = self.types.get(&file_id) {
            return Ok(Rc::clone(types));
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, name, parent, line, end_line FROM symbols
             WHERE file_id = ?1
               AND kind IN ('class', 'interface', 'enum', 'struct', 'trait', 'type_alias')
             ORDER BY line, column",
        )?;
        let types = stmt
            .query_map([file_id], |row| {
                Ok(Declared {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    parent: row.get(2)?,
                    line: row.get(3)?,
                    end_line: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let types = Rc::new(types);
        self.types.insert(file_id, Rc::clone(&types));
        Ok(types)
    }

    /// The first `depth` names of the chain of `types`, which share it.
    fn group(&mut self, types: &[Type], depth: usize) -> Result<Option<Group>> {
        let Some(name) = types.first().and_then(|ty| ty.chain.get(..depth)?.last()) else {
            return Ok(None);
        };
        let mut imported = HashSet::new();
        for import in imports_through(self.conn, &types[0].chain[0])? {
            if self.imports_any(&import, types, depth, None)? {
                imported.insert((import.file_id, import.bound));
            }
        }
        Ok(Some(Group {
            name: name.clone(),
            files: types.iter().map(|ty| ty.file_id).collect(),
            packages: types.iter().map(|ty| ty.package.clone()).collect(),
            segments: types
                .iter()
                .filter_map(|ty| ty.segment().map(String::from))
                .collect(),
            imported,
            outer: self.group(types, depth - 1)?.map(Box::new),
        }))
    }

    /// Whether `import` is of one of `types`, cut to `depth` names, or of its
    /// `member`. Only the first type of the path is stored, so the length of
    /// the import tells which of the types nested in it is meant; an import
    /// written in another way may be of any.
    fn imports_any(
        &mut self,
        import: &Import,
        types: &[Type],
        depth: usize,
        member: Option<&str>,
    ) -> Result<bool> {
        for ty in types {
            if ty.segment() != Some(&import.segment) {
                continue;
            }
            let package = ty.package.as_deref().unwrap_or_default();
            let fits = |chain: &[String]| {
                let mut path = vec![package];
                path.extend(chain.iter().map(String::as_str));
                path.extend(member);
                import.is_as_long_as(&path, member.is_some())
            };
            let chain_of_type = &ty.chain[..depth];
            if fits(chain_of_type) {
                return Ok(true);
            }
            // The name it binds is the type's, or a new one for an outer type.
            let may_bind =
                member.is_some() || depth == 1 || chain_of_type.last() == Some(&import.bound);
            if !may_bind {
                continue;
            }
            let declared = self.types(ty.file_id)?;
            let other = (0..declared.len()).any(|at| {
                let chain = chain(&declared, at);
                chain != chain_of_type
                    && chain.first() == chain_of_type.first()
                    && (member.is_some() || !import.java || chain.last() == Some(&import.bound))
                    && fits(&chain)
            });
            if !other {
                return Ok(true);
            }
        }
        Ok(false)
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

    /// Whether `name`, written in a file, is a type of `group`: imported as
    /// such, or its own name where the file's package, a wildcard or its outer
    /// type makes it visible. `in_full`: a name written in full is stored
    /// without its package, so it may be one where nothing else explains it.
    fn names_type(
        &mut self,
        name: &str,
        file_id: i64,
        group: &Group,
        in_full: bool,
    ) -> Result<bool> {
        if group.imported.contains(&(file_id, name.to_string())) {
            return Ok(true);
        }
        if name != group.name {
            return Ok(false);
        }
        if group.files.contains(&file_id) {
            return Ok(true);
        }
        let file = self.file(file_id)?;
        if file.bound.contains(name) {
            return Ok(false);
        }
        if let Some(outer) = &group.outer {
            return self.names_type(&outer.name, file_id, outer, in_full);
        }
        if group.packages.contains(&file.package) {
            return Ok(true);
        }
        if self.declaring(name)?.contains(&file.package) {
            return Ok(false);
        }
        Ok(file.bound.iter().any(|b| group.segments.contains(b))
            || (in_full && !file.wildcard && !is_default(name, file.java)))
    }
}

/// Whether a file sees a type `name` of the platform without an import.
fn is_default(name: &str, java: bool) -> bool {
    let kotlin = if java { "" } else { KOTLIN_DEFAULT };
    [JAVA_LANG, kotlin]
        .iter()
        .any(|names| names.split(' ').any(|default| default == name))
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
