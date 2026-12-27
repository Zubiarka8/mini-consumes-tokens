//! One [`ParsedFile`] out of the readings of a file with split `#if` branches
//! (see `conditional`). Offsets are the same in every reading, so what two of
//! them share is found by its position and kept once.

use mct_core::{
    Location, ParsedFile, RelationKind, SymbolDetail, SymbolId, SymbolKind, SymbolRecord,
    MAX_LITERALS_PER_FILE,
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// What a second header of the same declaration repeats: an overload has other
/// parameter types or another number of type parameters.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Header {
    kind: SymbolKind,
    name: String,
    /// The type or member it is in. Not a namespace: a type under several
    /// conditional `namespace X;` is one type.
    parent: Option<String>,
    parameters: Vec<Option<String>>,
    /// How many commas are before each `ref`, `out` or `in`.
    by_reference: Vec<usize>,
    generics: usize,
}

impl Header {
    fn new(symbol: &SymbolRecord, parent: Option<String>, detail: Option<&SymbolDetail>) -> Self {
        // A type has one declaration, whatever its primary constructor takes.
        let overloads = matches!(
            symbol.kind,
            SymbolKind::Method | SymbolKind::Function | SymbolKind::Field
        );
        let own = detail.filter(|_| overloads);
        let parameters = own.map_or(&[][..], |d| &d.parameters);
        let types = parameters.iter().map(|p| p.type_text.as_ref());
        let generics = detail.and_then(|d| d.generics.as_ref());
        let signature = own.and_then(|d| d.signature.as_deref());
        let list = signature
            .and_then(|s| s.split_once('('))
            .map_or("", |s| s.1);
        let by_reference = list.split(',').enumerate().filter(|(_, parameter)| {
            let mut words = parameter.split(|c: char| !c.is_alphanumeric() && c != '_');
            words.any(|word| matches!(word, "ref" | "out" | "in"))
        });
        Self {
            kind: symbol.kind,
            name: symbol.name.clone(),
            parent,
            parameters: types.map(|t| t.map(|t| overload_type(&t.text))).collect(),
            by_reference: by_reference.map(|(commas, _)| commas).collect(),
            generics: generics.map_or(0, |g| g.matches(',').count() + 1),
        }
    }
}

/// A parameter type as overloads tell it apart: `string?` is `string`, though
/// `int?` is not `int`. Of a named type the text does not say which it is.
fn overload_type(text: &str) -> String {
    let mut text: String = text.split_whitespace().collect();
    for reference in ["string", "object", "]"] {
        text = text.replace(&format!("{reference}?"), reference);
    }
    text
}

/// The header of each symbol.
fn headers(symbols: &[SymbolRecord], details: &[SymbolDetail]) -> Vec<Header> {
    let details: HashMap<_, _> = details.iter().map(|d| (d.symbol, d)).collect();
    let modules = symbols.iter().filter(|s| s.kind == SymbolKind::Module);
    let modules: HashSet<_> = modules.map(|s| s.name.as_str()).collect();
    let header = |s: &SymbolRecord| {
        let parent = s.parent.clone().filter(|p| !modules.contains(p.as_str()));
        Header::new(s, parent, details.get(&s.id).copied())
    };
    symbols.iter().map(header).collect()
}

pub(crate) struct Merge {
    parsed: ParsedFile,
    /// The byte offset each line starts at.
    lines: Vec<usize>,
    starts: HashMap<(SymbolKind, String, usize), SymbolId>,
    ends: HashMap<(Header, usize), Vec<SymbolId>>,
    /// The end and the symbol by where it starts.
    ranges: HashMap<Header, BTreeMap<usize, (usize, SymbolId)>>,
    relations: HashSet<(SymbolId, RelationKind, String, u32, u32)>,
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
            ranges: HashMap::new(),
            relations: HashSet::new(),
        };
        let known = headers(&merge.parsed.symbols, &merge.parsed.symbol_details);
        merge.register(known, 0, 0);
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

    /// Makes the symbols, whose headers are `headers`, and the relations from
    /// these positions on known.
    fn register(&mut self, headers: Vec<Header>, symbol: usize, relation: usize) {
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
        let relations = self.parsed.relations.iter().skip(relation);
        self.relations.extend(relations.map(|r| {
            let at = r.location;
            (r.from, r.kind, r.to_name.clone(), at.line, at.column)
        }));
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
        let headers = headers(&other.symbols, &other.symbol_details);
        let known = self.known(&other.symbols, &headers);
        let mut new_headers = Vec::new();
        for ((mut symbol, header), known) in other.symbols.into_iter().zip(headers).zip(known) {
            let id = known.unwrap_or(next_id);
            ids.insert(symbol.id, id);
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
            if !(self.relations).contains(&(*from, relation.kind, to, at.line, at.column)) {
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
            .map(|p| {
                (
                    p.symbol,
                    p.value.clone(),
                    p.location.line,
                    p.location.column,
                )
            })
            .collect();
        for mut point in other.join_points {
            let at = point.location;
            if let Some(id) = ids.get(&point.symbol) {
                if !seen.contains(&(*id, point.value.clone(), at.line, at.column)) {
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

        self.register(new_headers, first_symbol, first_relation);
    }
}
