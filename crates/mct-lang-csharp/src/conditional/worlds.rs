//! Which declarations a file can have open at each `#if`. The brackets and the
//! headers are followed through every branch, keeping apart the builds that end
//! in different places, so that each owner a build gives to code is known
//! without parsing that build.

use super::{chosen, too_hard, Conditions, Failure, MAX_VALUES};
use crate::condition::{build, Build};
use mct_core::SymbolId;
use std::collections::{HashMap, HashSet};

/// Something the walk goes by, in the order of the file.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub(super) at: usize,
    pub(super) what: What,
}

#[derive(Clone, Copy)]
pub(super) enum What {
    /// The start, a branch (the last may be the empty one) and the end of an
    /// `#if`, as indexes into the groups and the branches.
    If(usize),
    Branch(usize),
    EndIf(usize),
    /// A bracket, a `;`, a `=`, or the first byte of code after one or a
    /// directive.
    Code(u8),
    /// A declaration that some reading has.
    Declared(SymbolId),
}

/// What the code being read is part of: a declaration, or anything else that
/// starts at an offset.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Header {
    None,
    /// With the branch its name is in, if an `#if` in its header decides that.
    Of(SymbolId, Option<usize>),
    At(usize),
}

/// What is open at a point: equal states read what follows alike.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct State {
    /// The innermost open bracket, an index into [`Brackets::open`].
    bracket: usize,
    header: Header,
    /// Whether the header is past a `=`: a `}` does not end what follows.
    value: bool,
}

impl State {
    fn declare(&mut self, symbol: SymbolId) {
        self.header = Header::Of(symbol, None);
        self.value = false;
    }
}

/// An open bracket: the one around it, and the header it is in.
type Bracket = (usize, u8, Header, bool);

/// Every open bracket some build has. Two that are alike in all are one.
struct Brackets {
    open: Vec<Bracket>,
    known: HashMap<Bracket, usize>,
}

impl Brackets {
    fn new() -> Self {
        Self {
            open: vec![(0, b'{', Header::None, false)],
            known: HashMap::new(),
        }
    }

    /// Reads `byte`, which has `next` as the next one of a step. False if it
    /// closes a bracket that is not open.
    fn step(&mut self, state: &mut State, at: usize, byte: u8, next: Option<u8>) -> bool {
        let mut pairs = true;
        match byte {
            b'(' | b'[' | b'{' => {
                if state.header == Header::None {
                    state.header = Header::At(at);
                }
                // Past its `{`, where a statement started makes no difference.
                let header = match state.header {
                    Header::At(_) if byte == b'{' => Header::None,
                    header => header,
                };
                let bracket = (state.bracket, byte, header, state.value);
                let index = self.open.len();
                let index = *self.known.entry(bracket).or_insert(index);
                if index == self.open.len() {
                    self.open.push(bracket);
                }
                *state = State {
                    bracket: index,
                    ..START
                };
            }
            b')' | b']' | b'}' => {
                let around = self.open.get(state.bracket).copied();
                let (bracket, open, header, value) =
                    around.unwrap_or((0, b'{', Header::None, false));
                pairs = state.bracket != 0
                    && matches!((open, byte), (b'(', b')') | (b'[', b']') | (b'{', b'}'));
                // `new A { }.B()` goes on, and so does `int P { get; } = 1`.
                let ends = byte == b'}' && !value && next != Some(b'=');
                *state = State {
                    bracket,
                    header: if ends { Header::None } else { header },
                    value,
                };
            }
            b';' => {
                if self.open.get(state.bracket).is_some_and(|b| b.1 == b'{') {
                    state.header = Header::None;
                    state.value = false;
                }
            }
            b'=' if matches!(state.header, Header::Of(..)) => state.value = true,
            _ => {
                if state.header == Header::None {
                    state.header = Header::At(at);
                }
            }
        }
        pairs
    }
}

const START: State = State {
    bracket: 0,
    header: Header::None,
    value: false,
};

/// An `#if` being walked.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Frame {
    entry: State,
    /// Whether the code around it is there, and that of the current branch.
    around: bool,
    on: bool,
    /// The branch it takes, `None` where all are read from the same state.
    takes: Option<usize>,
    /// Where the first branch that is there ended.
    end: Option<State>,
}

/// Builds that have the same open.
#[derive(Clone)]
struct World {
    build: Build,
    state: State,
    frames: Vec<Frame>,
}

impl World {
    fn new() -> Self {
        Self {
            build: Build::new(),
            state: START,
            frames: Vec::new(),
        }
    }

    fn on(&self) -> bool {
        self.frames.last().is_none_or(|f| f.on)
    }

    fn enter(&mut self, takes: Option<usize>) {
        self.frames.push(Frame {
            entry: self.state,
            around: self.on(),
            on: false,
            takes,
            end: None,
        });
    }

    fn leave_branch(&mut self) {
        let state = self.state;
        if let Some(frame) = self.frames.last_mut().filter(|f| f.on) {
            frame.end.get_or_insert(state);
        }
    }

    fn branch(&mut self, there: impl FnOnce(&Frame) -> bool) {
        self.leave_branch();
        if let Some(frame) = self.frames.last_mut() {
            frame.on = frame.around && there(frame);
            self.state = frame.entry;
        }
    }

    /// Tells the header apart by `branch` if its `#if` is one of `names`.
    fn name(&mut self, branch: usize, conditions: &Conditions, names: &HashSet<usize>) {
        let group = conditions.branches.get(branch).map(|b| b.group);
        if let Header::Of(_, name) = &mut self.state.header {
            if group.is_some_and(|group| names.contains(&group)) {
                *name = Some(branch);
            }
        }
    }

    fn leave(&mut self) {
        self.leave_branch();
        if let Some(frame) = self.frames.pop() {
            self.state = frame.end.unwrap_or(frame.entry);
        }
    }
}

/// The byte of the next code step, if no directive comes before it.
fn next_code(steps: &[Step], index: usize) -> Option<u8> {
    let mut next = steps.iter().skip(index + 1).map(|step| step.what);
    match next.find(|what| !matches!(what, What::Declared(_)))? {
        What::Code(byte) => Some(byte),
        _ => None,
    }
}

/// Code that a build has with `state` open.
pub(super) struct Question {
    /// The step before the code, and its offset.
    pub(super) step: usize,
    pub(super) at: usize,
    pub(super) state: State,
    pub(super) build: Build,
}

pub(super) struct Walk<'c> {
    conditions: &'c Conditions,
    steps: Vec<Step>,
    /// The `#if`s in a header that decide on the name.
    names: HashSet<usize>,
    brackets: Brackets,
}

impl<'c> Walk<'c> {
    /// `declared` are the starts of the declarations known so far.
    pub(super) fn new(
        conditions: &'c Conditions,
        declared: impl Iterator<Item = (usize, SymbolId)>,
        names: HashSet<usize>,
    ) -> Self {
        let mut known = HashSet::new();
        let declared = declared.filter(|(at, _)| known.insert(*at));
        // Before the code at the same offset, which may be the `[` of an
        // attribute.
        let mut steps: Vec<Step> = declared
            .map(|(at, id)| Step {
                at,
                what: What::Declared(id),
            })
            .collect();
        steps.extend(&conditions.steps);
        steps.sort_by_key(|step| step.at);
        Self {
            conditions,
            steps,
            names,
            brackets: Brackets::new(),
        }
    }

    /// What each step after which code is asked for has open in the reading
    /// with `keep`.
    pub(super) fn reading(&mut self, keep: &[bool]) -> HashMap<usize, State> {
        let kept = |b: usize| keep.get(b) == Some(&true);
        let mut world = World::new();
        let mut found = HashMap::new();
        for (index, step) in self.steps.iter().enumerate() {
            match step.what {
                What::If(_) => world.enter(None),
                What::Branch(branch) => {
                    world.branch(|_| kept(branch));
                    world.name(branch, self.conditions, &self.names);
                }
                What::EndIf(group) => {
                    let group = self.conditions.groups.get(group);
                    debug_assert!(!world.on() || group.and_then(|g| chosen(g, keep)).is_some());
                    world.leave();
                }
                What::Code(byte) if world.on() => {
                    let next = next_code(&self.steps, index);
                    self.brackets.step(&mut world.state, step.at, byte, next);
                    continue;
                }
                What::Declared(id) if world.on() => {
                    world.state.declare(id);
                    continue;
                }
                What::Code(_) | What::Declared(_) => continue,
            }
            if world.on() {
                found.insert(index, world.state);
            }
        }
        found
    }

    /// The step that [`Walk::questions`] asks about for the code from each
    /// offset on, if there is one.
    pub(super) fn asked(&self, splits: &[bool]) -> Vec<(usize, Option<usize>)> {
        let mut asked = Vec::new();
        let mut around = Vec::new();
        let mut current = None;
        for (index, step) in self.steps.iter().enumerate() {
            match step.what {
                What::If(_) => around.push(current),
                What::Branch(branch) => {
                    let code = self.conditions.branches.get(branch).is_some_and(|b| b.code);
                    let outer = around.last().copied().flatten();
                    current = if code { Some(index) } else { outer };
                }
                What::EndIf(group) => {
                    let outer = around.pop().flatten();
                    let split = splits.get(group) == Some(&true);
                    current = if split { Some(index) } else { outer };
                }
                What::Code(_) | What::Declared(_) => continue,
            }
            asked.push((step.at, current));
        }
        asked
    }

    /// Each owner that a build gives to the code of a branch, or to the code
    /// after an `#if` of `splits`, whose branches end in different places.
    pub(super) fn questions(
        &mut self,
        source: &str,
        splits: &[bool],
    ) -> Result<Vec<Question>, Failure> {
        let (questions, _) = self.follow(source, splits, Build::new(), None)?;
        Ok(questions)
    }

    /// Builds with the values in `from` and what `question` asks for, whose
    /// brackets pair up to the end of the file. If there is none, no build
    /// that is valid has it.
    pub(super) fn whole(
        &mut self,
        source: &str,
        splits: &[bool],
        from: Build,
        question: &Question,
    ) -> Result<Vec<Build>, Failure> {
        let mut splits = splits.to_vec();
        // The code is there only in the builds that take the branches around it.
        let mut around = self.conditions.branch_at(question.at);
        while let Some(branch) = around.and_then(|b| self.conditions.branches.get(b)) {
            if let Some(split) = splits.get_mut(branch.group) {
                *split = true;
            }
            let group = self.conditions.groups.get(branch.group);
            around = group.and_then(|g| g.parent);
        }
        let (_, worlds) = self.follow(source, &splits, from, Some(question))?;
        let closed = worlds.into_iter().filter(|w| w.state.bracket == 0);
        Ok(closed.map(|w| w.build).collect())
    }

    /// The questions, and the builds at the end of the file. With a `target`,
    /// only builds that have it and whose brackets pair up are followed.
    fn follow(
        &mut self,
        source: &str,
        splits: &[bool],
        from: Build,
        target: Option<&Question>,
    ) -> Result<(Vec<Question>, Vec<World>), Failure> {
        let conditions = self.conditions;
        let last_use = conditions.last_use();
        let mut worlds = vec![World {
            build: from,
            ..World::new()
        }];
        let mut questions = Vec::new();
        for index in 0..self.steps.len() {
            let Some(Step { at, what }) = self.steps.get(index).copied() else {
                break;
            };
            let hard = || too_hard(super::line_at(source, at));
            let spend = |work: usize| conditions.budget.spend(work).map_err(|()| hard());
            if worlds.is_empty() {
                break;
            }
            // Following one build is no more than reading the file once.
            spend(worlds.len() - usize::from(target.is_none()))?;
            let mut asks = false;
            match what {
                What::If(group) if splits.get(group) == Some(&true) => {
                    let mut entered = Vec::new();
                    let mut values = 0;
                    for mut world in worlds {
                        if !world.on() {
                            world.enter(None);
                            entered.push(world);
                            continue;
                        }
                        let outcomes = conditions.outcomes(group, world.build.clone());
                        for (takes, build) in outcomes.map_err(|()| hard())? {
                            let mut world = World {
                                build,
                                ..world.clone()
                            };
                            world.enter(Some(takes));
                            let size = world.frames.len() + world.build.len();
                            spend(size)?;
                            values += size;
                            entered.push(world);
                        }
                        if values > MAX_VALUES {
                            return Err(hard());
                        }
                    }
                    worlds = entered;
                }
                What::If(_) => worlds.iter_mut().for_each(|w| w.enter(None)),
                What::Branch(branch) => {
                    for world in &mut worlds {
                        world.branch(|frame| frame.takes.is_none_or(|takes| takes == branch));
                        world.name(branch, conditions, &self.names);
                    }
                    asks = conditions.branches.get(branch).is_some_and(|b| b.code);
                }
                What::EndIf(group) => {
                    worlds.iter_mut().for_each(World::leave);
                    asks = splits.get(group) == Some(&true);
                }
                What::Code(byte) => {
                    let next = next_code(&self.steps, index);
                    worlds.retain_mut(|world| {
                        !world.on()
                            || self.brackets.step(&mut world.state, at, byte, next)
                            || target.is_none()
                    });
                }
                What::Declared(id) => {
                    for world in worlds.iter_mut().filter(|w| w.on()) {
                        world.state.declare(id);
                    }
                }
            }
            // One build stands for all that go on alike: those with the same
            // open and the same symbols, of the ones that are still asked for.
            if worlds.len() > 1 && !matches!(what, What::If(_) | What::Branch(_)) {
                let size = |w: &World| w.build.len() + w.frames.len();
                spend(worlds.iter().map(size).sum())?;
                let used = |symbol: &usize| last_use.get(symbol).is_some_and(|end| at < *end);
                let mut seen = HashSet::new();
                worlds.retain(|world| {
                    let build = world.build.iter().map(|(symbol, value)| (*symbol, *value));
                    let mut build: Vec<_> = build.filter(|(symbol, _)| used(symbol)).collect();
                    build.sort_unstable();
                    seen.insert((world.state, world.frames.clone(), build))
                });
                // Every build gets here: what made them differ no longer counts.
                if let ([world], None) = (worlds.as_mut_slice(), target) {
                    world.build.retain(|symbol, _| used(symbol));
                }
            }
            if let Some(target) = target {
                if index == target.step {
                    worlds.retain(|w| w.on() && w.state == target.state);
                }
                continue;
            }
            if !asks {
                continue;
            }
            let path = conditions.path_to(at);
            let mut asked = HashSet::new();
            for world in worlds.iter().filter(|w| w.on()) {
                if asked.contains(&world.state) {
                    continue;
                }
                let found = build(&path, &world.build, &conditions.budget);
                if let Some(build) = found.map_err(|()| hard())? {
                    asked.insert(world.state);
                    questions.push(Question {
                        step: index,
                        at,
                        state: world.state,
                        build,
                    });
                }
            }
        }
        Ok((questions, worlds))
    }
}
