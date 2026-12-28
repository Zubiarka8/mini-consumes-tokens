//! The conditions of `#if` and `#elif`, and whether some build meets several
//! at once. A symbol has one value in the whole file: `#define` is only
//! allowed before any code.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// Deeper conditions are opaque, so hostile ones cannot exhaust the stack.
const MAX_DEPTH: usize = 32;
/// Most values tried before giving up on an answer.
const MAX_STEPS: usize = 4096;
/// Most parts of conditions looked at for one file, over all its questions.
const MAX_WORK: usize = 16 << 20;
/// The same for [`simplify`], which can do without an answer.
const MAX_SIMPLIFY_WORK: usize = 1 << 20;

/// What is left of [`MAX_WORK`].
pub(crate) struct Budget(Cell<usize>);

impl Budget {
    pub(crate) fn spend(&self, work: usize) -> Result<(), ()> {
        self.0.set(self.0.get().checked_sub(work).ok_or(())?);
        Ok(())
    }

    /// Trades what is left of both.
    pub(crate) fn swap(&self, other: &Self) {
        self.0.swap(&other.0);
    }

    /// Counts one more; the next [`Budget::spend`] tells if it was too much.
    fn tick(&self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self(Cell::new(MAX_WORK))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Condition {
    Const(bool),
    Symbol(usize),
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Same(Box<Condition>, Box<Condition>),
}

/// The value of each symbol; one without a value can have either.
pub(crate) type Build = HashMap<usize, bool>;

impl Condition {
    /// Text that is no condition of the language is a symbol of its own: it
    /// holds or not, and nothing else is known of it.
    pub(crate) fn parse(text: &str, symbols: &mut HashMap<String, usize>) -> Self {
        let text = text.split("//").next().unwrap_or_default().trim();
        let tokens = tokens(text);
        let mut parser = Parser {
            tokens: &tokens,
            symbols,
        };
        match parser.any(0) {
            Some(condition) if parser.tokens.is_empty() => condition,
            _ => parser.symbol(text),
        }
    }

    /// `None` when it depends on a symbol without a value.
    pub(crate) fn holds(&self, build: &Build, budget: &Budget) -> Option<bool> {
        budget.tick();
        let each = |parts: &[Self], decides: bool| {
            let mut result = Some(!decides);
            for part in parts {
                match part.holds(build, budget) {
                    Some(value) if value == decides => return Some(decides),
                    Some(_) => {}
                    None => result = None,
                }
            }
            result
        };
        match self {
            Self::Const(value) => Some(*value),
            Self::Symbol(symbol) => build.get(symbol).copied(),
            Self::Not(inner) => inner.holds(build, budget).map(|value| !value),
            Self::All(parts) => each(parts, false),
            Self::Any(parts) => each(parts, true),
            Self::Same(left, right) => {
                Some(left.holds(build, budget)? == right.holds(build, budget)?)
            }
        }
    }

    /// A symbol it needs the value of.
    pub(crate) fn open(&self, build: &Build) -> Option<usize> {
        match self {
            Self::Const(_) => None,
            Self::Symbol(symbol) => (!build.contains_key(symbol)).then_some(*symbol),
            Self::Not(inner) => inner.open(build),
            Self::All(parts) | Self::Any(parts) => parts.iter().find_map(|part| part.open(build)),
            Self::Same(left, right) => left.open(build).or_else(|| right.open(build)),
        }
    }

    fn has_const(&self) -> bool {
        match self {
            Self::Const(_) => true,
            Self::Symbol(_) => false,
            Self::Not(inner) => inner.has_const(),
            Self::All(parts) | Self::Any(parts) => parts.iter().any(Self::has_const),
            Self::Same(left, right) => left.has_const() || right.has_const(),
        }
    }

    /// Calls `each` with every symbol in it.
    pub(crate) fn symbols(&self, each: &mut impl FnMut(usize)) {
        match self {
            Self::Const(_) => {}
            Self::Symbol(symbol) => each(*symbol),
            Self::Not(inner) => inner.symbols(each),
            Self::All(parts) | Self::Any(parts) => parts.iter().for_each(|p| p.symbols(each)),
            Self::Same(left, right) => {
                left.symbols(each);
                right.symbols(each);
            }
        }
    }
}

/// `from` with the values it takes for every condition to have the value next
/// to it, `None` if there are none. The error is not knowing.
pub(crate) fn build(
    wanted: &[(&Condition, bool)],
    from: &Build,
    budget: &Budget,
) -> Result<Option<Build>, ()> {
    let mut build = from.clone();
    // The symbols given a value, and whether the other one is still to try.
    let mut trail: Vec<(usize, bool)> = Vec::new();
    for _ in 0..MAX_STEPS {
        budget.spend(1)?;
        let mut open = None;
        let mut fails = false;
        for (condition, value) in wanted {
            match condition.holds(&build, budget) {
                Some(found) if found != *value => {
                    fails = true;
                    break;
                }
                Some(_) => {}
                None => open = open.or_else(|| condition.open(&build)),
            }
        }
        if fails {
            // Back to the last symbol with a value left to try.
            loop {
                let Some((symbol, other)) = trail.pop() else {
                    return Ok(None);
                };
                if other {
                    build.insert(symbol, true);
                    trail.push((symbol, false));
                    break;
                }
                build.remove(&symbol);
            }
        } else if let Some(symbol) = open {
            build.insert(symbol, false);
            trail.push((symbol, true));
        } else {
            return Ok(Some(build));
        }
    }
    Err(())
}

/// Puts one symbol in place of each part of `conditions` whose symbols are
/// nowhere but in that same part: its value is all that matters, and there are
/// many ways to get it. `A && B || C && D` has seven that a file may not need.
pub(crate) fn simplify(conditions: &mut [&mut Condition]) {
    let mut parts = Parts::default();
    for condition in conditions.iter() {
        parts.count(condition);
    }
    let simple: Vec<_> = conditions.iter().map(|c| parts.simple(c)).collect();
    drop(parts);
    for (condition, simple) in conditions.iter_mut().zip(simple) {
        **condition = simple;
    }
}

struct Parts<'c> {
    /// How often each symbol, and each part with several, is in the file.
    symbols: HashMap<usize, usize>,
    parts: HashMap<&'c Condition, usize>,
    /// What stands for the parts done so far: a part is the same everywhere.
    done: HashMap<&'c Condition, Condition>,
    budget: Budget,
}

impl Default for Parts<'_> {
    fn default() -> Self {
        Self {
            symbols: HashMap::new(),
            parts: HashMap::new(),
            done: HashMap::new(),
            budget: Budget(Cell::new(MAX_SIMPLIFY_WORK)),
        }
    }
}

impl<'c> Parts<'c> {
    fn count(&mut self, condition: &'c Condition) {
        match condition {
            Condition::Const(_) => return,
            Condition::Symbol(symbol) => {
                *self.symbols.entry(*symbol).or_default() += 1;
                return;
            }
            Condition::Not(inner) => return self.count(inner),
            Condition::All(parts) | Condition::Any(parts) => {
                parts.iter().for_each(|part| self.count(part));
            }
            Condition::Same(left, right) => {
                self.count(left);
                self.count(right);
            }
        }
        *self.parts.entry(condition).or_default() += 1;
    }

    fn simple(&mut self, condition: &'c Condition) -> Condition {
        if let Some(simple) = self.done.get(condition) {
            return simple.clone();
        }
        let simple = match condition {
            Condition::Const(_) | Condition::Symbol(_) => return condition.clone(),
            Condition::Not(inner) => return Condition::Not(Box::new(self.simple(inner))),
            Condition::All(parts) => {
                Condition::All(parts.iter().map(|part| self.simple(part)).collect())
            }
            Condition::Any(parts) => {
                Condition::Any(parts.iter().map(|part| self.simple(part)).collect())
            }
            Condition::Same(left, right) => {
                Condition::Same(Box::new(self.simple(left)), Box::new(self.simple(right)))
            }
        };
        let mut own: HashMap<usize, usize> = HashMap::new();
        condition.symbols(&mut |symbol| *own.entry(symbol).or_default() += 1);
        let times = self.parts.get(condition).copied().unwrap_or(1);
        let private = own
            .iter()
            .all(|(symbol, count)| self.symbols.get(symbol) == Some(&(count * times)));
        let simple = match own.keys().min() {
            Some(symbol) if private => self.value(&simple, *symbol).unwrap_or(simple),
            _ => simple,
        };
        self.done.insert(condition, simple.clone());
        simple
    }

    /// `symbol` if `condition` can have both values, or the only one. `None`
    /// is not knowing.
    fn value(&self, condition: &Condition, symbol: usize) -> Option<Condition> {
        let mut seen = HashSet::new();
        let mut once = !condition.has_const();
        condition.symbols(&mut |symbol| once &= seen.insert(symbol));
        let can = |value| {
            // Symbols that are there once do not depend on each other.
            let found = || build(&[(condition, value)], &Build::new(), &self.budget);
            Some(once || found().ok()?.is_some())
        };
        Some(match (can(true)?, can(false)?) {
            (true, true) => Condition::Symbol(symbol),
            (holds, _) => Condition::Const(holds),
        })
    }
}

fn tokens(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let length = if word(first) {
            rest.find(|c| !word(c)).unwrap_or(rest.len())
        } else if ["&&", "||", "==", "!="].iter().any(|t| rest.starts_with(t)) {
            2
        } else {
            first.len_utf8()
        };
        let (token, after) = rest.split_at(length);
        tokens.push(token);
        rest = after.trim_start();
    }
    tokens
}

/// The only one of `parts`, or `all` of them.
fn alone(mut parts: Vec<Condition>, all: fn(Vec<Condition>) -> Condition) -> Condition {
    match parts.pop() {
        Some(part) if parts.is_empty() => part,
        last => {
            parts.extend(last);
            all(parts)
        }
    }
}

struct Parser<'t, 's> {
    tokens: &'t [&'t str],
    symbols: &'s mut HashMap<String, usize>,
}

impl Parser<'_, '_> {
    fn take(&mut self, token: &str) -> bool {
        let found = self.tokens.first() == Some(&token);
        if found {
            self.tokens = self.tokens.get(1..).unwrap_or_default();
        }
        found
    }

    fn symbol(&mut self, name: &str) -> Condition {
        let next = self.symbols.len();
        Condition::Symbol(*self.symbols.entry(name.to_string()).or_insert(next))
    }

    fn any(&mut self, depth: usize) -> Option<Condition> {
        let mut parts = vec![self.all(depth)?];
        while self.take("||") {
            parts.push(self.all(depth)?);
        }
        Some(alone(parts, Condition::Any))
    }

    fn all(&mut self, depth: usize) -> Option<Condition> {
        let mut parts = vec![self.same(depth)?];
        while self.take("&&") {
            parts.push(self.same(depth)?);
        }
        Some(alone(parts, Condition::All))
    }

    fn same(&mut self, depth: usize) -> Option<Condition> {
        let left = self.one(depth)?;
        let differs = self.take("!=");
        if !differs && !self.take("==") {
            return Some(left);
        }
        let same = Condition::Same(Box::new(left), Box::new(self.one(depth)?));
        Some(if differs {
            Condition::Not(Box::new(same))
        } else {
            same
        })
    }

    fn one(&mut self, depth: usize) -> Option<Condition> {
        if depth > MAX_DEPTH {
            return None;
        }
        if self.take("!") {
            return Some(Condition::Not(Box::new(self.one(depth + 1)?)));
        }
        if self.take("(") {
            let inner = self.any(depth + 1)?;
            return self.take(")").then_some(inner);
        }
        let word = *self.tokens.first()?;
        self.take(word);
        match word {
            "true" => Some(Condition::Const(true)),
            "false" => Some(Condition::Const(false)),
            _ if word.starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                Some(self.symbol(word))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn solve(wanted: &[(&Condition, bool)]) -> Result<Option<Build>, ()> {
        build(wanted, &Build::new(), &Budget::default())
    }

    #[test]
    fn the_questions_of_one_file_share_a_budget() {
        let mut symbols = HashMap::new();
        let condition = Condition::parse("A", &mut symbols);
        let budget = Budget(Cell::new(5));
        assert!(build(&[(&condition, true)], &Build::new(), &budget)
            .unwrap()
            .is_some());
        assert_eq!(
            build(&[(&condition, true)], &Build::new(), &budget),
            Err(())
        );
    }

    /// Whether some build meets every one of `conditions`.
    fn possible(conditions: &[&str]) -> Result<bool, ()> {
        let mut symbols = HashMap::new();
        let parse = |text: &&str| Condition::parse(text, &mut symbols);
        let parsed: Vec<_> = conditions.iter().map(parse).collect();
        let wanted: Vec<_> = parsed.iter().map(|c| (c, true)).collect();
        solve(&wanted).map(|build| build.is_some())
    }

    #[test]
    fn conditions_are_met_together_only_when_a_build_can() {
        for together in [
            &["X", "Y"][..],
            &["X || Y", "!X"],
            &["(A && !B) || (!A && B)", "B"],
            &["A == B", "!A", "!B"],
            &["A != B", "A"],
            &["true", "X // !X"],
            &["NET8_0_OR_GREATER", "!NET8_0"],
        ] {
            assert_eq!(possible(together), Ok(true), "{together:?}");
        }
        for never in [
            &["X", "!X"][..],
            &["X && Y", "!Y"],
            &["X || Y", "!X", "!Y"],
            &["A == B", "A", "!B"],
            &["A != B", "A == true", "B == true"],
            &["false"],
            &["!(A || B)", "B"],
        ] {
            assert_eq!(possible(never), Ok(false), "{never:?}");
        }
    }

    /// Simplified together, conditions can have the same values together.
    #[test]
    fn simplified_conditions_have_the_values_they_had() {
        for (texts, left) in [
            // The symbols that are left in all of them.
            (&["(A && B) || (C && D)"][..], 1),
            (&["(A && B) || (C && D)", "!((A && B) || (C && D))"], 1),
            (&["(A && B) || (C && D)", "(A && B)"], 2),
            (&["(A && B) || (C && D)", "A"], 3),
            (&["(A && B) || (A && C)", "D"], 2),
            (&["(A && B) || (A && C)", "B || C"], 3),
            (&["A || !A", "B && !B", "C || true"], 0),
            (&["A == B", "A != B", "!(A == B) || C"], 2),
            (&["A && B", "B && A"], 2),
            (&["(A || B) && (C == D)", "(C == D) || E", "A || B"], 3),
        ] {
            let mut symbols = HashMap::new();
            let parse = |text: &&str| Condition::parse(text, &mut symbols);
            let before: Vec<_> = texts.iter().map(parse).collect();
            let mut after = before.clone();
            simplify(&mut after.iter_mut().collect::<Vec<_>>());
            let mut found = HashSet::new();
            for condition in &after {
                condition.symbols(&mut |symbol| {
                    found.insert(symbol);
                });
            }
            assert_eq!(found.len(), left, "{texts:?} {after:?}");
            for values in 0..1 << texts.len() {
                let can = |conditions: &[Condition]| {
                    let wanted = conditions.iter().enumerate();
                    let wanted = wanted.map(|(bit, c)| (c, values & (1 << bit) != 0));
                    solve(&wanted.collect::<Vec<_>>()).unwrap().is_some()
                };
                assert_eq!(can(&before), can(&after), "{texts:?} {values:b}");
            }
        }
    }

    #[test]
    fn what_is_no_condition_is_only_equal_to_itself() {
        assert_eq!(possible(&["A +", "!A"]), Ok(true));
        assert_eq!(possible(&["", "A &&", "(B"]), Ok(true));
        let deep = format!("{}A", "!".repeat(100_000));
        assert_eq!(possible(&[&deep, "A"]), Ok(true));
        let nested = "(".repeat(100_000);
        assert_eq!(possible(&[&nested, "A"]), Ok(true));
        let long = vec!["A"; 100_000].join(" && ");
        assert_eq!(possible(&[&long, "!A"]), Ok(false));
    }

    #[test]
    fn a_question_too_hard_has_no_answer() {
        // Pigeons in fewer holes: every value has to be tried.
        let hole = |pigeon: usize, hole: usize| format!("P{pigeon}_{hole}");
        let (pigeons, holes) = (9, 8);
        let mut clauses = Vec::new();
        for p in 0..pigeons {
            let any: Vec<_> = (0..holes).map(|h| hole(p, h)).collect();
            clauses.push(any.join(" || "));
            for other in 0..p {
                clauses
                    .extend((0..holes).map(|h| format!("!{} || !{}", hole(p, h), hole(other, h))));
            }
        }
        let clauses: Vec<_> = clauses.iter().map(String::as_str).collect();
        assert_eq!(possible(&clauses), Err(()));
    }
}
