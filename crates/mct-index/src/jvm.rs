//! `Type.member` across Java and Kotlin, which call each other's types.
//!
//! Relations resolve inside one language, so a Kotlin call of a Java method
//! has no candidate. What the files say about the written type decides here:
//! their packages, their imports and the supertypes they declare.
//!
//! A type may have thousands of subtypes, in one file or in many, so nothing is
//! looked up per subtype and import, or per subtype and call: each import is
//! filed once under the types it may name, each name a file writes is decided
//! once, and the walk goes by levels of inheritance.

use std::collections::{HashMap, HashSet};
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
    name: String,
    line: u32,
    end_line: Option<u32>,
    chain: Vec<String>,
}

/// The type declarations of a file, in source order.
#[derive(Default)]
struct Declarations {
    types: Vec<Declared>,
    by_id: HashMap<i64, usize>,
    by_outermost: HashMap<String, Vec<usize>>,
}

/// An import, stored as two relations at one place: the first type of its path
/// with the last segment of the package, and the name it binds.
struct Import {
    file_id: i64,
    java: bool,
    bound: String,
    /// How long the import is in the source.
    len: usize,
}

/// Imports by the first type of their path and the last segment of its
/// package.
type Imports = HashMap<String, HashMap<String, Vec<Import>>>;

/// What an import names among the types of one file that share their outermost
/// type. Only that type is stored, so the length of the path tells the ones
/// nested in it apart; an import written in another way may be of any.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Target {
    /// The types with a path of this length and this name.
    Plain(usize, String),
    /// `import p.Outer.Type as T`: the types with a path of this length.
    Renamed(usize),
    /// Any type of this name.
    Named(String),
    /// The outermost type.
    Outermost,
    /// The member of the types with a path of this length.
    Member(usize),
    /// The member of any type.
    AnyMember,
}

/// The file and the outermost type a [`Target`] is about.
type Key = (i64, String, Target);

/// A name as one file writes it.
type Written = (i64, String);

/// How far a file sees a type by its own name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sight {
    No,
    /// Only if the name is written in full, which is stored without its
    /// package.
    InFull,
    Yes,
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

/// The types of one level that share a name, by what lets a file see them.
#[derive(Default)]
struct Named<'t> {
    files: HashSet<i64>,
    by_package: HashMap<Option<&'t str>, Vec<&'t Type>>,
    by_segment: HashMap<&'t str, Vec<&'t Type>>,
    by_outer: HashMap<&'t str, Vec<&'t Type>>,
    /// One type for each chain.
    chains: HashMap<&'t [String], &'t Type>,
    /// What a static import stores before the type at a call: the last segment
    /// of its package, or its outer type.
    modules: HashSet<&'t str>,
}

/// Uses with their lines, by the type they are in.
type UsesByType = HashMap<Option<String>, Vec<(i64, u32)>>;

/// The undecided uses of the member.
#[derive(Default)]
struct Uses {
    /// The unqualified ones by file.
    bare: HashMap<i64, UsesByType>,
    /// The others by qualifier and file.
    qualified: HashMap<String, HashMap<i64, Vec<i64>>>,
    /// The ones through a static import, by qualifier, with what is written
    /// before it.
    statics: HashMap<String, Vec<(i64, String)>>,
}

/// Reads each file, name and import once.
struct Reader<'c> {
    conn: &'c Connection,
    files: HashMap<i64, Rc<File>>,
    declarations: HashMap<i64, Rc<Declarations>>,
    declaring: HashMap<String, Rc<HashSet<Option<String>>>>,
    subtypes: HashMap<String, Rc<HashMap<i64, Vec<i64>>>>,
    /// The lines that declare the member, by file and type.
    overrides: HashMap<(i64, String), Vec<u32>>,
    /// The imports of the member, and those of a type by its outermost one.
    member_imports: Imports,
    type_imports: Imports,
    /// The files and outermost types whose imports are in `importers`.
    filed: HashSet<Written>,
    importers: HashMap<Key, HashSet<Written>>,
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
        declarations: HashMap::new(),
        declaring: HashMap::new(),
        subtypes: HashMap::new(),
        overrides: overrides(conn, member)?,
        member_imports: imports(conn, member, true)?,
        type_imports: Imports::new(),
        filed: HashSet::new(),
        importers: HashMap::new(),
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
    let uses = Uses::read(conn, owner, member)?;
    // Names known to be one of the types, and targets whose imports are read.
    let mut reached: HashSet<Written> = HashSet::new();
    let mut done: HashSet<Key> = HashSet::new();
    while !level.is_empty() {
        let mut new = Vec::new();
        for ty in &level {
            reader.file_imports(ty, member)?;
            for key in ty.keys().into_iter().chain(ty.member_keys()) {
                if done.contains(&key) {
                    continue;
                }
                let of_member = matches!(key.2, Target::Member(_) | Target::AnyMember);
                for import in reader.importers.get(&key).into_iter().flatten() {
                    if of_member {
                        let bare = uses.bare.get(&import.0).into_iter().flatten();
                        found.extend(bare.flat_map(|(_, uses)| uses).map(|(id, _)| id));
                    } else if reached.insert(import.clone()) {
                        new.push(import.clone());
                    }
                }
                done.insert(key);
            }
        }
        let mut supertypes = Vec::new();
        for (name, named) in by_name(&level) {
            for (id, module) in uses.statics.get(name).into_iter().flatten() {
                if named.modules.contains(module.as_str()) {
                    found.insert(*id);
                }
            }
            let subtypes = reader.subtypes(name)?;
            let calls = uses.qualified.get(name);
            let writing: HashSet<i64> = calls
                .into_iter()
                .flat_map(HashMap::keys)
                .chain(subtypes.keys())
                .copied()
                .collect();
            for file_id in writing {
                let written = (file_id, name.to_string());
                if reached.contains(&written) {
                    continue;
                }
                match reader.sight(&written, &named)? {
                    Sight::No => {}
                    Sight::Yes => {
                        reached.insert(written.clone());
                        new.push(written);
                    }
                    Sight::InFull => {
                        // A Kotlin call written in full has no qualifier.
                        if reader.file(file_id)?.java {
                            let calls = calls.and_then(|files| files.get(&file_id));
                            found.extend(calls.into_iter().flatten());
                        }
                        supertypes.push(written);
                    }
                }
            }
        }
        for (file_id, name) in &new {
            let calls = uses.qualified.get(name).and_then(|f| f.get(file_id));
            found.extend(calls.into_iter().flatten());
        }
        level.clear();
        for (file_id, name) in new.iter().chain(&supertypes) {
            for id in reader.subtypes(name)?.get(file_id).into_iter().flatten() {
                if !seen.insert(*id) {
                    continue;
                }
                let Some(subtype) = reader.declared(*file_id, *id)? else {
                    continue;
                };
                if reader.declares_member(&subtype) {
                    continue;
                }
                let bare = uses
                    .bare
                    .get(file_id)
                    .and_then(|types| types.get(&subtype.chain.last().cloned()));
                let inside = bare.into_iter().flatten();
                found.extend(
                    inside
                        .filter(|(_, line)| subtype.holds(*line))
                        .map(|(id, _)| id),
                );
                level.push(subtype);
            }
        }
    }
    Ok(found)
}

fn by_name(types: &[Type]) -> HashMap<&str, Named<'_>> {
    let mut names: HashMap<&str, Named> = HashMap::new();
    for ty in types {
        let Some((name, outers)) = ty.chain.split_last() else {
            continue;
        };
        let named = names.entry(name).or_default();
        named.files.insert(ty.file_id);
        named
            .by_package
            .entry(ty.package.as_deref())
            .or_default()
            .push(ty);
        if let Some(segment) = ty.segment() {
            named.by_segment.entry(segment).or_default().push(ty);
        }
        for outer in outers {
            named.by_outer.entry(outer).or_default().push(ty);
        }
        named.chains.entry(&ty.chain).or_insert(ty);
        named
            .modules
            .extend(outers.last().map(String::as_str).or(ty.segment()));
    }
    names
}

/// The lines that declare `member`, by file and type.
fn overrides(conn: &Connection, member: &str) -> Result<HashMap<(i64, String), Vec<u32>>> {
    let mut stmt = conn.prepare_cached(
        "SELECT s.file_id, s.parent, s.line FROM symbols s JOIN files f ON f.id = s.file_id
         WHERE s.name = ?1 AND s.parent IS NOT NULL AND f.language IN ('java', 'kotlin')",
    )?;
    let mut rows = stmt.query([member])?;
    let mut lines: HashMap<_, Vec<u32>> = HashMap::new();
    while let Some(row) = rows.next()? {
        lines
            .entry((row.get(0)?, row.get(1)?))
            .or_default()
            .push(row.get(2)?);
    }
    Ok(lines)
}

/// The imports that bind `name`, or the ones whose path starts with the type
/// `name`. For the form of the query, see [`Reader::subtypes`].
fn imports(conn: &Connection, name: &str, bound: bool) -> Result<Imports> {
    let named = if bound { "bound" } else { "r" };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT s.file_id, f.language = 'java', bound.to_name, r.byte_len, r.to_name, r.module
         FROM relations {named}
         CROSS JOIN relations {other} ON {other}.from_symbol_id = {named}.from_symbol_id
              AND +{other}.kind = 'imports'
              AND {other}.line = {named}.line AND {other}.column = {named}.column
         CROSS JOIN symbols s ON s.id = r.from_symbol_id
         CROSS JOIN files f ON f.id = s.file_id
         WHERE {named}.to_name = ?1 AND +{named}.kind = 'imports'
           AND bound.module IS NULL AND r.module IS NOT NULL",
        other = if bound { "r" } else { "bound" },
    ))?;
    let mut rows = stmt.query([name])?;
    let mut imports = Imports::new();
    while let Some(row) = rows.next()? {
        let len: u32 = row.get(3)?;
        imports
            .entry(row.get(4)?)
            .or_default()
            .entry(row.get(5)?)
            .or_default()
            .push(Import {
                file_id: row.get(0)?,
                java: row.get(1)?,
                bound: row.get(2)?,
                len: usize::try_from(len).unwrap_or(usize::MAX),
            });
    }
    Ok(imports)
}

impl Uses {
    /// `member = 1` is a call on a receiver of unknown type.
    ///
    /// Only a call reaches a constructor, which is named as its type: any
    /// other unqualified use of the name is the type itself.
    fn read(conn: &Connection, owner: &str, member: &str) -> Result<Self> {
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT r.id, s.file_id, r.line, s.parent, r.module, r.qualifier {UNDECIDED}
               AND (r.qualifier IS NOT NULL
                    OR (r.member <> 1 AND r.kind <> 'imports' AND (r.kind = 'calls' OR ?1 <> ?2)))"
        ))?;
        let mut rows = stmt.query([member, owner])?;
        let mut uses = Self::default();
        while let Some(row) = rows.next()? {
            let (id, file_id) = (row.get(0)?, row.get(1)?);
            match (row.get(5)?, row.get(4)?) {
                (Some(qualifier), Some(module)) => {
                    uses.statics
                        .entry(qualifier)
                        .or_default()
                        .push((id, module));
                }
                (Some(qualifier), None) => {
                    let files = uses.qualified.entry(qualifier).or_default();
                    files.entry(file_id).or_default().push(id);
                }
                (None, _) => {
                    let types = uses.bare.entry(file_id).or_default();
                    types
                        .entry(row.get(3)?)
                        .or_default()
                        .push((id, row.get(2)?));
                }
            }
        }
        Ok(uses)
    }
}

/// How long `package.Outer.Type` is.
fn path_len(package: &str, chain: &[String]) -> usize {
    package.len() + chain.iter().map(|name| name.len() + 1).sum::<usize>()
}

impl Import {
    /// How long its path is, if it is written plainly.
    fn path_len(&self, of_member: bool) -> Option<usize> {
        let around = match (self.java, of_member) {
            (true, true) => "import static ;".len(),
            (true, false) => "import ;".len(),
            (false, _) => "import ".len(),
        };
        self.len.checked_sub(around)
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

    fn key(&self, target: Target) -> Key {
        (self.file_id, self.chain[0].clone(), target)
    }

    fn keys(&self) -> Vec<Key> {
        self.keys_around(self.chain.len())
    }

    /// Where the imports of the type named by the first `depth` names are.
    fn keys_around(&self, depth: usize) -> Vec<Key> {
        let chain = &self.chain[..depth];
        let len = path_len(self.package.as_deref().unwrap_or_default(), chain);
        let mut keys = vec![self.key(Target::Renamed(len))];
        if let Some(name) = chain.last() {
            keys.push(self.key(Target::Plain(len, name.clone())));
            keys.push(self.key(Target::Named(name.clone())));
        }
        if depth == 1 {
            keys.push(self.key(Target::Outermost));
        }
        keys
    }

    /// Where the imports of its member are.
    fn member_keys(&self) -> [Key; 2] {
        let package = self.package.as_deref().unwrap_or_default();
        [
            self.key(Target::Member(path_len(package, &self.chain))),
            self.key(Target::AnyMember),
        ]
    }
}

impl Declared {
    fn holds(&self, line: u32) -> bool {
        self.line <= line && self.end_line.is_none_or(|end| line <= end)
    }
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
        let declarations = self.declarations(file_id)?;
        let around = declarations
            .by_id
            .iter()
            .filter(|(_, at)| {
                let ty = &declarations.types[**at];
                ty.name == owner && ty.holds(hit.line)
            })
            .max_by_key(|(_, at)| **at);
        if let Some((id, _)) = around {
            return if seen.insert(*id) {
                self.declared(file_id, *id)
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
        let declarations = self.declarations(file_id)?;
        let Some(ty) = declarations
            .by_id
            .get(&id)
            .map(|at| &declarations.types[*at])
        else {
            return Ok(None);
        };
        Ok(Some(Type {
            file_id,
            package: self.file(file_id)?.package.clone(),
            chain: ty.chain.clone(),
            lines: ty.end_line.map(|end| (ty.line, end)),
        }))
    }

    fn declares_member(&self, ty: &Type) -> bool {
        let Some(name) = ty.chain.last() else {
            return false;
        };
        self.overrides
            .get(&(ty.file_id, name.clone()))
            .is_some_and(|lines| lines.iter().any(|line| ty.holds(*line)))
    }

    fn declarations(&mut self, file_id: i64) -> Result<Rc<Declarations>> {
        if let Some(declarations) = self.declarations.get(&file_id) {
            return Ok(Rc::clone(declarations));
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, name, parent, line, end_line FROM symbols
             WHERE file_id = ?1
               AND kind IN ('class', 'interface', 'enum', 'struct', 'trait', 'type_alias')
             ORDER BY line, column",
        )?;
        let mut rows = stmt.query([file_id])?;
        let mut found = Declarations::default();
        // The types around the current one, outermost first.
        let mut around: Vec<usize> = Vec::new();
        while let Some(row) = rows.next()? {
            let (name, parent): (String, Option<String>) = (row.get(1)?, row.get(2)?);
            let line = row.get(3)?;
            while around.pop_if(|at| !found.types[*at].holds(line)).is_some() {}
            let outer = around
                .iter()
                .rev()
                .map(|at| &found.types[*at])
                .find(|ty| parent.as_ref() == Some(&ty.name));
            let mut chain = outer.map_or_else(Vec::new, |ty| ty.chain.clone());
            chain.push(name.clone());
            let at = found.types.len();
            let same = found.by_outermost.entry(chain[0].clone()).or_default();
            same.push(at);
            found.by_id.insert(row.get(0)?, at);
            found.types.push(Declared {
                name,
                line,
                end_line: row.get(4)?,
                chain,
            });
            around.push(at);
        }
        let found = Rc::new(found);
        self.declarations.insert(file_id, Rc::clone(&found));
        Ok(found)
    }

    /// The types that extend or implement `name`, by file.
    ///
    /// This runs once for each name, so it has to start from the index by name.
    /// Left to choose, the planner reads every type or every supertype of the
    /// project in some of them: `CROSS JOIN` fixes the order of the tables, and
    /// `+r.kind` rules out the index by kind.
    fn subtypes(&mut self, name: &str) -> Result<Rc<HashMap<i64, Vec<i64>>>> {
        if let Some(subtypes) = self.subtypes.get(name) {
            return Ok(Rc::clone(subtypes));
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT s.file_id, s.id FROM relations r
             CROSS JOIN symbols s ON s.id = r.from_symbol_id
             CROSS JOIN files f ON f.id = s.file_id
             WHERE r.to_name = ?1 AND +r.kind IN ('extends', 'implements')
               AND f.language IN ('java', 'kotlin')",
        )?;
        let mut rows = stmt.query([name])?;
        let mut subtypes: HashMap<i64, Vec<i64>> = HashMap::new();
        while let Some(row) = rows.next()? {
            subtypes.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
        let subtypes = Rc::new(subtypes);
        self.subtypes.insert(name.to_string(), Rc::clone(&subtypes));
        Ok(subtypes)
    }

    /// Files the imports through the outermost type of `ty` under what they
    /// name in its file, once for all the types in there.
    fn file_imports(&mut self, ty: &Type, member: &str) -> Result<()> {
        let first = &ty.chain[0];
        let Some(segment) = ty.segment() else {
            return Ok(());
        };
        if !self.filed.insert((ty.file_id, first.clone())) {
            return Ok(());
        }
        if !self.type_imports.contains_key(first) {
            let mut through = imports(self.conn, first, false)?;
            let through = through.remove(first).unwrap_or_default();
            self.type_imports.insert(first.clone(), through);
        }
        let package = ty.package.as_deref().unwrap_or_default();
        let declarations = self.declarations(ty.file_id)?;
        let mut names = HashSet::new();
        let mut paths = HashSet::new();
        let mut lens = HashSet::new();
        let inside = declarations.by_outermost.get(first);
        for at in inside.into_iter().flatten() {
            let ty = &declarations.types[*at];
            let len = path_len(package, &ty.chain);
            names.insert(ty.name.as_str());
            paths.insert((len, ty.name.as_str()));
            lens.insert(len);
        }
        let of_type = |import: &Import| {
            let bound = import.bound.as_str();
            let len = import.path_len(false);
            if let Some(len) = len.filter(|len| paths.contains(&(*len, bound))) {
                return vec![Target::Plain(len, bound.to_string())];
            }
            let renamed = len.and_then(|len| len.checked_sub(" as ".len() + bound.len()));
            if let Some(len) = renamed.filter(|len| !import.java && lens.contains(len)) {
                return vec![Target::Renamed(len)];
            }
            // An unusual spelling, or a constant of the outermost type.
            let named = Target::Named(bound.to_string());
            match (names.contains(bound), import.java) {
                (true, true) => vec![named],
                (true, false) => vec![named, Target::Outermost],
                (false, _) => vec![Target::Outermost],
            }
        };
        let of_member = |import: &Import| {
            let len = import.path_len(true);
            let len = len.and_then(|len| len.checked_sub(1 + member.len()));
            len.filter(|len| lens.contains(len))
                .map_or(Target::AnyMember, Target::Member)
        };
        let types = self.type_imports.get(first).and_then(|i| i.get(segment));
        let members = self.member_imports.get(first).and_then(|i| i.get(segment));
        let filed = types
            .into_iter()
            .flatten()
            .flat_map(|import| of_type(import).into_iter().map(move |to| (to, import)))
            .chain(
                members
                    .into_iter()
                    .flatten()
                    .map(|import| (of_member(import), import)),
            );
        for (target, import) in filed {
            self.importers
                .entry((ty.file_id, first.clone(), target))
                .or_default()
                .insert((import.file_id, import.bound.clone()));
        }
        Ok(())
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
            "SELECT to_name, module, line, column FROM relations
             WHERE from_symbol_id = (SELECT MIN(id) FROM symbols WHERE file_id = ?1)
               AND kind = 'imports'",
        )?;
        let mut rows = stmt.query([file_id])?;
        let mut bound = HashMap::new();
        let mut of_types = HashSet::new();
        while let Some(row) = rows.next()? {
            let at: (u32, u32) = (row.get(2)?, row.get(3)?);
            if row.get::<_, Option<String>>(1)?.is_some() {
                of_types.insert(at);
            } else {
                bound.insert(row.get::<_, String>(0)?, at);
            }
        }
        let file = Rc::new(File {
            java,
            package: package(self.conn, file_id)?,
            wildcard: bound.values().any(|at| !of_types.contains(at)),
            bound: bound.into_keys().collect(),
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
            "SELECT DISTINCT s.file_id FROM symbols s CROSS JOIN files f ON f.id = s.file_id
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

    /// Whether a file that does not import one of `named` still sees it by its
    /// name. Only the types that something in the file points to are tried.
    fn sight(&mut self, written: &Written, named: &Named) -> Result<Sight> {
        let (file_id, name) = written;
        if named.files.contains(file_id) {
            return Ok(Sight::Yes);
        }
        let file = self.file(*file_id)?;
        if file.bound.contains(name) {
            return Ok(Sight::No);
        }
        let of_package = named.by_package.get(&file.package.as_deref());
        let pointed = file.bound.iter().flat_map(|bound| {
            let segment = named.by_segment.get(bound.as_str());
            segment
                .into_iter()
                .chain(named.by_outer.get(bound.as_str()))
        });
        for ty in of_package.into_iter().chain(pointed).flatten() {
            if self.sees(*file_id, &file, ty)? == Sight::Yes {
                return Ok(Sight::Yes);
            }
        }
        if !file.wildcard {
            for ty in named.chains.values() {
                if self.sees(*file_id, &file, ty)? != Sight::No {
                    return Ok(Sight::InFull);
                }
            }
        }
        Ok(Sight::No)
    }

    /// Whether the file's package, a wildcard or a type around it makes `ty`
    /// visible, or nothing else explains its name.
    fn sees(&mut self, file_id: i64, file: &File, ty: &Type) -> Result<Sight> {
        for depth in (1..ty.chain.len()).rev() {
            let outer = &ty.chain[depth - 1];
            if file.bound.contains(outer) {
                let written = (file_id, outer.clone());
                let imported = ty.keys_around(depth).iter().any(|key| {
                    let importers = self.importers.get(key);
                    importers.is_some_and(|files| files.contains(&written))
                });
                return Ok(if imported { Sight::Yes } else { Sight::No });
            }
        }
        if file.package == ty.package {
            return Ok(Sight::Yes);
        }
        let first = &ty.chain[0];
        if self.declaring(first)?.contains(&file.package) {
            return Ok(Sight::No);
        }
        Ok(
            if ty
                .segment()
                .is_some_and(|segment| file.bound.contains(segment))
            {
                Sight::Yes
            } else if file.wildcard || is_default(first, file.java) {
                Sight::No
            } else {
                Sight::InFull
            },
        )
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
