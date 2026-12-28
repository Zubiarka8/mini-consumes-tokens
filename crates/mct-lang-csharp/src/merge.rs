//! One [`ParsedFile`] out of the readings of a file with split `#if` branches
//! (see `conditional`). Offsets are the same in every reading, so what two of
//! them share is found by its position and kept once.

use crate::conditional::{Declared, Failure, Readings};
use crate::overload::{headers, Header};
use mct_core::{
    Location, ParsedFile, RelationKind, SymbolId, SymbolKind, SymbolRecord, MAX_LITERALS_PER_FILE,
};
use std::collections::{BTreeMap, HashMap, HashSet};

type RelationKey = (SymbolId, RelationKind, String, u32, u32);
type PointKey = (SymbolId, String, u32, u32);

/// The readings, one bit each, that have something.
type Seen = u64;

/// Whether a build has something in the declaration a reading has it in.
#[derive(PartialEq)]
enum Owner {
    Valid,
    /// Only builds with an error somewhere in the file.
    Invalid,
    Never,
}

pub(crate) struct Merge<'s> {
    source: &'s str,
    parsed: ParsedFile,
    readings: u32,
    /// The byte offset each line starts at.
    lines: Vec<usize>,
    starts: HashMap<(SymbolKind, String, usize), SymbolId>,
    ends: HashMap<(Header, usize), Vec<SymbolId>>,
    /// The end and the symbol by where it starts.
    ranges: HashMap<Header, BTreeMap<usize, (usize, SymbolId)>>,
    relations: HashMap<RelationKey, Seen>,
    join_points: HashMap<PointKey, Seen>,
}

impl<'s> Merge<'s> {
    pub(crate) fn new(source: &'s str) -> Self {
        let breaks = source.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            source,
            parsed: ParsedFile::default(),
            readings: 0,
            lines: std::iter::once(0).chain(breaks).collect(),
            starts: HashMap::new(),
            ends: HashMap::new(),
            ranges: HashMap::new(),
            relations: HashMap::new(),
            join_points: HashMap::new(),
        }
    }

    /// What the readings have between them, without the calls that no build
    /// makes from the declaration a reading had them in.
    pub(crate) fn finish(mut self, readings: &Readings) -> Result<ParsedFile, Failure> {
        if readings.agree() {
            return Ok(self.parsed);
        }
        let symbols = self.parsed.symbols.iter();
        let starts: HashMap<_, _> = symbols.map(|s| (s.id, self.span(&s.location).0)).collect();
        let possible = |from: SymbolId, seen: Seen, line: u32, column: u32| {
            let at = self.offset(line, column);
            let from = starts.get(&from).copied().unwrap_or_default();
            let mut owner = Owner::Never;
            for reading in (0..Seen::BITS).filter(|r| seen & (1 << r) != 0) {
                if readings.possible(self.source, reading as usize, from, at)? {
                    if !readings.invalid(reading as usize, at) {
                        return Ok(Owner::Valid);
                    }
                    owner = Owner::Invalid;
                }
            }
            // Code that no build has is where the readings have it.
            if readings.dead(self.source, at)? {
                owner = Owner::Valid;
            }
            Ok(owner)
        };
        let mut owned = HashSet::new();
        let mut never: Vec<&RelationKey> = Vec::new();
        let mut invalid: Vec<&RelationKey> = Vec::new();
        for (key, seen) in &self.relations {
            let (from, kind, to, line, column) = key;
            match possible(*from, *seen, *line, *column)? {
                Owner::Valid => {
                    owned.insert((kind, to, line, column));
                }
                Owner::Invalid => invalid.push(key),
                Owner::Never => never.push(key),
            }
        }
        // Code that no valid build has stays where the readings have it too.
        let elsewhere =
            |(_, kind, to, line, column): &&RelationKey| owned.contains(&(kind, to, line, column));
        let (invalid, kept): (Vec<_>, Vec<_>) = invalid.into_iter().partition(elsewhere);
        owned.extend(
            kept.iter()
                .map(|(_, kind, to, line, column)| (kind, to, line, column)),
        );
        never.extend(invalid);
        // A call of some build that has no owner left would be lost.
        let lost = never
            .iter()
            .filter(|(_, kind, to, line, column)| !owned.contains(&(kind, to, line, column)))
            .map(|(_, _, _, line, _)| *line)
            .min();
        if let Some(line) = lost {
            return Err(Failure {
                line,
                message: "no #if branches read together have this code",
            });
        }
        let mut points = HashSet::new();
        for (key, seen) in &self.join_points {
            if possible(key.0, *seen, key.2, key.3)? == Owner::Never {
                points.insert(key.clone());
            }
        }
        let never: HashSet<RelationKey> = never.into_iter().cloned().collect();
        let mut kept = HashMap::new();
        let mut index = 0;
        self.parsed.relations.retain(|r| {
            let at = r.location;
            let keep = !never.contains(&(r.from, r.kind, r.to_name.clone(), at.line, at.column));
            if keep {
                kept.insert(index, kept.len());
            }
            index += 1;
            keep
        });
        self.parsed.relation_targets.retain_mut(|target| {
            let index = kept.get(&target.relation);
            target.relation = index.copied().unwrap_or(target.relation);
            index.is_some()
        });
        self.parsed.join_points.retain(|p| {
            let at = p.location;
            !points.contains(&(p.symbol, p.value.clone(), at.line, at.column))
        });
        Ok(self.parsed)
    }

    fn offset(&self, line: u32, column: u32) -> usize {
        let line = self.lines.get(line.saturating_sub(1) as usize);
        line.copied().unwrap_or_default() + column.saturating_sub(1) as usize
    }

    fn span(&self, location: &Location) -> (usize, usize) {
        let start = self.offset(location.line, location.column);
        (start, start + location.byte_len as usize)
    }

    /// Makes the symbols from this position on, whose headers are `headers`,
    /// known.
    fn register(&mut self, headers: Vec<Header>, symbol: usize) {
        for (index, header) in (symbol..).zip(headers) {
            let Some(s) = self.parsed.symbols.get(index) else {
                break;
            };
            // The file's own module, which the readings share anyway, ends
            // where a `namespace X;` does.
            if index == 0 {
                continue;
            }
            let (start, end) = self.span(&s.location);
            let id = s.id;
            let key = (header.kind, header.name.clone(), start);
            self.starts.entry(key).or_insert(id);
            let ends = self.ends.entry((header.clone(), end)).or_default();
            ends.push(id);
            let ranges = self.ranges.entry(header).or_default();
            ranges.entry(start).or_insert((end, id));
        }
    }

    /// The symbols already known for those of a later reading, in its order.
    fn known(&self, symbols: &[SymbolRecord], headers: &[Header]) -> Vec<Option<SymbolId>> {
        let spans: Vec<_> = symbols.iter().map(|s| self.span(&s.location)).collect();
        let found = headers.iter().zip(&spans).enumerate();
        let mut known: Vec<_> = found
            .map(|(index, (header, (start, _)))| match index {
                0 => self.parsed.symbols.first().map(|module| module.id),
                _ => {
                    let key = (header.kind, header.name.clone(), *start);
                    self.starts.get(&key).copied()
                }
            })
            .collect();
        // One this reading has under its own header is not another of it too.
        let mut taken: HashSet<_> = known.iter().flatten().copied().collect();
        for (known, (header, (start, end))) in known.iter_mut().zip(headers.iter().zip(&spans)) {
            if known.is_none() {
                *known = self.other_header(header, *start, *end, &taken);
                taken.extend(*known);
            }
        }
        known
    }

    /// The symbol that `header` is a second header of (`public` or
    /// `internal`): they start apart and end together. With two closing braces
    /// as well they only overlap, neither inside the other.
    fn other_header(
        &self,
        header: &Header,
        start: usize,
        end: usize,
        taken: &HashSet<SymbolId>,
    ) -> Option<SymbolId> {
        let ends = self.ends.get(&(header.clone(), end));
        if let Some(id) = ends.and_then(|ids| ids.iter().find(|id| !taken.contains(id))) {
            return Some(*id);
        }
        let before = self.ranges.get(header)?.range(..start).next_back();
        let (_, (known_end, id)) = before?;
        (start < *known_end && *known_end < end && !taken.contains(id)).then_some(*id)
    }

    /// Adds what the next reading has and the ones before it do not. The main
    /// one is first and wins wherever two disagree. `by_reference` is that of
    /// the declarations of `other`, by where they start.
    pub(crate) fn add(
        &mut self,
        other: ParsedFile,
        by_reference: &HashMap<usize, Vec<usize>>,
    ) -> Vec<Declared> {
        let reading: Seen = 1u64.checked_shl(self.readings).unwrap_or_default();
        self.readings += 1;
        let first_symbol = self.parsed.symbols.len();
        let mut next_id = self
            .parsed
            .symbols
            .iter()
            .map(|s| s.id + 1)
            .max()
            .unwrap_or(0);
        let mut ids: HashMap<SymbolId, SymbolId> = HashMap::new();
        let mut added: HashSet<SymbolId> = HashSet::new();
        let by_reference = other.symbols.iter().filter_map(|s| {
            let start = self.span(&s.location).0;
            Some((s.id, by_reference.get(&start)?.clone()))
        });
        let headers = headers(&other, &by_reference.collect());
        let known = self.known(&other.symbols, &headers);
        let mut new_headers = Vec::new();
        let mut declared = Vec::new();
        for ((mut symbol, header), known) in other.symbols.into_iter().zip(headers).zip(known) {
            let id = known.unwrap_or(next_id);
            ids.insert(symbol.id, id);
            declared.extend(self.declared(&symbol).map(|range| (range, id)));
            if known.is_none() {
                next_id += 1;
                added.insert(id);
                symbol.id = id;
                self.parsed.symbols.push(symbol);
                new_headers.push(header);
            }
        }
        let new_id = |id: SymbolId| ids.get(&id).copied().filter(|id| added.contains(id));

        let mut relations: HashMap<usize, usize> = HashMap::new();
        for (index, mut relation) in other.relations.into_iter().enumerate() {
            let Some(from) = ids.get(&relation.from) else {
                continue;
            };
            // Each of two declarations makes the calls of a body they share.
            let (at, to) = (relation.location, relation.to_name.clone());
            let key = (*from, relation.kind, to, at.line, at.column);
            let seen = self.relations.entry(key).or_default();
            let new = *seen & !reading == 0;
            *seen |= reading;
            if new {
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

        for mut point in other.join_points {
            let at = point.location;
            if let Some(id) = ids.get(&point.symbol) {
                let key = (*id, point.value.clone(), at.line, at.column);
                let seen = self.join_points.entry(key).or_default();
                let new = *seen & !reading == 0;
                *seen |= reading;
                if new {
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

        self.register(new_headers, first_symbol);
        declared
    }

    /// Where `symbol` can own calls and references: a type in its header, as
    /// its members own those of its body.
    fn declared(&self, symbol: &SymbolRecord) -> Option<std::ops::Range<usize>> {
        let (start, end) = self.span(&symbol.location);
        match symbol.kind {
            SymbolKind::Method | SymbolKind::Function | SymbolKind::Field => Some(start..end),
            SymbolKind::Class | SymbolKind::Struct | SymbolKind::Interface => {
                let text = self.source.get(start..end)?;
                Some(start..start + text.find('{').unwrap_or(text.len()))
            }
            _ => None,
        }
    }
}
