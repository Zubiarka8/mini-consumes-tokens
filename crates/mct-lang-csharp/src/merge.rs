//! One [`ParsedFile`] out of the readings of a file with split `#if` branches
//! (see `conditional`). Offsets are the same in every reading, so what two of
//! them share is found by its position and kept once.

use mct_core::{Location, ParsedFile, RelationKind, SymbolId, SymbolKind, MAX_LITERALS_PER_FILE};
use std::collections::{BTreeMap, HashMap, HashSet};

type SymbolKey = (SymbolKind, String);

pub(crate) struct Merge {
    parsed: ParsedFile,
    /// The byte offset each line starts at.
    lines: Vec<usize>,
    /// The end and the symbol by where it starts.
    starts: HashMap<SymbolKey, BTreeMap<usize, (usize, SymbolId)>>,
    ends: HashMap<(SymbolKey, usize), SymbolId>,
    relations: HashSet<(RelationKind, String, u32, u32)>,
}

impl Merge {
    /// Starts from the main reading, which wins wherever two disagree.
    pub(crate) fn new(source: &str, main: ParsedFile) -> Self {
        let breaks = source.match_indices('\n').map(|(at, _)| at + 1);
        let mut merge = Self {
            parsed: main,
            lines: std::iter::once(0).chain(breaks).collect(),
            starts: HashMap::new(),
            ends: HashMap::new(),
            relations: HashSet::new(),
        };
        merge.register(0, 0);
        merge
    }

    pub(crate) fn finish(self) -> ParsedFile {
        self.parsed
    }

    fn span(&self, location: &Location) -> (usize, usize) {
        let line = self.lines.get(location.line.saturating_sub(1) as usize);
        let start = line.copied().unwrap_or_default() + location.column as usize;
        (start, start + location.byte_len as usize)
    }

    /// Makes the symbols and relations from these positions on known.
    fn register(&mut self, symbol: usize, relation: usize) {
        for index in symbol..self.parsed.symbols.len() {
            let Some(s) = self.parsed.symbols.get(index) else {
                break;
            };
            let (start, end) = self.span(&s.location);
            let (id, key) = (s.id, (s.kind, s.name.clone()));
            // The file's own module, which the readings share anyway, ends
            // where a `namespace X;` does.
            if index > 0 {
                self.ends.entry((key.clone(), end)).or_insert(id);
                let starts = self.starts.entry(key).or_default();
                starts.entry(start).or_insert((end, id));
            }
        }
        self.relations
            .extend(self.parsed.relations.iter().skip(relation).map(|r| {
                (
                    r.kind,
                    r.to_name.clone(),
                    r.location.line,
                    r.location.column,
                )
            }));
    }

    /// The symbol already known for a declaration of a later reading. Two
    /// headers of one body (`public` or `internal`) start apart and end
    /// together. With two closing braces as well they only overlap, which two
    /// declarations never do: one is inside the other or they are apart.
    fn known(&self, key: SymbolKey, start: usize, end: usize) -> Option<SymbolId> {
        let starts = self.starts.get(&key)?;
        let before = starts.range(..=start).next_back();
        if let Some((_, (_, id))) = before.filter(|(known, _)| **known == start) {
            return Some(*id);
        }
        if let Some(id) = self.ends.get(&(key, end)) {
            return Some(*id);
        }
        let (_, (known_end, id)) = before?;
        (start < *known_end && *known_end < end).then_some(*id)
    }

    /// Adds what `other` has and the readings before it do not.
    pub(crate) fn add(&mut self, other: ParsedFile) {
        let first_symbol = self.parsed.symbols.len();
        let first_relation = self.parsed.relations.len();
        let mut next_id = self
            .parsed
            .symbols
            .iter()
            .map(|s| s.id + 1)
            .max()
            .unwrap_or(0);
        let mut ids: HashMap<SymbolId, SymbolId> = HashMap::new();
        let mut added: HashSet<SymbolId> = HashSet::new();
        for (index, mut symbol) in other.symbols.into_iter().enumerate() {
            let (start, end) = self.span(&symbol.location);
            let known = if index == 0 {
                self.parsed.symbols.first().map(|module| module.id)
            } else {
                self.known((symbol.kind, symbol.name.clone()), start, end)
            };
            let id = known.unwrap_or_else(|| {
                next_id += 1;
                added.insert(next_id - 1);
                next_id - 1
            });
            ids.insert(symbol.id, id);
            if known.is_none() {
                symbol.id = id;
                self.parsed.symbols.push(symbol);
            }
        }
        let new_id = |id: SymbolId| ids.get(&id).copied().filter(|id| added.contains(id));

        let mut relations: HashMap<usize, usize> = HashMap::new();
        for (index, mut relation) in other.relations.into_iter().enumerate() {
            let at = relation.location;
            let key = (relation.kind, relation.to_name.clone(), at.line, at.column);
            let Some(from) = ids.get(&relation.from) else {
                continue;
            };
            // A second header makes its own calls from the shared body.
            if added.contains(from) || !self.relations.contains(&key) {
                relation.from = *from;
                relations.insert(index, self.parsed.relations.len());
                self.parsed.relations.push(relation);
            }
        }
        for mut target in other.relation_targets {
            if let Some(relation) = relations.get(&target.relation) {
                target.relation = *relation;
                self.parsed.relation_targets.push(target);
            }
        }
        for mut detail in other.symbol_details {
            if let Some(id) = new_id(detail.symbol) {
                detail.symbol = id;
                self.parsed.symbol_details.push(detail);
            }
        }
        for mut hint in other.entry_points {
            if let Some(id) = new_id(hint.symbol) {
                hint.symbol = id;
                self.parsed.entry_points.push(hint);
            }
        }
        let scoped = other.file_scoped.into_iter().filter_map(new_id);
        self.parsed.file_scoped.extend(scoped);

        let points = self.parsed.join_points.iter();
        let seen: HashSet<_> = points
            .map(|p| (p.value.clone(), p.location.line, p.location.column))
            .collect();
        for mut point in other.join_points {
            let at = point.location;
            if let Some(id) = ids.get(&point.symbol) {
                if !seen.contains(&(point.value.clone(), at.line, at.column)) {
                    point.symbol = *id;
                    self.parsed.join_points.push(point);
                }
            }
        }
        // A type under two `namespace X;` answers to both qualified names.
        let aliases = self.parsed.symbol_aliases.iter();
        let seen: HashSet<_> = aliases.map(|a| (a.symbol, a.name.clone())).collect();
        for mut alias in other.symbol_aliases {
            if let Some(id) = ids.get(&alias.symbol) {
                alias.symbol = *id;
                if !seen.contains(&(alias.symbol, alias.name.clone())) {
                    self.parsed.symbol_aliases.push(alias);
                }
            }
        }
        let literals = self.parsed.literals.iter();
        let seen: HashSet<_> = literals.map(|l| (l.line, l.text.clone())).collect();
        let new = other.literals.into_iter();
        self.parsed
            .literals
            .extend(new.filter(|l| !seen.contains(&(l.line, l.text.clone()))));
        self.parsed.literals.truncate(MAX_LITERALS_PER_FILE);

        self.register(first_symbol, first_relation);
    }
}
