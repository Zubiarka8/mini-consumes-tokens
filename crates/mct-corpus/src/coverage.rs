//! Indexing coverage check: a small source file per construct family, and a
//! TOON manifest listing what the parser must extract from it.
//!
//! Layout, in a language crate:
//!
//! ```text
//! tests/coverage/
//!   expected.toon     what must be indexed (and what must not)
//!   <any sources>     the files the manifest names, paths relative to here
//! ```
//!
//! `expected.toon` holds up to six tabular arrays, each optional:
//!
//! ```text
//! symbols[2]{file,name,kind,parent}:
//!   shapes.py,Shape,class,
//!   shapes.py,area,method,Shape
//! relations[1]{file,from,kind,to}:
//!   shapes.py,Square,extends,Shape
//! details[1]{file,name,params,returns}:
//!   shapes.py,area,self,float
//! routes[1]{file,symbol,role,value}:
//!   app.py,index,declares,GET /
//! entry_points[1]{file,symbol,framework}:
//!   app.py,index,flask
//! absent[1]{file,name}:
//!   shapes.py,total
//! ```
//!
//! An empty `parent` means a top-level symbol. `kind` uses the names the
//! index stores (`function`, `type_alias`, `calls`…). `params` lists the
//! parameter names in order, separated by `|` (`self` included, `_` for an
//! unnamed one), and is empty for a symbol with no parameters; `returns` is
//! the return type as written, empty for none. A cell holding a comma is
//! written in double quotes, with `\"` for a quote inside it.
//!
//! [`check`] prints one line per expected row, `ok` or `MISSING` with what
//! the parser produced instead, then the symbols the manifest does not list,
//! and fails when any row is missing.
//!
//! [`check_dead_code`] does the same for unused code: it indexes the small
//! project in `tests/unused/` and compares the dead-code candidates with
//! its `expected.toon`, which holds two tables:
//!
//! ```text
//! dead[1]{file,name}:
//!   lib.py,never_called
//! alive[1]{file,name}:
//!   lib.py,called_once
//! ```
//!
//! A `dead` row must be reported unused, an `alive` row must not, and every
//! other candidate is printed as `extra`.
//!
//! [`check_duplicates`] does the same for duplicate code over
//! `tests/duplicates/`: each `clones` group must come out as exactly one
//! duplicate group, a `distinct` name must be in none, and no function may
//! be skipped (a skip means the token source's callable span does not match
//! the indexed symbol):
//!
//! ```text
//! clones[2]{group,file,name}:
//!   1,a.py,total
//!   1,b.py,sum_all
//! distinct[1]{file,name}:
//!   a.py,average
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use mct_core::{
    JoinRole, LanguageParser, ParsedFile, SourceFile, SymbolRecord, TokenSource,
    TokenSourceRegistry,
};

use crate::{kind_str, open_fixture_indexed, open_fixture_indexed_with, relation_str};

/// One tabular array of the manifest: its column names and rows.
#[derive(Debug, Default)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    fn cell<'a>(&self, row: &'a [String], column: &str) -> &'a str {
        let at = self
            .columns
            .iter()
            .position(|c| c == column)
            .unwrap_or_else(|| panic!("table has no `{column}` column"));
        &row[at]
    }
}

/// Parses the tabular subset of TOON the manifest uses: `name[N]{a,b}:`
/// headers followed by indented, comma-separated rows.
pub fn parse_toon(text: &str) -> BTreeMap<String, Table> {
    let mut tables = BTreeMap::new();
    let mut current: Option<(String, usize, Table)> = None;
    let finish = |entry: Option<(String, usize, Table)>, tables: &mut BTreeMap<String, Table>| {
        if let Some((name, declared, table)) = entry {
            assert_eq!(
                table.rows.len(),
                declared,
                "`{name}` declares {declared} rows"
            );
            tables.insert(name, table);
        }
    };
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(' ') {
            let (_, _, table) = current
                .as_mut()
                .unwrap_or_else(|| panic!("line {}: row outside a table", number + 1));
            let row = split_row(line.trim());
            assert_eq!(
                row.len(),
                table.columns.len(),
                "line {}: expected {} cells",
                number + 1,
                table.columns.len()
            );
            table.rows.push(row);
            continue;
        }
        finish(current.take(), &mut tables);
        let header = line
            .strip_suffix(':')
            .unwrap_or_else(|| panic!("line {}: header must end with `:`", number + 1));
        let (name, rest) = header.split_once('[').expect("header has `[N]`");
        let (count, rest) = rest.split_once(']').expect("header has `[N]`");
        let columns = rest
            .strip_prefix('{')
            .and_then(|r| r.strip_suffix('}'))
            .expect("header has `{columns}`");
        current = Some((
            name.to_string(),
            count.parse().expect("row count is a number"),
            Table {
                columns: columns.split(',').map(str::to_string).collect(),
                rows: Vec::new(),
            },
        ));
    }
    finish(current, &mut tables);
    tables
}

fn split_row(line: &str) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if quoted => {
                if let Some(next) = chars.next() {
                    cells.last_mut().expect("one cell").push(next);
                }
            }
            '"' => quoted = !quoted,
            ',' if !quoted => cells.push(String::new()),
            _ => cells.last_mut().expect("one cell").push(ch),
        }
    }
    cells
}

/// Parses every file the manifest at `<crate_dir>/tests/coverage/` names,
/// compares the result with it, and panics listing each missing row.
pub fn check(parser: &dyn LanguageParser, crate_dir: &str) {
    let report = compare(parser, &Path::new(crate_dir).join("tests/coverage"));
    println!("{}", report.text);
    assert!(
        report.missing == 0,
        "{} expected row(s) not indexed:\n{}",
        report.missing,
        report.text
    );
}

/// Indexes `<crate_dir>/tests/unused/` with `parser` alone, compares the
/// dead-code candidates with its `expected.toon`, and panics listing each
/// row that disagrees.
pub fn check_dead_code(parser: Arc<dyn LanguageParser>, crate_dir: &str) {
    check_dead_code_with(vec![parser], crate_dir);
}

/// [`check_dead_code`] with several parsers, for a fixture whose uses cross
/// languages.
pub fn check_dead_code_with(parsers: Vec<Arc<dyn LanguageParser>>, crate_dir: &str) {
    let dir = Path::new(crate_dir).join("tests/unused");
    let manifest = std::fs::read_to_string(dir.join("expected.toon"))
        .unwrap_or_else(|e| panic!("{}: {e}", dir.join("expected.toon").display()));
    let tables = parse_toon(&manifest);
    let index = open_fixture_indexed_with(&dir, parsers);
    let candidates: Vec<(String, String)> =
        mct_index::find_dead_code_candidates(&index, None, None)
            .unwrap()
            .into_iter()
            .map(|e| (e.relative_path, e.name))
            .collect();
    let mut text = String::new();
    let mut missing = 0;
    let mut listed = Vec::new();
    for (section, want_dead) in [("dead", true), ("alive", false)] {
        let Some(table) = tables.get(section) else {
            continue;
        };
        let _ = writeln!(text, "== {section}");
        for row in &table.rows {
            let (file, name) = (table.cell(row, "file"), table.cell(row, "name"));
            listed.push((file.to_string(), name.to_string()));
            let is_dead = candidates.iter().any(|(f, n)| f == file && n == name);
            let verdict = if is_dead == want_dead {
                "ok     "
            } else {
                "MISSING"
            };
            if is_dead != want_dead {
                missing += 1;
            }
            let state = if is_dead {
                "reported unused"
            } else {
                "not reported"
            };
            let _ = writeln!(text, "  {verdict}  {file}: {name} ({state})");
        }
    }
    let _ = writeln!(text, "== reported unused but not listed");
    for (file, name) in &candidates {
        if !listed.iter().any(|(f, n)| f == file && n == name) {
            let _ = writeln!(text, "  extra    {file}: {name}");
        }
    }
    let _ = writeln!(text, "== {missing} missing");
    println!("{text}");
    assert!(missing == 0, "{missing} dead-code row(s) disagree:\n{text}");
}

/// Thresholds for `tests/duplicates/`: small enough for short fixture
/// functions, large enough that a one-line helper is never a clone.
const FIXTURE_MIN_LINES: usize = 4;
const FIXTURE_MIN_TOKENS: usize = 20;

/// Indexes `<crate_dir>/tests/duplicates/` with `parser`, runs duplicate
/// detection with `tokens`, compares the groups with its `expected.toon`,
/// and panics listing each row that disagrees.
pub fn check_duplicates(
    parser: Arc<dyn LanguageParser>,
    tokens: Arc<dyn TokenSource>,
    crate_dir: &str,
) {
    let dir = Path::new(crate_dir).join("tests/duplicates");
    let manifest = std::fs::read_to_string(dir.join("expected.toon"))
        .unwrap_or_else(|e| panic!("{}: {e}", dir.join("expected.toon").display()));
    let tables = parse_toon(&manifest);
    let index = open_fixture_indexed(&dir, parser);
    let mut sources = TokenSourceRegistry::new();
    sources.register(tokens);
    let report = mct_index::find_duplicate_groups(
        &index,
        &sources,
        mct_index::DuplicateOptions {
            min_lines: FIXTURE_MIN_LINES,
            min_tokens: FIXTURE_MIN_TOKENS,
            ..mct_index::DuplicateOptions::default()
        },
    )
    .unwrap();
    let groups: Vec<Vec<(String, String)>> = report
        .groups
        .iter()
        .map(|g| {
            let mut members: Vec<(String, String)> = g
                .members
                .iter()
                .map(|m| (m.path.clone(), m.symbol_name.clone()))
                .collect();
            members.sort();
            members
        })
        .collect();
    let mut text = String::new();
    let mut missing = 0;
    let mut expected: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
    if let Some(table) = tables.get("clones") {
        for row in &table.rows {
            expected.entry(table.cell(row, "group")).or_default().push((
                table.cell(row, "file").to_string(),
                table.cell(row, "name").to_string(),
            ));
        }
    }
    let _ = writeln!(text, "== clones");
    for (id, members) in &mut expected {
        members.sort();
        let found = groups.contains(members);
        if !found {
            missing += 1;
        }
        let verdict = if found { "ok     " } else { "MISSING" };
        let names: Vec<String> = members.iter().map(|(f, n)| format!("{f}:{n}")).collect();
        let _ = writeln!(text, "  {verdict}  group {id}: {}", names.join(", "));
    }
    let _ = writeln!(text, "== distinct");
    if let Some(table) = tables.get("distinct") {
        for row in &table.rows {
            let member = (
                table.cell(row, "file").to_string(),
                table.cell(row, "name").to_string(),
            );
            let grouped = groups.iter().any(|g| g.contains(&member));
            if grouped {
                missing += 1;
            }
            let verdict = if grouped { "MISSING" } else { "ok     " };
            let _ = writeln!(text, "  {verdict}  {}: {}", member.0, member.1);
        }
    }
    let _ = writeln!(text, "== groups not listed");
    for group in &groups {
        if !expected.values().any(|e| e == group) {
            let names: Vec<String> = group.iter().map(|(f, n)| format!("{f}:{n}")).collect();
            let _ = writeln!(text, "  extra    {}", names.join(", "));
        }
    }
    let _ = writeln!(text, "== skipped");
    for skip in &report.skipped {
        missing += 1;
        let _ = writeln!(
            text,
            "  MISSING  {}:{} {} ({:?}: {})",
            skip.path, skip.start_line, skip.symbol_name, skip.reason, skip.detail
        );
    }
    let _ = writeln!(text, "== {missing} missing");
    println!("{text}");
    assert!(missing == 0, "{missing} duplicate row(s) disagree:\n{text}");
}

/// What [`compare`] found: the printed report and how many rows failed.
pub struct Report {
    pub text: String,
    pub missing: usize,
}

/// The comparison behind [`check`], without the assertion.
pub fn compare(parser: &dyn LanguageParser, dir: &Path) -> Report {
    let manifest = std::fs::read_to_string(dir.join("expected.toon"))
        .unwrap_or_else(|e| panic!("{}: {e}", dir.join("expected.toon").display()));
    let tables = parse_toon(&manifest);
    let mut files = BTreeMap::new();
    for table in tables.values() {
        for row in &table.rows {
            let file = table.cell(row, "file").to_string();
            files
                .entry(file.clone())
                .or_insert_with(|| parse(parser, dir, &file));
        }
    }
    let mut report = Report {
        text: String::new(),
        missing: 0,
    };
    let mut listed: Vec<(String, String)> = Vec::new();
    for (section, table) in &tables {
        let _ = writeln!(report.text, "== {section}");
        for row in &table.rows {
            let file = table.cell(row, "file");
            let parsed = &files[file];
            let (label, found) = match section.as_str() {
                "symbols" => {
                    let name = table.cell(row, "name");
                    listed.push((file.to_string(), name.to_string()));
                    check_symbol(
                        parsed,
                        name,
                        table.cell(row, "kind"),
                        table.cell(row, "parent"),
                    )
                }
                "relations" => check_relation(
                    parsed,
                    table.cell(row, "from"),
                    table.cell(row, "kind"),
                    table.cell(row, "to"),
                ),
                "details" => check_detail(
                    parsed,
                    table.cell(row, "name"),
                    table.cell(row, "params"),
                    table.cell(row, "returns"),
                ),
                "routes" => check_route(
                    parsed,
                    table.cell(row, "symbol"),
                    table.cell(row, "role"),
                    table.cell(row, "value"),
                ),
                "entry_points" => check_entry_point(
                    parsed,
                    table.cell(row, "symbol"),
                    table.cell(row, "framework"),
                ),
                "absent" => {
                    let name = table.cell(row, "name");
                    let hits = symbols(parsed, name);
                    (
                        format!("{name} is not a symbol"),
                        Err(hits
                            .iter()
                            .map(|s| describe(s))
                            .collect::<Vec<_>>()
                            .join("; ")),
                    )
                }
                other => panic!("unknown table `{other}`"),
            };
            let found = match (section.as_str(), found) {
                ("absent", Err(got)) if got.is_empty() => Ok(()),
                (_, found) => found,
            };
            match found {
                Ok(()) => {
                    let _ = writeln!(report.text, "  ok       {file}: {label}");
                }
                Err(got) => {
                    report.missing += 1;
                    let _ = writeln!(report.text, "  MISSING  {file}: {label} (got: {got})");
                }
            }
        }
    }
    let _ = writeln!(report.text, "== indexed but not listed");
    for (file, parsed) in &files {
        for s in &parsed.symbols {
            if !listed.iter().any(|(f, n)| f == file && *n == s.name) {
                let _ = writeln!(report.text, "  extra    {file}: {}", describe(s));
            }
        }
    }
    let _ = writeln!(report.text, "== {} missing", report.missing);
    report
}

fn parse(parser: &dyn LanguageParser, dir: &Path, file: &str) -> ParsedFile {
    let contents =
        std::fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    parser
        .parse(&SourceFile {
            relative_path: file.to_string(),
            contents,
        })
        .unwrap_or_else(|e| panic!("{file} should parse: {e:?}"))
}

type Found = (String, Result<(), String>);

fn symbols<'a>(parsed: &'a ParsedFile, name: &str) -> Vec<&'a SymbolRecord> {
    parsed.symbols.iter().filter(|s| s.name == name).collect()
}

fn describe(s: &SymbolRecord) -> String {
    match &s.parent {
        Some(parent) => format!("{} {} in {parent}", kind_str(s.kind), s.name),
        None => format!("{} {}", kind_str(s.kind), s.name),
    }
}

fn describe_all(hits: &[&SymbolRecord]) -> String {
    if hits.is_empty() {
        return "nothing".to_string();
    }
    hits.iter()
        .map(|s| describe(s))
        .collect::<Vec<_>>()
        .join("; ")
}

fn check_symbol(parsed: &ParsedFile, name: &str, kind: &str, parent: &str) -> Found {
    let label = if parent.is_empty() {
        format!("{kind} {name}")
    } else {
        format!("{kind} {name} in {parent}")
    };
    let hits = symbols(parsed, name);
    let ok = hits
        .iter()
        .any(|s| kind_str(s.kind) == kind && s.parent.as_deref().unwrap_or_default() == parent);
    (label, if ok { Ok(()) } else { Err(describe_all(&hits)) })
}

fn check_relation(parsed: &ParsedFile, from: &str, kind: &str, to: &str) -> Found {
    let label = format!("{from} {kind} {to}");
    let named = |id| {
        parsed
            .symbols
            .iter()
            .find(|s| s.id == id)
            .map_or("?", |s| s.name.as_str())
    };
    let same: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| relation_str(r.kind) == kind && r.to_name == to)
        .collect();
    let ok = same.iter().any(|r| named(r.from) == from);
    let got = if same.is_empty() {
        "nothing".to_string()
    } else {
        same.iter()
            .map(|r| format!("from {}", named(r.from)))
            .collect::<Vec<_>>()
            .join("; ")
    };
    (label, if ok { Ok(()) } else { Err(got) })
}

fn check_detail(parsed: &ParsedFile, name: &str, params: &str, returns: &str) -> Found {
    let label = format!(
        "{name}({params}) -> {}",
        if returns.is_empty() { "()" } else { returns }
    );
    let ids: Vec<_> = symbols(parsed, name).iter().map(|s| s.id).collect();
    let details: Vec<_> = parsed
        .symbol_details
        .iter()
        .filter(|d| ids.contains(&d.symbol))
        .collect();
    let shown = |d: &&mct_core::SymbolDetail| {
        let names = d
            .parameters
            .iter()
            .map(|p| p.name.as_deref().unwrap_or("_"))
            .collect::<Vec<_>>()
            .join("|");
        let ret = d.return_type.as_ref().map_or("", |t| t.text.as_str());
        let known = if d.parameters_known {
            ""
        } else {
            " (params unknown)"
        };
        format!("({names}) -> {ret}{known}")
    };
    let ok = details
        .iter()
        .any(|d| d.parameters_known && shown(d) == format!("({params}) -> {returns}"));
    let got = if details.is_empty() {
        "no details".to_string()
    } else {
        details.iter().map(shown).collect::<Vec<_>>().join("; ")
    };
    (label, if ok { Ok(()) } else { Err(got) })
}

fn check_route(parsed: &ParsedFile, symbol: &str, role: &str, value: &str) -> Found {
    let label = format!("{symbol} {role} {value}");
    let role_str = |r: JoinRole| match r {
        JoinRole::Declares => "declares",
        JoinRole::Uses => "uses",
    };
    let named = |id| {
        parsed
            .symbols
            .iter()
            .find(|s| s.id == id)
            .map_or("?", |s| s.name.as_str())
    };
    let ok = parsed
        .join_points
        .iter()
        .any(|j| named(j.symbol) == symbol && role_str(j.role) == role && j.value == value);
    let got = parsed
        .join_points
        .iter()
        .map(|j| format!("{} {} {}", named(j.symbol), role_str(j.role), j.value))
        .collect::<Vec<_>>()
        .join("; ");
    (label, if ok { Ok(()) } else { Err(got) })
}

fn check_entry_point(parsed: &ParsedFile, symbol: &str, framework: &str) -> Found {
    let label = format!("{symbol} loaded by {framework}");
    let named = |id| {
        parsed
            .symbols
            .iter()
            .find(|s| s.id == id)
            .map_or("?", |s| s.name.as_str())
    };
    let ok = parsed
        .entry_points
        .iter()
        .any(|e| named(e.symbol) == symbol && e.framework == framework);
    let got = parsed
        .entry_points
        .iter()
        .map(|e| format!("{} {}", named(e.symbol), e.framework))
        .collect::<Vec<_>>()
        .join("; ");
    (label, if ok { Ok(()) } else { Err(got) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tables_with_empty_and_quoted_cells() {
        let tables = parse_toon(
            "symbols[2]{file,name,kind,parent}:\n  a.py,f,function,\n  a.py,\"g,h\",method,C\nabsent[0]{file,name}:\n",
        );
        let symbols = &tables["symbols"];
        assert_eq!(symbols.rows[0], ["a.py", "f", "function", ""]);
        assert_eq!(symbols.rows[1][1], "g,h");
        assert!(tables["absent"].rows.is_empty());
    }

    #[test]
    fn a_backslash_escapes_a_quote_inside_a_quoted_cell() {
        let tables = parse_toon("details[1]{file,name}:\n  a.py,\"\\\"A\\\"\"\n");
        assert_eq!(tables["details"].rows[0][1], "\"A\"");
    }

    #[test]
    #[should_panic(expected = "declares 2 rows")]
    fn a_wrong_row_count_is_rejected() {
        parse_toon("absent[2]{file,name}:\n  a.py,x\n");
    }
}
