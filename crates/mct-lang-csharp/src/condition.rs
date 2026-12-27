//! The conditions of `#if` and `#elif`, and whether some build meets several
//! at once. A symbol has one value in the whole file: `#define` is only
//! allowed before any code.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// Deeper conditions are opaque, so hostile ones cannot exhaust the stack.
const MAX_DEPTH: usize = 32;
/// Most values tried before giving up on an answer.
const MAX_STEPS: usize = 4096;
/// Most conditions looked at for one file, over all its questions.
const MAX_WORK: usize = 8 << 20;

/// What is left of [`MAX_WORK`].
pub(crate) struct Budget(Cell<usize>);

impl Default for Budget {
    fn default() -> Self {
        Self(Cell::new(MAX_WORK))
    }
}

#[derive(Debug)]
pub(crate) enum Condition {
    Const(bool),
    Symbol(usize),
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Same(Box<Condition>, Box<Condition>),
    /// Whether an `#if` with these conditions takes one of the branches marked,
    /// the last being that of no condition holding.
    Takes(Rc<[Condition]>, Vec<bool>),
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
    pub(crate) fn holds(&self, build: &Build) -> Option<bool> {
        let each = |parts: &[Self], decides: bool| {
            let mut result = Some(!decides);
            for part in parts {
                match part.holds(build) {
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
            Self::Not(inner) => inner.holds(build).map(|value| !value),
            Self::All(parts) => each(parts, false),
            Self::Any(parts) => each(parts, true),
            Self::Same(left, right) => Some(left.holds(build)? == right.holds(build)?),
            Self::Takes(conditions, marked) => {
                for (condition, marked) in conditions.iter().zip(marked) {
                    if condition.holds(build)? {
                        return Some(*marked);
                    }
                }
                Some(marked.get(conditions.len()) == Some(&true))
            }
        }
    }

    /// A symbol it needs the value of.
    fn open(&self, build: &Build) -> Option<usize> {
        match self {
            Self::Const(_) => None,
            Self::Symbol(symbol) => (!build.contains_key(symbol)).then_some(*symbol),
            Self::Not(inner) => inner.open(build),
            Self::All(parts) | Self::Any(parts) => parts.iter().find_map(|part| part.open(build)),
            Self::Same(left, right) => left.open(build).or_else(|| right.open(build)),
            Self::Takes(conditions, _) => conditions.iter().find_map(|part| part.open(build)),
        }
    }
}

/// A build in which every condition has the value next to it, `None` if there
/// is none. The error is not knowing.
pub(crate) fn build(wanted: &[(&Condition, bool)], budget: &Budget) -> Result<Option<Build>, ()> {
    let mut build = Build::new();
    // The symbols given a value, and whether the other one is still to try.
    let mut trail: Vec<(usize, bool)> = Vec::new();
    for _ in 0..MAX_STEPS {
        let left = budget.0.get().checked_sub(wanted.len()).ok_or(())?;
        budget.0.set(left);
        let mut open = None;
        let mut fails = false;
        for (condition, value) in wanted {
            match condition.holds(&build) {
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
        Some(Condition::Any(parts))
    }

    fn all(&mut self, depth: usize) -> Option<Condition> {
        let mut parts = vec![self.same(depth)?];
        while self.take("&&") {
            parts.push(self.same(depth)?);
        }
        Some(Condition::All(parts))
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
        build(wanted, &Budget::default())
    }

    #[test]
    fn the_questions_of_one_file_share_a_budget() {
        let mut symbols = HashMap::new();
        let condition = Condition::parse("A", &mut symbols);
        let budget = Budget(Cell::new(3));
        assert!(build(&[(&condition, true)], &budget).unwrap().is_some());
        assert_eq!(build(&[(&condition, true)], &budget), Err(()));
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

    #[test]
    fn an_if_takes_its_first_true_branch_or_the_last_one() {
        let mut symbols = HashMap::new();
        let conditions: Rc<[Condition]> = ["A", "B"]
            .map(|text| Condition::parse(text, &mut symbols))
            .into();
        let takes = |marked: [bool; 3]| Condition::Takes(Rc::clone(&conditions), marked.to_vec());
        let (a, b) = (*symbols.get("A").unwrap(), *symbols.get("B").unwrap());
        let last = solve(&[(&takes([false, false, true]), true)]).unwrap();
        assert_eq!(last, Some(Build::from([(a, false), (b, false)])));
        let second = solve(&[(&takes([false, true, false]), true)]).unwrap();
        assert_eq!(second, Some(Build::from([(a, false), (b, true)])));
        let both = [
            (&takes([true, false, false]), true),
            (&takes([false, true, true]), true),
        ];
        assert_eq!(solve(&both), Ok(None));
    }
}
