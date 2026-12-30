//! The stored `relation_candidates` table must equal the oracle view
//! `relation_candidates_view` (ADR-056) after every kind of reindex.
//!
//! A toy parser (`def NAME [in PARENT] [extends SUPER] [calls TARGET [q=Q]
//! [path=P] [lang=L] [mod=M] [tm=T] [inc=I] [web=W] [member] [ext]]` or
//! `mod NAME [aka ALIAS]` or `var NAME in PARENT`, one symbol per line) is run
//! over random projects. Each step changes one thing (add, edit, delete or
//! rename a file, edit a Cargo manifest), reindexes by full walk or by path,
//! and compares the table with the view.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "common/scratch_dir.rs"]
mod scratch_dir;
use scratch_dir::scratch_dir;

use mct_core::{
    Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolAlias,
    SymbolKind, SymbolRecord, SymbolRelation,
};
use mct_index::{ExcludeSet, Index};

struct FakeParser {
    language: &'static str,
    extensions: &'static [&'static str],
}

impl mct_core::LanguageParser for FakeParser {
    fn language_id(&self) -> &'static str {
        self.language
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        self.extensions
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parsed = ParsedFile::default();
        for (line_no, line) in file.contents.lines().enumerate() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let Some((&"mod", rest)) = words.split_first() {
                let id = parsed.symbols.len() as u32;
                parsed.symbols.push(SymbolRecord {
                    id,
                    name: rest[0].to_string(),
                    kind: SymbolKind::Module,
                    location: Location {
                        line: line_no as u32 + 1,
                        column: 1,
                        byte_len: line.len() as u32,
                        end_line: Some(line_no as u32 + 1),
                    },
                    parent: None,
                    level: None,
                });
                if let Some(alias) = rest.get(2) {
                    parsed.symbol_aliases.push(SymbolAlias {
                        symbol: id,
                        name: alias.to_string(),
                    });
                }
                continue;
            }
            if let Some((&"var", rest)) = words.split_first() {
                parsed.symbols.push(SymbolRecord {
                    id: parsed.symbols.len() as u32,
                    name: rest[0].to_string(),
                    kind: SymbolKind::Variable,
                    location: Location {
                        line: line_no as u32 + 1,
                        column: 1,
                        byte_len: line.len() as u32,
                        end_line: Some(line_no as u32 + 1),
                    },
                    parent: Some(rest[2].to_string()),
                    level: None,
                });
                continue;
            }
            let Some((&"def", rest)) = words.split_first() else {
                continue;
            };
            let location = Location {
                line: line_no as u32 + 1,
                column: 1,
                byte_len: line.len() as u32,
                end_line: Some(line_no as u32 + 1),
            };
            let id = parsed.symbols.len() as u32;
            let parent = (rest.get(1) == Some(&"in")).then(|| rest[2].to_string());
            parsed.symbols.push(SymbolRecord {
                id,
                name: rest[0].to_string(),
                kind: if parent.is_some() {
                    SymbolKind::Method
                } else {
                    SymbolKind::Function
                },
                location,
                parent,
                level: None,
            });
            let relation_location = Location {
                end_line: None,
                ..location
            };
            if let Some(at) = rest.iter().position(|w| *w == "extends") {
                parsed.relation_targets.push(RelationTarget {
                    relation: parsed.relations.len(),
                    ..Default::default()
                });
                parsed.relations.push(SymbolRelation {
                    from: id,
                    kind: RelationKind::Extends,
                    to_name: rest[at + 1].to_string(),
                    location: relation_location,
                });
            }
            let Some(at) = rest.iter().position(|w| *w == "calls") else {
                continue;
            };
            let mut target = RelationTarget {
                relation: parsed.relations.len(),
                ..Default::default()
            };
            for word in &rest[at + 2..] {
                match word.split_once('=') {
                    Some(("q", v)) => target.qualifier = Some(v.to_string()),
                    Some(("path", v)) => target.path = Some(v.to_string()),
                    Some(("lang", v)) => target.language = Some(v.to_string()),
                    Some(("mod", v)) => target.module = Some(v.to_string()),
                    Some(("tm", v)) => target.target_module = Some(v.to_string()),
                    Some(("inc", v)) => target.include_spec = Some(v.to_string()),
                    Some(("web", v)) => target.web_app = Some(v.to_string()),
                    _ if *word == "member" => target.member = true,
                    _ if *word == "ext" => target.external = true,
                    _ => {}
                }
            }
            parsed.relation_targets.push(target);
            parsed.relations.push(SymbolRelation {
                from: id,
                kind: RelationKind::Calls,
                to_name: rest[at + 1].to_string(),
                location: relation_location,
            });
        }
        Ok(parsed)
    }
}

fn registry() -> mct_core::LanguageRegistry {
    let mut registry = mct_core::LanguageRegistry::new();
    for (language, extensions) in [
        ("alpha", &["a"][..]),
        ("beta", &["b"][..]),
        ("rust", &["rs"][..]),
        ("javascript_typescript", &["js"][..]),
    ] {
        registry.register(Arc::new(FakeParser {
            language,
            extensions,
        }));
    }
    registry
}

/// xorshift: a seed gives one project history, so a failure is reproducible.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const NAMES: [&str; 6] = ["new", "run", "Shape", "Base", "Mid", "Leaf"];
const PARENTS: [&str; 4] = ["Shape", "Base", "Mid", "Leaf"];
const FILES: [&str; 9] = [
    "a/one.a",
    "a/two.a",
    "b/one.b",
    "b/two.b",
    "pkg1/src/lib.rs",
    "pkg2/src/lib.rs",
    "app/src/main.rs",
    "a/sub/deep.a",
    "a/svelte.config.js",
];
const MODULES: [&str; 3] = ["one", "pkg_one", "two"];
const MODULE_SYMBOLS: [&str; 2] = ["one", "two"];

fn random_line(rng: &mut Rng) -> String {
    if rng.below(8) == 0 {
        let mut line = format!("mod {}", rng.pick(&MODULE_SYMBOLS));
        if rng.below(3) == 0 {
            line += &format!(" aka {}", rng.pick(&MODULE_SYMBOLS));
        }
        return line;
    }
    if rng.below(12) == 0 {
        return format!("var {} in {}", rng.pick(&NAMES), rng.pick(&PARENTS));
    }
    let mut line = format!("def {}", rng.pick(&NAMES));
    if rng.below(2) == 0 {
        line += &format!(" in {}", rng.pick(&PARENTS));
    }
    if rng.below(4) == 0 {
        line += &format!(" extends {}", rng.pick(&PARENTS));
    }
    if rng.below(3) != 0 {
        line += &format!(" calls {}", rng.pick(&NAMES));
        if rng.below(2) == 0 {
            line += &format!(" q={}", rng.pick(&PARENTS));
        }
        if rng.below(5) == 0 {
            line += &format!(" path={}", rng.pick(&FILES));
        }
        if rng.below(6) == 0 {
            line += &format!(" lang={}", rng.pick(&["alpha", "beta", "rust"]));
        }
        if rng.below(5) == 0 {
            line += &format!(" mod={}", rng.pick(&MODULES));
        }
        if rng.below(3) == 0 {
            line += &format!(" tm={}", rng.pick(&MODULE_SYMBOLS));
        }
        if rng.below(8) == 0 {
            line += &format!(" inc={}", rng.pick(&["one.a", "two.b"]));
        }
        if rng.below(8) == 0 {
            line += &format!(" web={}", rng.pick(&["", "a"]));
        }
        if rng.below(6) == 0 {
            line += " member";
        }
        if rng.below(10) == 0 {
            line += " ext";
        }
    }
    line
}

fn random_contents(rng: &mut Rng) -> String {
    (0..1 + rng.below(6))
        .map(|_| random_line(rng))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn write(root: &Path, path: &str, contents: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn manifest(rng: &mut Rng) -> String {
    format!(
        "[package]\nname = '{}'\nversion = '1'\n",
        rng.pick(&["pkg-one", "two", "pkg_two"])
    )
}

fn assert_equal(index: &Index, seed: u64, step: usize, what: &str) {
    let differences = index.relation_candidate_differences().unwrap();
    assert!(
        differences.is_empty(),
        "seed {seed}, step {step} ({what}): table differs from the view: {differences:?}"
    );
}

fn run_seed(seed: u64, steps: usize) -> usize {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let root = scratch_dir("mct-candidates-table");
    for path in FILES {
        if rng.below(3) != 0 {
            write(&root, path, &random_contents(&mut rng));
        }
    }
    for path in ["pkg1/Cargo.toml", "pkg2/Cargo.toml"] {
        write(&root, path, &manifest(&mut rng));
    }
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    index.reindex(&registry(), false).unwrap();
    assert_equal(&index, seed, 0, "init");

    let mut stored = 0;
    for step in 1..=steps {
        let path = rng.pick(&FILES);
        let mut touched: Vec<PathBuf> = vec![PathBuf::from(path)];
        let what = match rng.below(6) {
            0 | 1 => {
                write(&root, path, &random_contents(&mut rng));
                "write"
            }
            2 => {
                let _ = fs::remove_file(root.join(path));
                "delete"
            }
            3 => {
                // Rename: the same symbols under another path.
                let to = rng.pick(&FILES);
                if let Ok(contents) = fs::read_to_string(root.join(path)) {
                    let _ = fs::remove_file(root.join(path));
                    write(&root, to, &contents);
                    touched.push(PathBuf::from(to));
                }
                "rename"
            }
            4 => {
                let manifest_path = rng.pick(&["pkg1/Cargo.toml", "pkg2/Cargo.toml"]);
                write(&root, manifest_path, &manifest(&mut rng));
                touched = vec![PathBuf::from(manifest_path)];
                "manifest"
            }
            _ => {
                // A one-line edit of an existing file: the common case.
                if let Ok(mut contents) = fs::read_to_string(root.join(path)) {
                    contents += &(random_line(&mut rng) + "\n");
                    write(&root, path, &contents);
                }
                "append"
            }
        };
        if rng.below(2) == 0 {
            index.reindex(&registry(), false).unwrap();
        } else {
            index.reindex_paths(&registry(), &touched).unwrap();
        }
        assert_equal(&index, seed, step, what);
        stored += index
            .find_calls("new")
            .unwrap()
            .iter()
            .map(|hit| index.relation_candidates(hit.relation_id).unwrap().len())
            .sum::<usize>();
    }
    // A reindex that changes nothing leaves the table equal too.
    index.reindex(&registry(), false).unwrap();
    assert_equal(&index, seed, steps + 1, "no-op");
    stored
}

#[test]
fn the_table_equals_the_view_after_every_kind_of_reindex() {
    // `MCT_CANDIDATE_SEEDS` runs more histories than the default, for a
    // longer check after changing the refresh rules.
    let seeds = std::env::var("MCT_CANDIDATE_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let stored: usize = (1..=seeds).map(|seed| run_seed(seed, 25)).sum();
    assert!(
        stored > 0,
        "no seed produced a candidate: the comparison proved nothing"
    );
}

#[test]
fn a_database_without_a_filled_table_is_filled_by_the_next_reindex() {
    let root = scratch_dir("mct-candidates-fill");
    write(&root, "a/one.a", "def run calls get\ndef get\n");
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    index.reindex(&registry(), false).unwrap();
    assert_equal(&index, 0, 0, "first reindex");
    let hits = index.find_calls("run").unwrap();
    assert_eq!(
        index
            .relation_candidates(hits[0].relation_id)
            .unwrap()
            .len(),
        1
    );
}

/// A call `run` qualified by `Shape` reaches `run` declared in `Base` while
/// `Shape extends Base`. The relation's name is not among the names the edit
/// changes, so only its qualifier's chain tells the refresh to look again.
#[test]
fn a_change_to_the_qualifiers_inheritance_changes_the_candidates() {
    let root = scratch_dir("mct-candidates-chain");
    write(&root, "a/base.a", "def run in Base\n");
    write(&root, "a/shape.a", "def Shape extends Base\n");
    write(&root, "a/call.a", "def caller calls run q=Shape\n");
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    index.reindex(&registry(), false).unwrap();
    let relation = |index: &Index| index.find_calls("caller").unwrap()[0].relation_id;
    assert_eq!(
        index.relation_candidates(relation(&index)).unwrap().len(),
        1,
        "the inherited `run` is a candidate"
    );

    write(&root, "a/shape.a", "def Shape\n");
    index
        .reindex_paths(&registry(), &[PathBuf::from("a/shape.a")])
        .unwrap();
    assert_equal(&index, 0, 1, "extends removed");
    assert!(index
        .relation_candidates(relation(&index))
        .unwrap()
        .is_empty());

    write(&root, "a/shape.a", "def Shape extends Mid\n");
    write(&root, "a/mid.a", "def Mid extends Base\n");
    index
        .reindex_paths(
            &registry(),
            &[PathBuf::from("a/shape.a"), PathBuf::from("a/mid.a")],
        )
        .unwrap();
    assert_equal(&index, 0, 2, "extends through a new middle type");
    assert_eq!(
        index.relation_candidates(relation(&index)).unwrap().len(),
        1
    );
}

/// A module answers to its alias as to its name, for a pinned type, for its
/// own member and for a member it inherits from a type of another module.
#[test]
fn a_pinned_module_is_found_by_its_alias_and_followed_when_it_changes() {
    let root = scratch_dir("mct-candidates-alias");
    write(&root, "a/one.a", "mod one\ndef Shape\ndef run in Shape\n");
    write(
        &root,
        "a/two.a",
        "mod long aka two\ndef Shape extends Base\ndef run in Shape\n",
    );
    write(&root, "a/base.a", "mod other\ndef Base\ndef new in Base\n");
    write(
        &root,
        "a/call.a",
        "def ty calls Shape tm=two\ndef own calls run q=Shape tm=two\ndef inherited calls new q=Shape tm=two\n",
    );
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    index.reindex(&registry(), false).unwrap();
    assert_equal(&index, 0, 0, "alias");
    let files = |index: &Index, from: &str| -> Vec<String> {
        index.find_calls(from).unwrap()[0]
            .candidates
            .iter()
            .map(|c| c.relative_path.clone())
            .collect()
    };
    assert_eq!(files(&index, "ty"), ["a/two.a"]);
    assert_eq!(files(&index, "own"), ["a/two.a"]);
    assert_eq!(files(&index, "inherited"), ["a/base.a"]);

    // Only the alias goes: no symbol of the file changes its name.
    write(
        &root,
        "a/two.a",
        "mod long\ndef Shape extends Base\ndef run in Shape\n",
    );
    index
        .reindex_paths(&registry(), &[PathBuf::from("a/two.a")])
        .unwrap();
    assert_equal(&index, 0, 1, "alias removed");
    assert!(files(&index, "ty").is_empty());
    assert!(files(&index, "own").is_empty());
}
