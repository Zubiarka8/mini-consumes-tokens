//! Conditional compilation. The grammar has no preprocessor: it reads the
//! first branch of every `#if` and skips the others, so a declaration under
//! `#else` would vanish from the index. [`parse_branches`] blanks the
//! directives instead, keeping every byte offset and line, and parses the
//! file as often as it takes to read each branch once without an error:
//!
//! - branches that hold whole declarations or statements are read together;
//! - branches that split a construct (two headers for one body), or that hold
//!   a `namespace X;`, are read one at a time, the n-th branch of one `#if`
//!   with the n-th of the others, since conditions tend to repeat.
//!
//! A branch that never parses is an error for the file: what it declares
//! would otherwise be missing without a trace. No branch is left out for its
//! condition, so code under `#if false` has to parse too.

mod worlds;

use self::worlds::{Question, State, Step, Walk, What};
use crate::condition::{build, simplify, Budget, Build, Condition};
use mct_core::SymbolId;
use mct_tree_sitter::first_error;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

/// Most parses of one file, and most bytes they may read between them, so
/// hostile nesting cannot multiply the work.
const MAX_PARSES: usize = 64;
const MAX_PARSED_BYTES: usize = 8 << 20;
const TOO_MANY: &str = "too many #if branches";
/// Most values in the builds followed at once, so hostile conditions cannot
/// fill the memory.
const MAX_VALUES: usize = 1 << 19;
/// Most symbols of a file whose builds are all tried.
const MAX_SYMBOLS: usize = 10;

fn too_much(parses: usize, source: &str) -> bool {
    parses > MAX_PARSES || (parses - 1).saturating_mul(source.len()) > MAX_PARSED_BYTES
}

/// Why, and on which 1-based line, a file cannot be read in full.
#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) line: u32,
    pub(crate) message: &'static str,
}

/// A declaration as one reading has it: where, and which symbol it is.
pub(crate) type Declared = (Range<usize>, SymbolId);

/// Hands `read` error-free trees of `source` that hold every branch between
/// them, each with the text it was parsed from: `source` with the rest blank,
/// at the same offsets. The first tree is the main one.
///
/// `read` answers with the declarations that can own a call. Where a branch
/// opens one that goes on after its `#endif`, the code that follows is also
/// read under the other branches that a build can have with it.
///
/// After an error, what `read` got is incomplete.
pub(crate) fn parse_branches(
    source: &str,
    read: impl FnMut(&Tree, &str) -> Vec<Declared>,
) -> Result<Readings, Failure> {
    let mut parser = Parser::new();
    #[allow(clippy::expect_used)]
    // SAFETY: `tree_sitter_c_sharp::LANGUAGE` is a statically linked
    // grammar compiled into this binary; `set_language` only fails on an
    // ABI mismatch between the grammar and this `tree-sitter` version,
    // which Cargo.lock pins at build time — it never depends on the
    // content of an indexed repo.
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("tree-sitter-c-sharp grammar is statically valid");
    let mut conditions = Conditions::scan(source)?;
    let all = conditions.groups.iter_mut();
    simplify(&mut all.flat_map(|g| &mut g.conditions).collect::<Vec<_>>());
    let mut reader = Reader {
        source,
        parser,
        read,
        parses: 0,
        declared: Vec::new(),
        readings: Readings {
            conditions,
            keeps: Vec::new(),
            frames: Vec::new(),
            owning: Vec::new(),
            asked: Vec::new(),
            invalid: HashSet::new(),
        },
    };
    let conditions = &reader.readings.conditions;
    if conditions.groups.is_empty() {
        reader.parse(Vec::new())?;
        return Ok(reader.readings);
    }
    // The branches with code alone may take more parses than allowed: say so
    // at once.
    let code = conditions.branches.iter().map(|b| usize::from(b.code));
    let widths = conditions.widths_from(true, code.collect());
    if too_much(widths.total, source) {
        return Err(conditions.too_many(source, &widths));
    }
    reader.read_branches()?;
    reader.read_owners()?;
    Ok(reader.readings)
}

struct Reader<'s, F> {
    source: &'s str,
    parser: Parser,
    read: F,
    parses: usize,
    declared: Vec<Declared>,
    readings: Readings,
}

impl<F: FnMut(&Tree, &str) -> Vec<Declared>> Reader<'_, F> {
    fn parse(&mut self, keep: Vec<bool>) -> Result<(), Failure> {
        let conditions = &self.readings.conditions;
        self.parses += 1;
        if too_much(self.parses, self.source) {
            return Err(conditions.too_many(self.source, &conditions.widths(false)));
        }
        let text = conditions.masked(self.source, &keep);
        let tree = self.parser.parse(&text, None).ok_or(Failure {
            line: 1,
            message: "tree-sitter produced no parse tree",
        })?;
        let root = tree.root_node();
        if root.has_error() {
            return Err(Failure {
                line: first_error(root).map_or(1, line_of),
                message: "syntax error",
            });
        }
        // Every directive is blanked by now. One the scan took for text and
        // the grammar did not would hide its branch.
        if let Some(skipped) = skipped_branch(&text, root) {
            return Err(Failure {
                line: line_of(skipped),
                message: "#else branch not read",
            });
        }
        self.declared.extend((self.read)(&tree, &text));
        self.readings.keeps.push(keep);
        Ok(())
    }

    /// Parses `keep` if it holds a branch not read so far.
    fn attempt(&mut self, keep: Vec<bool>, missing: &mut [bool]) -> Result<(), Failure> {
        let adds = keep.iter().zip(missing.iter()).any(|(k, m)| *k && *m);
        if !adds && (!self.readings.keeps.is_empty() || missing.contains(&true)) {
            return Ok(());
        }
        self.parse(keep.clone())?;
        for (missing, keep) in missing.iter_mut().zip(keep) {
            *missing &= !keep;
        }
        Ok(())
    }

    fn read_branches(&mut self) -> Result<(), Failure> {
        // A branch without code of its own has nothing to miss.
        let branches = self.readings.conditions.branches.iter();
        let mut missing: Vec<bool> = branches.map(|b| b.code).collect();
        let mut failure = None;
        for together in [true, false] {
            let widths = self.readings.conditions.widths(together);
            for variant in 0..widths.total.min(MAX_PARSES + 1) {
                let keep = self.readings.conditions.variant(variant, &widths);
                failure = self.attempt(keep, &mut missing).err().or(failure);
            }
            if !missing.contains(&true) {
                break;
            }
        }
        // One branch at a time, among the first and then the second branches.
        let widths = self.readings.conditions.widths(false);
        for branch in 0..missing.len() {
            for others in [0, 1] {
                if missing.get(branch) == Some(&true) {
                    let keep = self.readings.conditions.with(branch, others, &widths);
                    failure = self.attempt(keep, &mut missing).err().or(failure);
                }
            }
            if missing.get(branch) == Some(&true) {
                break;
            }
        }
        match failure {
            Some(failure) if self.readings.keeps.is_empty() || missing.contains(&true) => {
                Err(failure)
            }
            _ => Ok(()),
        }
    }

    /// Reads the code of each branch, and the code after each `#if` that
    /// decides which declaration it is in, in every declaration that a build
    /// has it in.
    fn read_owners(&mut self) -> Result<(), Failure> {
        let mut failed: HashSet<Vec<bool>> = HashSet::new();
        // A new reading may show another declaration.
        loop {
            self.readings.owning = self.readings.conditions.owning(&self.declared);
            if self.readings.owning.is_empty() {
                return Ok(());
            }
            let before = (self.readings.keeps.len(), failed.len());
            for keep in self.readings.keeps.iter().skip(self.readings.frames.len()) {
                self.readings
                    .frames
                    .push(self.readings.conditions.frame(keep));
            }
            let missing = self.missing(&failed)?;
            self.readings.asked = missing.asked;
            self.readings.invalid = missing.invalid;
            for build in missing.doubts {
                if self.can_doubt() {
                    self.read_build(&build, &mut failed)?;
                }
            }
            for asked in missing.packs {
                let mut all = Build::new();
                all.extend(asked.iter().flatten());
                if self.read_build(&all, &mut failed)? || asked.len() == 1 {
                    continue;
                }
                // Symbols that no build sets together: one by one, then.
                for build in &asked {
                    self.read_build(build, &mut failed)?;
                }
            }
            if (self.readings.keeps.len(), failed.len()) == before {
                return Ok(());
            }
        }
    }

    /// Whether a reading has the branches of `build`, now or before. The other
    /// symbols can have either value.
    fn read_build(
        &mut self,
        build: &Build,
        failed: &mut HashSet<Vec<bool>>,
    ) -> Result<bool, Failure> {
        for others in [false, true] {
            let keep = self.readings.conditions.built(build, others);
            if self.readings.keeps.contains(&keep) {
                return Ok(true);
            }
            if failed.contains(&keep) {
                continue;
            }
            match self.parse(keep.clone()) {
                Ok(()) => {
                    let build = self.readings.conditions.filled(build, others);
                    self.readings.frames.push(Some(build));
                    return Ok(true);
                }
                Err(failure) if failure.message == TOO_MANY => return Err(failure),
                // No such build, or one with other symbols: `missing` looks for
                // those.
                Err(_) => {
                    failed.insert(keep);
                }
            }
        }
        Ok(false)
    }

    /// Whether there are parses left for owners in doubt: half of them, so
    /// that they are not missed for those that no reading has.
    fn can_doubt(&self) -> bool {
        !too_much((self.parses + 1) * 2, self.source)
    }

    /// Builds to read for each owner of code that no reading has it in and,
    /// once there are none, for those that no valid build may have.
    fn missing(&self, failed: &HashSet<Vec<bool>>) -> Result<Missing, Failure> {
        let conditions = &self.readings.conditions;
        let starts = self.declared.iter().map(|(range, id)| (range.start, *id));
        let mut walk = Walk::new(conditions, starts, conditions.names(&self.declared));
        let splits = conditions.splits(&self.readings.owning);
        let questions = walk.questions(self.source, &splits)?;
        let keeps = self.readings.keeps.iter();
        let read: Vec<_> = keeps.map(|keep| walk.reading(keep)).collect();
        let mut packs: Vec<(Build, Vec<Build>)> = Vec::new();
        let mut doubts = Vec::new();
        let mut invalid = HashSet::new();
        // The last first: that build often has the ones before it too.
        let mut states: HashMap<usize, (usize, HashSet<State>)> = HashMap::new();
        for question in &questions {
            let (at, states) = states.entry(question.step).or_default();
            *at = question.at;
            states.insert(question.state);
        }
        for mut question in questions.into_iter().rev() {
            let has = read.iter().enumerate();
            let has = has.filter(|(_, r)| r.get(&question.step) == Some(&question.state));
            let has: Vec<_> = has.map(|(reading, _)| reading).collect();
            let mut found = false;
            let mut backed = false;
            for reading in has.iter().copied() {
                let possible = self
                    .readings
                    .possible(self.source, reading, 0, question.at)?;
                found |= possible;
                backed = possible && self.readings.backs(reading, question.at);
                if backed {
                    break;
                }
            }
            if backed {
                continue;
            }
            if found {
                doubts.push((question, has));
                continue;
            }
            let fails = |others| failed.contains(&conditions.built(&question.build, others));
            if !failed.is_empty() && fails(false) && fails(true) {
                match self.another(&mut walk, &splits, &question, failed)? {
                    Some(build) => question.build = build,
                    None => {
                        invalid.extend(has.into_iter().map(|reading| (reading, question.step)));
                        continue;
                    }
                }
            }
            let fits = |all: &Build| {
                let mut values = question.build.iter();
                values.all(|(symbol, value)| all.get(symbol).is_none_or(|v| v == value))
            };
            match packs.iter_mut().find(|(all, _)| fits(all)) {
                Some((all, asked)) => {
                    all.extend(&question.build);
                    asked.push(question.build);
                }
                None => packs.push((question.build.clone(), vec![question.build])),
            }
            if too_much(read.len() + packs.len(), self.source) {
                return Err(conditions.too_many(self.source, &conditions.widths(false)));
            }
        }
        let mut missing = Missing {
            packs: packs.into_iter().map(|(_, asked)| asked).collect(),
            doubts: Vec::new(),
            asked: walk.asked(&splits),
            invalid,
        };
        if missing.packs.is_empty() {
            // Not knowing is no failure here, nor may it lead to one.
            conditions.budget.swap(&conditions.spare);
            for (question, has) in doubts {
                match self.another(&mut walk, &splits, &question, failed) {
                    Ok(None) => {
                        let invalid = has.into_iter().map(|reading| (reading, question.step));
                        missing.invalid.extend(invalid);
                    }
                    // Not known, or not yet.
                    build => {
                        states.remove(&question.step);
                        if let Ok(Some(build)) = build {
                            if !missing.doubts.contains(&build) {
                                missing.doubts.push(build);
                            }
                        }
                    }
                }
            }
            conditions.budget.swap(&conditions.spare);
            // Branches read together can leave open what no build does.
            for (reading, has) in read.iter().enumerate() {
                let none = has.iter().filter(|(step, state)| {
                    let asked = states.get(step);
                    asked.is_some_and(|(at, states)| {
                        !states.contains(state) && !self.readings.backs(reading, *at)
                    })
                });
                let none = none.map(|(step, _)| (reading, *step));
                missing.invalid.extend(none);
            }
        }
        Ok(missing)
    }

    /// A build for `question` that was not tried, with a value for each symbol.
    /// `None` if no valid build has it, an error if that is not known.
    fn another(
        &self,
        walk: &mut Walk,
        splits: &[bool],
        question: &Question,
        failed: &HashSet<Vec<bool>>,
    ) -> Result<Option<Build>, Failure> {
        let conditions = &self.readings.conditions;
        let wholes = walk.whole(self.source, splits, Build::new(), question)?;
        if wholes.is_empty() {
            return Ok(None);
        }
        let untried = |build: &Build| !failed.contains(&conditions.built(build, false));
        for whole in &wholes {
            let filled = [false, true].map(|others| conditions.filled(whole, others));
            if let Some(build) = filled.into_iter().find(untried) {
                return Ok(Some(build));
            }
        }
        // What the brackets do not tell, a reading without errors may.
        for keep in &self.readings.keeps {
            for whole in &wholes {
                let like = conditions.filled(&conditions.like(whole, keep), false);
                if untried(&like) {
                    return Ok(Some(like));
                }
            }
        }
        let symbols = conditions.used();
        if symbols.len() > MAX_SYMBOLS {
            return Err(Failure {
                line: line_at(self.source, question.at),
                message: "no #if build found that reads this code",
            });
        }
        for values in 0..1_usize << symbols.len() {
            let symbols = symbols.iter().enumerate();
            let build: Build = symbols.map(|(n, s)| (*s, values >> n & 1 == 1)).collect();
            if untried(&build)
                && !walk
                    .whole(self.source, splits, build.clone(), question)?
                    .is_empty()
            {
                return Ok(Some(build));
            }
        }
        Ok(None)
    }
}

/// An `#if` whose branches put the code after it in different declarations.
struct Owning {
    group: usize,
    /// Where the last of those declarations ends.
    reach: usize,
}

/// The branch of `group` that decides on an owner in a reading with `keep`. A
/// lone branch is read together with the empty one of its condition not being
/// true, but the code after the `#endif` is where the lone one leaves it.
fn chosen(group: &Group, keep: &[bool]) -> Option<usize> {
    let mut branches = group.branches.iter().copied();
    branches.find(|b| keep.get(*b) == Some(&true))
}

/// Which branches each tree had.
pub(crate) struct Readings {
    conditions: Conditions,
    keeps: Vec<Vec<bool>>,
    /// See [`Conditions::frame`].
    frames: Vec<Option<Build>>,
    owning: Vec<Owning>,
    /// See [`Walk::asked`].
    asked: Vec<(usize, Option<usize>)>,
    /// The readings and steps where the owner is one of no valid build.
    invalid: HashSet<(usize, usize)>,
}

/// What is still to read, and what is known not to be of any valid build.
struct Missing {
    /// Builds for owners that no reading has, those that go together.
    packs: Vec<Vec<Build>>,
    /// Builds for owners that only a reading of no build has.
    doubts: Vec<Build>,
    asked: Vec<(usize, Option<usize>)>,
    invalid: HashSet<(usize, usize)>,
}

impl Readings {
    /// Whether every reading put each piece of code in the right declaration.
    pub(crate) fn agree(&self) -> bool {
        self.owning.is_empty()
    }

    /// Whether some build has the code at `at` in the declaration that starts
    /// at `from` for the reason `reading` has it there.
    pub(crate) fn possible(
        &self,
        source: &str,
        reading: usize,
        from: usize,
        at: usize,
    ) -> Result<bool, Failure> {
        let conditions = &self.conditions;
        let keep = self.keeps.get(reading).map_or(&[][..], Vec::as_slice);
        let mut wanted = conditions.path_to(at);
        for owning in &self.owning {
            let Some(group) = conditions.groups.get(owning.group) else {
                continue;
            };
            let decides = group.start < at && at < owning.reach;
            if decides && conditions.group_end(owning.group) > from {
                let chosen = chosen(group, keep);
                wanted.extend(chosen.into_iter().flat_map(|b| conditions.path(b)));
            }
        }
        let build = build(&wanted, &Build::new(), &conditions.budget)
            .map_err(|()| too_hard(line_at(source, at)))?;
        Ok(build.is_some())
    }

    /// Whether a build that is valid, since `reading` is, has the code at `at`
    /// as `reading` does. It may not find it.
    fn backs(&self, reading: usize, at: usize) -> bool {
        let Some(Some(frame)) = self.frames.get(reading) else {
            return false;
        };
        let conditions = &self.conditions;
        let mut path = conditions.path_to(at);
        path.retain(|(c, value)| c.holds(frame, &conditions.spare) != Some(*value));
        // Most have nothing left to look for.
        path.is_empty() || matches!(build(&path, frame, &conditions.spare), Ok(Some(_)))
    }

    /// Whether it is known that no valid build has the code at `at` where
    /// `reading` has it.
    pub(crate) fn invalid(&self, reading: usize, at: usize) -> bool {
        let next = self.asked.partition_point(|(start, _)| *start <= at);
        let asked = next.checked_sub(1).and_then(|last| self.asked.get(last));
        asked
            .and_then(|(_, step)| *step)
            .is_some_and(|step| self.invalid.contains(&(reading, step)))
    }

    /// Whether no build has the code at `at`.
    pub(crate) fn dead(&self, source: &str, at: usize) -> Result<bool, Failure> {
        let build = build(
            &self.conditions.path_to(at),
            &Build::new(),
            &self.conditions.budget,
        );
        Ok(build.map_err(|()| too_hard(line_at(source, at)))?.is_none())
    }
}

fn too_hard(line: u32) -> Failure {
    Failure {
        line,
        message: "#if conditions too complex",
    }
}

fn line_of(node: Node) -> u32 {
    node.start_position().row as u32 + 1
}

/// The first branch the grammar skipped in `text`.
fn skipped_branch<'t>(text: &str, root: Node<'t>) -> Option<Node<'t>> {
    let directive = |line: &str| {
        let word = line.trim_start().strip_prefix('#').map(str::trim_start);
        word.is_some_and(|word| word.starts_with("el"))
    };
    if !text.contains('#') || !text.lines().any(directive) {
        return None;
    }
    let mut cursor = root.walk();
    loop {
        if cursor.node().kind() == "preproc_else" {
            return Some(cursor.node());
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return None;
            }
        }
    }
}

/// The 1-based line of a byte offset.
pub(crate) fn line_at(source: &str, at: usize) -> u32 {
    let before = source.bytes().take(at);
    before.filter(|b| *b == b'\n').count() as u32 + 1
}

/// An `#if` with its branches.
struct Group {
    /// The offset of its `#if`.
    start: usize,
    /// The branch it is nested in.
    parent: Option<usize>,
    /// Indexes into [`Conditions::branches`]. Without an `#else`, the last is
    /// the empty one of no condition being true.
    branches: Vec<usize>,
    /// Those of the `#if` and each `#elif`.
    conditions: Vec<Condition>,
    /// Whether a branch, or one nested in it, leaves the code after it in
    /// other brackets.
    moves: bool,
    /// Whether each branch holds whole declarations or statements.
    whole: bool,
    /// Whether it ends in an `#else`.
    has_else: bool,
}

impl Group {
    /// Whether its branches can be read together: also a lone branch, which
    /// competes with none.
    fn joins(&self) -> bool {
        self.whole || (!self.has_else && self.branches.len() == 2)
    }
}

struct Branch {
    range: Range<usize>,
    /// The `#if` it is of, and its position there.
    group: usize,
    position: usize,
    /// Whether it holds code outside the `#if`s nested in it.
    code: bool,
}

/// The conditional directives of a file. A group comes after the one it is
/// nested in.
#[derive(Default)]
struct Conditions {
    groups: Vec<Group>,
    branches: Vec<Branch>,
    directives: Vec<Range<usize>>,
    /// The symbols of the conditions, by name.
    symbols: HashMap<String, usize>,
    budget: Budget,
    /// For the owners in doubt.
    spare: Budget,
    steps: Vec<Step>,
    /// The lines of file-scoped `namespace X;` and the branch each is in.
    namespaces: Vec<(Range<usize>, Option<usize>)>,
}

/// How many variants it takes to keep each branch at least once.
struct Widths {
    /// Whether whole branches are kept together.
    together: bool,
    branches: Vec<usize>,
    groups: Vec<usize>,
    total: usize,
}

impl Conditions {
    fn group_end(&self, group: usize) -> usize {
        let last = self.groups.get(group).and_then(|g| g.branches.last());
        let last = last.and_then(|b| self.branches.get(*b));
        last.map_or(0, |b| b.range.end)
    }

    /// The branch around `at`, the innermost.
    fn branch_at(&self, at: usize) -> Option<usize> {
        let before = self.branches.partition_point(|b| b.range.start <= at);
        let mut current = before.checked_sub(1);
        while let Some(index) = current {
            let branch = self.branches.get(index)?;
            if branch.range.contains(&at) {
                break;
            }
            current = self.groups.get(branch.group)?.parent;
        }
        current
    }

    /// What has to hold for a build to have `branch`.
    fn path(&self, branch: usize) -> Vec<(&Condition, bool)> {
        let mut path = Vec::new();
        let mut current = Some(branch);
        while let Some(branch) = current.and_then(|b| self.branches.get(b)) {
            let Some(group) = self.groups.get(branch.group) else {
                break;
            };
            let conditions = group.conditions.iter().take(branch.position + 1);
            path.extend(
                conditions
                    .enumerate()
                    .map(|(position, condition)| (condition, position == branch.position)),
            );
            current = group.parent;
        }
        path
    }

    /// The `#if`s in the header of a declaration that the readings have under
    /// more than one name.
    fn names(&self, declared: &[Declared]) -> HashSet<usize> {
        let mut symbols: HashMap<usize, SymbolId> = HashMap::new();
        let mut names = HashSet::new();
        for (range, symbol) in declared {
            if symbols.entry(range.start).or_insert(*symbol) == symbol {
                continue;
            }
            let first = self.steps.partition_point(|step| step.at < range.start);
            let body = |step: &&Step| matches!(step.what, What::Code(b'{' | b';'));
            let body = self.steps.iter().skip(first).find(body);
            let body = body.map_or(range.end, |step| step.at);
            let first = self.groups.partition_point(|g| g.start < range.start);
            let header = self.groups.iter().enumerate().skip(first);
            names.extend(header.take_while(|(_, g)| g.start < body).map(|(i, _)| i));
        }
        names
    }

    /// Which `#if`s have to be told apart by the branch they take: those that
    /// decide on an owner, those that move brackets, and those around them.
    fn splits(&self, owning: &[Owning]) -> Vec<bool> {
        let mut splits: Vec<bool> = self.groups.iter().map(|g| g.moves).collect();
        for owning in owning {
            if let Some(split) = splits.get_mut(owning.group) {
                *split = true;
            }
        }
        for (index, group) in self.groups.iter().enumerate().rev() {
            let parent = group.parent.and_then(|b| self.branches.get(b));
            if splits.get(index) == Some(&true) {
                if let Some(split) = parent.and_then(|b| splits.get_mut(b.group)) {
                    *split = true;
                }
            }
        }
        splits
    }

    /// Where the last `#if` that asks for each symbol ends.
    fn last_use(&self) -> HashMap<usize, usize> {
        let mut last: HashMap<usize, usize> = HashMap::new();
        for (index, group) in self.groups.iter().enumerate() {
            let end = self.group_end(index);
            for condition in &group.conditions {
                condition.symbols(&mut |symbol| {
                    let last = last.entry(symbol).or_default();
                    *last = end.max(*last);
                });
            }
        }
        last
    }

    /// The branches of `group` that builds with the values in `build` take,
    /// each with the values that it takes.
    /// The error is that there are too many.
    fn outcomes(&self, group: usize, build: Build) -> Result<Vec<(usize, Build)>, ()> {
        let Some(group) = self.groups.get(group) else {
            return Ok(Vec::new());
        };
        let mut outcomes = Vec::new();
        let mut values = build.len() + 1;
        let mut open = vec![(0, build)];
        while let Some((position, mut build)) = open.pop() {
            self.budget.spend(build.len() + 1)?;
            let condition = group.conditions.get(position);
            match condition.map(|c| (c.holds(&build, &self.budget), c)) {
                Some((Some(false), _)) => open.push((position + 1, build)),
                Some((None, condition)) => {
                    if let Some(symbol) = condition.open(&build) {
                        build.insert(symbol, true);
                        values += build.len() + 1;
                        if values > MAX_VALUES {
                            return Err(());
                        }
                        open.push((position, build.clone()));
                        build.insert(symbol, false);
                        open.push((position, build));
                    }
                }
                Some((Some(true), _)) | None => {
                    outcomes.extend(group.branches.get(position).map(|b| (*b, build)));
                }
            }
        }
        Ok(outcomes)
    }

    fn path_to(&self, at: usize) -> Vec<(&Condition, bool)> {
        self.branch_at(at).map_or_else(Vec::new, |b| self.path(b))
    }

    /// The symbols that some condition asks for.
    fn used(&self) -> BTreeSet<usize> {
        let mut used = BTreeSet::new();
        for condition in self.groups.iter().flat_map(|g| &g.conditions) {
            condition.symbols(&mut |symbol| {
                used.insert(symbol);
            });
        }
        used
    }

    /// `build` with `others` for the symbols without a value.
    fn filled(&self, build: &Build, others: bool) -> Build {
        let mut build = build.clone();
        for symbol in self.symbols.values() {
            build.entry(*symbol).or_insert(others);
        }
        build
    }

    /// `build` with values that take the branches of `keep`, where it can.
    fn like(&self, build: &Build, keep: &[bool]) -> Build {
        let mut like = build.clone();
        for group in &self.groups {
            let Some(branch) = chosen(group, keep) else {
                continue;
            };
            let taken = crate::condition::build(&self.path(branch), &like, &self.budget);
            if let Ok(Some(taken)) = taken {
                like = taken;
            }
        }
        like
    }

    /// Values that take the branches of `keep`, but for an `#if` with all its
    /// branches read together: they are whole, and any of them will do. `None`
    /// if no build is found, as when `keep` has branches that exclude each
    /// other.
    fn frame(&self, keep: &[bool]) -> Option<Build> {
        let mut frame = Build::new();
        self.budget.swap(&self.spare);
        let fits = self.groups.iter().all(|group| {
            let kept = |b: &usize| keep.get(*b) == Some(&true);
            if group.whole && group.branches.iter().all(kept) {
                return true;
            }
            let Some(position) = group.branches.iter().position(kept) else {
                return true;
            };
            let conditions = group.conditions.iter().take(position + 1).enumerate();
            let wanted: Vec<_> = conditions.map(|(n, c)| (c, n == position)).collect();
            if wanted
                .iter()
                .all(|(c, v)| c.holds(&frame, &self.budget) == Some(*v))
            {
                return true;
            }
            let found = build(&wanted, &frame, &self.budget).ok().flatten();
            found.map(|found| frame = found).is_some()
        });
        self.budget.swap(&self.spare);
        fits.then_some(frame)
    }

    /// The branches of `build`, where a symbol without a value has `others`.
    fn built(&self, build: &Build, others: bool) -> Vec<bool> {
        let build = self.filled(build, others);
        let mut keep = vec![false; self.branches.len()];
        for group in &self.groups {
            if group.parent.is_some_and(|b| keep.get(b) != Some(&true)) {
                continue;
            }
            let holds = |c: &Condition| c.holds(&build, &self.budget) == Some(true);
            let first = group.conditions.iter().position(holds);
            let first = first.unwrap_or(group.conditions.len());
            let slot = group.branches.get(first).and_then(|b| keep.get_mut(*b));
            if let Some(slot) = slot {
                *slot = true;
            }
        }
        keep
    }

    /// The `#if`s with a branch where a declaration starts that goes on after
    /// the `#endif`, unless it is the same one whatever the branch.
    fn owning(&self, declared: &[Declared]) -> Vec<Owning> {
        let mut opened: BTreeMap<usize, HashSet<SymbolId>> = BTreeMap::new();
        for (range, symbol) in declared {
            let mut around = self.branch_at(range.start);
            while let Some(branch) = around.and_then(|b| self.branches.get(b)) {
                if range.end <= branch.range.end {
                    break;
                }
                opened.entry(branch.group).or_default().insert(*symbol);
                around = self.groups.get(branch.group).and_then(|g| g.parent);
            }
        }
        for group in self.names(declared) {
            // More than one symbol, whichever they are.
            opened.entry(group).or_default().extend([0, SymbolId::MAX]);
        }
        opened.retain(|group, symbols| {
            symbols.len() > 1 || self.groups.get(*group).is_some_and(|g| g.moves)
        });
        let mut owning: BTreeMap<usize, usize> = opened.keys().map(|g| (*g, 0)).collect();
        if !owning.is_empty() {
            for (range, _) in declared {
                // Those that start in the `#if` and those around it.
                let first = self.groups.partition_point(|g| g.start < range.start);
                let last = self.groups.partition_point(|g| g.start < range.end);
                let mut outer = self.branch_at(range.start);
                while let Some(branch) = outer.and_then(|b| self.branches.get(b)) {
                    if let Some(reach) = owning.get_mut(&branch.group) {
                        *reach = range.end.max(*reach);
                    }
                    outer = self.groups.get(branch.group).and_then(|g| g.parent);
                }
                for (_, reach) in owning.range_mut(first..last) {
                    *reach = range.end.max(*reach);
                }
            }
        }
        let owning = owning.into_iter();
        owning
            .map(|(group, reach)| Owning { group, reach })
            .collect()
    }

    /// The failure of a file with too many branches, on the line of its
    /// widest `#if`.
    fn too_many(&self, source: &str, widths: &Widths) -> Failure {
        let mut groups = self.groups.iter().zip(&widths.groups);
        let widest = groups.find(|(_, width)| **width == widths.total);
        Failure {
            line: widest.map_or(1, |(group, _)| line_at(source, group.start)),
            message: TOO_MANY,
        }
    }

    fn widths(&self, together: bool) -> Widths {
        self.widths_from(together, vec![1; self.branches.len()])
    }

    /// The same, where `branches` says how many readings each needs for the
    /// code that is in no `#if` nested in it.
    fn widths_from(&self, together: bool, branches: Vec<usize>) -> Widths {
        let mut widths = Widths {
            together,
            branches,
            groups: vec![1; self.groups.len()],
            total: 1,
        };
        for (index, group) in self.groups.iter().enumerate().rev() {
            let of_branches = group
                .branches
                .iter()
                .filter_map(|b| widths.branches.get(*b));
            let width = if together && group.joins() {
                of_branches.max().copied().unwrap_or(1)
            } else {
                of_branches.fold(0, |sum: usize, w| sum.saturating_add(*w))
            };
            if let Some(slot) = widths.groups.get_mut(index) {
                *slot = width;
            }
            let outer = match group.parent {
                Some(parent) => widths.branches.get_mut(parent),
                None => Some(&mut widths.total),
            };
            if let Some(outer) = outer {
                *outer = width.max(*outer);
            }
        }
        widths
    }

    /// Which branches the `variant`-th reading of the file keeps.
    fn variant(&self, variant: usize, widths: &Widths) -> Vec<bool> {
        self.select(variant, widths, &[])
    }

    /// The branches of variant `others`, but `branch` where it applies.
    fn with(&self, branch: usize, others: usize, widths: &Widths) -> Vec<bool> {
        let mut forced = Vec::new();
        let mut current = Some(branch);
        for group in self.groups.iter().rev() {
            if let Some(branch) = current.filter(|b| group.branches.contains(b)) {
                forced.push(branch);
                current = group.parent;
            }
        }
        self.select(others, widths, &forced)
    }

    fn select(&self, variant: usize, widths: &Widths, forced: &[usize]) -> Vec<bool> {
        // The variant each kept branch hands to the groups nested in it.
        let mut kept: Vec<Option<usize>> = vec![None; self.branches.len()];
        for (index, group) in self.groups.iter().enumerate() {
            let inherited = match group.parent {
                Some(parent) => kept.get(parent).copied().flatten(),
                None => Some(variant),
            };
            let Some(mut left) = inherited else { continue };
            let all = widths.together && group.joins();
            if !all && widths.groups.get(index).is_some_and(|width| left >= *width) {
                left = 0;
            }
            let forced = group.branches.iter().find(|b| forced.contains(b));
            for branch in &group.branches {
                let width = widths.branches.get(*branch).copied().unwrap_or(1);
                let chosen = match forced {
                    Some(forced) => branch == forced,
                    None => all || left < width,
                };
                if let Some(slot) = kept.get_mut(*branch).filter(|_| chosen) {
                    *slot = Some(if forced.is_some() { variant } else { left });
                    if !all {
                        break;
                    }
                }
                if !all {
                    left = left.saturating_sub(width);
                }
            }
        }
        kept.iter().map(Option::is_some).collect()
    }

    /// `source` with the directives, the branches not in `keep` and every
    /// kept `namespace X;` after the first turned into spaces.
    fn masked(&self, source: &str, keep: &[bool]) -> String {
        let kept = |branch: usize| keep.get(branch) == Some(&true);
        let dropped = self.branches.iter().enumerate();
        let namespaces = self.namespaces.iter();
        let mut ranges: Vec<&Range<usize>> = self
            .directives
            .iter()
            .chain(dropped.filter(|(i, _)| !kept(*i)).map(|(_, b)| &b.range))
            .chain(
                namespaces
                    .filter(|(_, branch)| branch.is_none_or(kept))
                    .skip(1)
                    .map(|(line, _)| line),
            )
            .collect();
        ranges.sort_unstable_by_key(|range| range.start);
        let mut out = String::with_capacity(source.len());
        let mut done = 0;
        for range in ranges {
            // A branch holds what is nested in it: blank that once.
            let start = range.start.max(done);
            if start >= range.end {
                continue;
            }
            out.push_str(source.get(done..start).unwrap_or_default());
            let blanked = source.get(start..range.end).unwrap_or_default();
            out.extend(blanked.bytes().map(|byte| match byte {
                b'\n' | b'\r' => char::from(byte),
                _ => ' ',
            }));
            done = range.end;
        }
        out.push_str(source.get(done..).unwrap_or_default());
        out
    }

    fn scan(source: &str) -> Result<Self, Failure> {
        if !source.contains('#') {
            return Ok(Self::default());
        }
        let bytes = source.as_bytes();
        let unpaired = |at: usize| Failure {
            line: line_at(source, at),
            message: "conditional directives do not pair up",
        };
        let mut scan = Scan {
            found: Self::default(),
            brackets: vec![(b'{', 0)],
            fresh: true,
            place: Place {
                bracket: 0,
                last: b';',
            },
            open: Vec::new(),
        };
        // The interpolated strings whose hole is being read, innermost last.
        let mut holes: Vec<Hole> = Vec::new();
        let mut at = if source.starts_with('\u{feff}') { 3 } else { 0 };
        let mut line_start = true;
        while let Some(&byte) = bytes.get(at) {
            if byte.is_ascii_whitespace() {
                line_start |= byte == b'\n';
                at += 1;
                continue;
            }
            let begin = at;
            let rest = bytes.get(at..).unwrap_or_default();
            if line_start && holes.is_empty() {
                let line = at..line_end(bytes, at);
                if byte == b'#' {
                    at = line.end;
                    let start = line.start;
                    scan.directive(source, line)
                        .ok_or_else(|| unpaired(start))?;
                    continue;
                }
                let ends = rest.iter().find(|b| matches!(b, b';' | b'{' | b'\n'));
                if rest.starts_with(b"namespace ") && ends == Some(&b';') {
                    scan.namespace(line);
                }
            }
            line_start = false;
            if rest.starts_with(b"//") {
                at = line_end(bytes, at);
                continue;
            }
            if rest.starts_with(b"/*") {
                at = find(bytes, at + 2, b"*/");
                continue;
            }
            if byte == b'"' {
                if holes.is_empty() {
                    scan.code(begin, byte);
                }
                let (text, start) = Text::open(bytes, at);
                at = text.read(bytes, start, &mut holes);
                continue;
            }
            if byte == b'\'' {
                at = char_end(bytes, at);
            } else if let Some(hole) = holes.last_mut() {
                match byte {
                    b'}' if hole.depth == 0 => {
                        let text = hole.text;
                        holes.pop();
                        at = text.read(bytes, at + text.braces.max(1), &mut holes);
                        continue;
                    }
                    // The format after `:` is text, whatever it looks like.
                    b':' if hole.depth == 0 && rest.get(1) != Some(&b':') => {
                        at += rest
                            .iter()
                            .position(|b| matches!(b, b'}' | b'"' | b'\n'))
                            .unwrap_or(rest.len());
                        continue;
                    }
                    b':' if hole.depth == 0 => at += 1,
                    b'(' | b'[' | b'{' => hole.depth += 1,
                    b')' | b']' | b'}' => hole.depth = hole.depth.saturating_sub(1),
                    _ => {}
                }
                at += 1;
                continue;
            } else {
                at += 1;
            }
            if holes.is_empty() {
                scan.code(begin, byte);
            }
        }
        match scan.open.last() {
            Some(open) => Err(unpaired(open.start)),
            None => Ok(scan.found),
        }
    }
}

/// A position in the code: the innermost open bracket (an index into
/// `Scan::brackets`) and the last byte that is no space, comment or directive.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    bracket: usize,
    last: u8,
}

/// An `#if` whose `#endif` is still ahead.
struct Open {
    group: usize,
    /// Where its `#if` is.
    start: usize,
    entry: Place,
    /// Where the first branch ended, once an `#else` or `#elif` closed it.
    first_end: Option<Place>,
}

struct Scan {
    found: Conditions,
    /// Every bracket opened so far with the index of the one around it. A
    /// closed bracket's index is never reused, so two equal indexes mean the
    /// code between them is balanced. Index 0 is the file itself.
    brackets: Vec<(u8, usize)>,
    /// Whether a bracket, a `;` or a directive was last: the walk needs the
    /// first code after it.
    fresh: bool,
    place: Place,
    open: Vec<Open>,
}

impl Scan {
    fn code(&mut self, at: usize, byte: u8) {
        let ends = b"()[]{};".contains(&byte);
        if ends || self.fresh || byte == b'=' {
            let what = What::Code(byte);
            self.found.steps.push(Step { at, what });
        }
        self.fresh = ends;
        self.place.last = byte;
        if let Some(branch) = self.branch() {
            if let Some(branch) = self.found.branches.get_mut(branch) {
                branch.code = true;
            }
        }
        match byte {
            b'(' | b'[' | b'{' => {
                self.brackets.push((byte, self.place.bracket));
                self.place.bracket = self.brackets.len() - 1;
            }
            b')' | b']' | b'}' => {
                self.place.bracket = self.innermost().1;
            }
            _ => {}
        }
    }

    fn innermost(&self) -> (u8, usize) {
        self.brackets
            .get(self.place.bracket)
            .copied()
            .unwrap_or((b'{', 0))
    }

    /// The branch being read.
    fn branch(&self) -> Option<usize> {
        let group = self.found.groups.get(self.open.last()?.group)?;
        group.branches.last().copied()
    }

    /// A file has one `namespace X;`: branches that declare their own are
    /// never read together, or one would hold the types of the other.
    fn namespace(&mut self, line: Range<usize>) {
        self.found.namespaces.push((line, self.branch()));
        for open in &self.open {
            if let Some(group) = self.found.groups.get_mut(open.group) {
                group.whole = false;
            }
        }
    }

    /// Reads the directive on `line`. `None` when it has no `#if` to match.
    fn directive(&mut self, source: &str, line: Range<usize>) -> Option<()> {
        let text = source.get(line.clone())?.trim_start_matches('#').trim();
        let word_end = text
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(text.len());
        match text.get(..word_end)? {
            "if" => {
                let condition = Condition::parse(text.get(word_end..)?, &mut self.found.symbols);
                self.found.groups.push(Group {
                    start: line.start,
                    parent: self.branch(),
                    branches: Vec::new(),
                    conditions: vec![condition],
                    moves: false,
                    whole: self.innermost().0 == b'{'
                        && matches!(self.place.last, b';' | b'{' | b'}' | b']' | b':' | b','),
                    has_else: false,
                });
                self.open.push(Open {
                    group: self.found.groups.len() - 1,
                    start: line.start,
                    entry: self.place,
                    first_end: None,
                });
                self.step(line.start, What::If(self.found.groups.len() - 1));
                self.start_branch(line.end)?;
            }
            // `#elseif` is the spelling of `dotnet new` templates.
            word @ ("elif" | "elseif" | "else") => {
                self.end_branch(line.start)?;
                let group = self.found.groups.get_mut(self.open.last()?.group)?;
                group.has_else = word == "else";
                if !group.has_else {
                    let condition = text.get(word_end..)?;
                    let condition = Condition::parse(condition, &mut self.found.symbols);
                    group.conditions.push(condition);
                }
                self.place = self.open.last()?.entry;
                self.start_branch(line.end)?;
            }
            "endif" => {
                self.end_branch(line.start)?;
                let group = self.open.last()?.group;
                if !self.found.groups.get(group)?.has_else {
                    self.start_branch(line.start)?;
                }
                self.step(line.start, What::EndIf(group));
                let closed = self.open.pop()?;
                let group = self.found.groups.get_mut(group)?;
                let moves = group.moves;
                // Also in a branch that is not the first, which `first_end`
                // does not tell.
                if let Some(outer) = self.open.last() {
                    self.found.groups.get_mut(outer.group)?.moves |= moves;
                }
                self.place = closed.first_end?;
            }
            _ => return Some(()),
        }
        self.found.directives.push(line);
        Some(())
    }

    fn start_branch(&mut self, start: usize) -> Option<()> {
        let index = self.open.last()?.group;
        let group = self.found.groups.get_mut(index)?;
        self.found.branches.push(Branch {
            range: start..start,
            group: index,
            position: group.branches.len(),
            code: false,
        });
        let branch = self.found.branches.len() - 1;
        group.branches.push(branch);
        self.step(start, What::Branch(branch));
        Some(())
    }

    fn step(&mut self, at: usize, what: What) {
        self.found.steps.push(Step { at, what });
        self.fresh = true;
    }

    fn end_branch(&mut self, end: usize) -> Option<()> {
        let branch = self.branch()?;
        self.found.branches.get_mut(branch)?.range.end = end;
        let place = self.place;
        let open = self.open.last_mut()?;
        open.first_end.get_or_insert(place);
        let group = self.found.groups.get_mut(open.group)?;
        group.moves |= place.bracket != open.entry.bracket;
        group.whole &= place == open.entry
            || (place.bracket == open.entry.bracket
                && matches!(place.last, b';' | b'}' | b']' | b','));
        Some(())
    }
}

/// The hole of an interpolated string.
struct Hole {
    text: Text,
    /// Brackets open inside the hole.
    depth: usize,
}

/// How a string literal is written.
#[derive(Clone, Copy)]
struct Text {
    verbatim: bool,
    /// The quotes around a raw string, else 0.
    raw: usize,
    /// The braces that open a hole: 0 in a string without holes.
    braces: usize,
}

impl Text {
    /// The literal whose first quote is at `at`, and where its text starts.
    fn open(bytes: &[u8], at: usize) -> (Self, usize) {
        let prefix = bytes.iter().take(at).rev();
        let prefix = prefix.take_while(|b| matches!(b, b'@' | b'$'));
        let (mut verbatim, mut braces) = (false, 0);
        for byte in prefix {
            verbatim |= *byte == b'@';
            braces += usize::from(*byte == b'$');
        }
        let quotes = run(bytes, at, b'"');
        let raw = if verbatim || quotes < 3 { 0 } else { quotes };
        let text = Self {
            verbatim,
            raw,
            braces,
        };
        (text, at + raw.max(1))
    }

    /// Past the closing quote, or in the next hole, which joins `holes`. An
    /// unclosed one-line string ends with its line.
    fn read(self, bytes: &[u8], mut at: usize, holes: &mut Vec<Hole>) -> usize {
        while let Some(&byte) = bytes.get(at) {
            match byte {
                b'"' if self.raw > 0 => {
                    let quotes = run(bytes, at, b'"');
                    at += quotes;
                    if quotes >= self.raw {
                        return at;
                    }
                }
                b'"' if self.verbatim && bytes.get(at + 1) == Some(&b'"') => at += 2,
                b'"' => return at + 1,
                b'{' if self.braces > 0 => {
                    let braces = run(bytes, at, b'{');
                    at += braces;
                    // `{{` is an escape, except in a raw string.
                    let opens = if self.raw > 0 {
                        braces >= self.braces
                    } else {
                        braces % 2 == 1
                    };
                    if opens {
                        holes.push(Hole {
                            text: self,
                            depth: 0,
                        });
                        return at;
                    }
                }
                b'\n' if self.raw == 0 && !self.verbatim => return at,
                b'\\' if self.raw == 0 && !self.verbatim => {
                    at += if bytes.get(at + 1) == Some(&b'\n') {
                        1
                    } else {
                        2
                    };
                }
                _ => at += 1,
            }
        }
        bytes.len()
    }
}

/// How many times `byte` repeats from `at`.
fn run(bytes: &[u8], at: usize, byte: u8) -> usize {
    bytes.iter().skip(at).take_while(|b| **b == byte).count()
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    find_byte(bytes, from, b'\n').unwrap_or(bytes.len())
}

fn find_byte(bytes: &[u8], from: usize, byte: u8) -> Option<usize> {
    let rest = bytes.get(from..)?;
    rest.iter().position(|b| *b == byte).map(|n| from + n)
}

/// Past the next `needle` at or after `from`.
fn find(bytes: &[u8], from: usize, needle: &[u8]) -> usize {
    bytes
        .get(from..)
        .and_then(|rest| rest.windows(needle.len()).position(|w| w == needle))
        .map_or(bytes.len(), |n| from + n + needle.len())
}

/// Past the character literal at `at`; only past its quote when it is not
/// closed within the few bytes one can take.
fn char_end(bytes: &[u8], at: usize) -> usize {
    let escaped = bytes.get(at + 1) == Some(&b'\\');
    let from = at + if escaped { 3 } else { 2 };
    (from..from + 9)
        .take_while(|i| bytes.get(*i).is_some_and(|b| *b != b'\n'))
        .find(|i| bytes.get(*i) == Some(&b'\''))
        .map_or(at + 1, |end| end + 1)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    /// The text of every reading, whitespace collapsed.
    fn readings(source: &str) -> Vec<String> {
        let conditions = Conditions::scan(source).unwrap();
        let widths = conditions.widths(true);
        (0..widths.total)
            .map(|variant| {
                let masked = conditions.masked(source, &conditions.variant(variant, &widths));
                assert_eq!(masked.len(), source.len(), "offsets moved");
                let breaks = |s: &str| s.match_indices('\n').map(|(i, _)| i).collect::<Vec<_>>();
                assert_eq!(breaks(&masked), breaks(source), "lines moved");
                masked.split_whitespace().collect::<Vec<_>>().join(" ")
            })
            .collect()
    }

    #[test]
    fn whole_branches_are_read_together() {
        assert_eq!(
            readings("class A {\n#if X // é\n int a;\n#elif Y\n int b;\n#else\n int c;\n#endif\n}"),
            ["class A { int a; int b; int c; }"]
        );
    }

    #[test]
    fn branches_that_split_a_construct_are_read_in_turn() {
        for (source, expected) in [
            (
                "#if X\nclass A\n#else\nclass B\n#endif\n{ }",
                ["class A { }", "class B { }"],
            ),
            (
                "void M(int a,\n#if X\nint b,\n#else\nlong b,\n#endif\nint c);",
                ["void M(int a, int b, int c);", "void M(int a, long b, int c);"],
            ),
            // The n-th branches go together.
            (
                "#if X\nclass A {\n#else\nclass B { {\n#endif\nint c;\n#if X\n}\n#else\n} }\n#endif",
                ["class A { int c; }", "class B { { int c; } }"],
            ),
            (
                "#if X\nnamespace A;\nclass C;\n#else\nnamespace B;\nclass D;\n#endif\nclass E;",
                ["namespace A; class C; class E;", "namespace B; class D; class E;"],
            ),
        ] {
            assert_eq!(readings(source), expected);
        }
    }

    #[test]
    fn nested_groups_are_read_for_each_outer_branch() {
        assert_eq!(
            readings("int x =\n#if A\n1\n#else\n#if B\n2\n#else\n3\n#endif\n#endif\n;"),
            ["int x = 1 ;", "int x = 2 ;", "int x = 3 ;"]
        );
    }

    #[test]
    fn directives_in_strings_and_comments_are_text() {
        for source in [
            "/*\n#if X\n*/",
            "var a = @\"\"\"q\n#if X\n\";",
            "var a = $@\"\n#else\n\";",
            "var a = $@\"{F(@\"\n#if X\n\")}\n#if Y\n\";",
            "var a = \"\"\"\"\n\"\"\"\n#endif\n\"\"\"\";",
            "var a = $$\"\"\"\n{ {{F(\"}}\")}} }\n#endif\n\"\"\";",
            "#region Don't {\n#pragma warning disable\n#endregion",
        ] {
            assert!(
                Conditions::scan(source).unwrap().groups.is_empty(),
                "{source}"
            );
        }
    }

    #[test]
    fn literals_never_hide_a_directive() {
        for literal in [
            r#"$"{Url("//")}""#,
            r#"$"{Url("/*")}""#,
            r#"$@"{Url(@"//x")}""#,
            r#"@$"""{Url("/*")}""#,
            r#"$"{(a ? "{" : $"{b["}"]}//")}/*""#,
            r#"$"{{//{a:yyyy//MM}{{""#,
            r#"$"{a:'}""#,
            r#"$"{a, 5:#,##0.0}{global::A.B("/*")}""#,
            r#"$"{x switch { 1 => "/*", _ => '"' }}""#,
            r#""\"/*" + '"' + '\'' + '\u0022' + "//""#,
            r##"$$"""{{Url("/*")}} {/*} "" """"##,
            r#"@"\" + "/*""#,
            r#""" + "/*""#,
        ] {
            let source = format!("var u = {literal};\n#if X\nint a;\n#else\nint b;\n#endif\n");
            assert_eq!(
                Conditions::scan(&source).unwrap().branches.len(),
                2,
                "{literal}"
            );
        }
    }

    #[test]
    fn a_branch_without_else_is_left_out_only_when_it_has_to_be() {
        let read = |source: &str| {
            let mut trees = 0;
            parse_branches(source, |_, _| {
                trees += 1;
                Vec::new()
            })
            .map(|_| trees)
        };
        let lone = "class A { void M(\n#if X\n[N]\n#endif\nint a) { } }";
        assert_eq!(read(lone).unwrap(), 1);
        // `M().N();` or `M();`, and `class A` or `class B`: never both.
        for source in [
            "#if X\nM()\n#else\nM();\n#endif\n#if X\n.N();\n#endif",
            "#if X\nclass A\n#endif\n#if !X\nclass B\n#endif\n{ }",
        ] {
            assert_eq!(read(source).unwrap(), 2, "{source}");
        }
    }

    #[test]
    fn a_branch_the_grammar_skips_is_found() {
        let mut parser = Parser::new();
        let language = tree_sitter_c_sharp::LANGUAGE.into();
        parser.set_language(&language).unwrap();
        for (source, line) in [
            ("#if X\nint a;\n#else\nint b;\n#endif\n", Some(3)),
            ("#if X\nint a;\n # elif Y\nint b;\n#endif\n", Some(3)),
            (
                "var a = @\"\n#else\n\";\nvar b = \"\"\"\n#elif\n\"\"\";",
                None,
            ),
        ] {
            let tree = parser.parse(source, None).unwrap();
            let skipped = skipped_branch(source, tree.root_node());
            assert_eq!(skipped.map(line_of), line, "{source}");
        }
    }

    #[test]
    fn unpaired_directives_are_reported_on_their_line() {
        for (source, line) in [
            ("int b;\n#if X\nint a;", 2),
            ("#endif\n", 1),
            ("#else\n#endif\n", 1),
            ("#if X\n#endif\n#endif", 3),
        ] {
            let failure = Conditions::scan(source).err().expect("unpaired");
            assert_eq!(failure.line, line, "{source}");
        }
    }

    #[test]
    fn hostile_nesting_is_refused_without_multiplying_the_work() {
        let deep = "x;\n#if A\n1;\n#else\n2\n".repeat(200) + &"#endif\n".repeat(200);
        let wide = format!("int a =\n#if A\n1\n{}#endif\n;", "#elif B\n1\n".repeat(64));
        for source in [deep, wide] {
            let mut trees = 0;
            let failure = parse_branches(&source, |_, _| {
                trees += 1;
                Vec::new()
            })
            .err()
            .unwrap();
            assert_eq!((failure.line, failure.message, trees), (2, TOO_MANY, 0));
        }
    }

    #[test]
    fn branches_without_code_do_not_count_as_work() {
        let elifs = "#elif B\n// same\n".repeat(70);
        let value = format!("int a =\n#if A\n1\n{elifs}#else\n2\n#endif\n;");
        let nested = format!("int a =\n#if A\n1\n#else\n#if C\n{elifs}#endif\n2\n#endif\n;");
        let padding = "// padding\n".repeat(400_000);
        let large = format!("{padding}int a =\n#if A\n1\n#elif B\n#elif C\n#else\n2\n#endif\n;");
        for source in [value, nested, large] {
            let mut read = Vec::new();
            parse_branches(&source, |_, text| {
                read.push(
                    text.trim_end()
                        .trim_end_matches(';')
                        .trim_end()
                        .ends_with('2'),
                );
                Vec::new()
            })
            .unwrap();
            assert_eq!(read, [false, true]);
        }
        // Empty branches do not hide the ones with code either.
        let codes = "#elif B\n1\n#elif C\n".repeat(70);
        let source = format!("int a =\n#if A\n1\n{codes}#endif\n;");
        let failure = parse_branches(&source, |_, _| panic!("parsed"))
            .err()
            .unwrap();
        assert_eq!((failure.line, failure.message), (2, TOO_MANY));
    }
}
