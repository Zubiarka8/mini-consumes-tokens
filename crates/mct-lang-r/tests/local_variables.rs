//! Parameters and locals of an R function are `Variable`s of it: `<-`, `=`
//! and `->` bindings and `for` variables. `<<-` assigns in an enclosing
//! scope and binds no local; a nested function keeps its own.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_r::RParser;

fn locals(source: &str) -> Vec<(String, String)> {
    mct_corpus::local_variables(&RParser, "R/shop.R", "r", source)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
        .collect()
}

#[test]
fn parameters_then_locals_of_each_function() {
    let source = "\
total <- 0
pay <- function(prices, rate = 1) {
  sum <- 0
  for (price in prices) {
    sum <- sum + price
  }
  rate * sum -> charged
  count = length(prices)
  total <<- total + charged
  charged
}
";
    assert_eq!(
        locals(source),
        pairs(&[
            ("prices", "pay"),
            ("rate", "pay"),
            ("sum", "pay"),
            ("price", "pay"),
            ("charged", "pay"),
            ("count", "pay"),
        ])
    );
}

#[test]
fn nested_functions_keep_their_own_variables() {
    let source = "\
outer <- function(x) {
  scale <- 2
  inner <- function(y) {
    z <- y * scale
    z
  }
  inner(x)
}
";
    assert_eq!(
        locals(source),
        // The nested function is walked first, so its variables come
        // before the locals of the function around it.
        pairs(&[
            ("x", "outer"),
            ("y", "inner"),
            ("z", "inner"),
            ("scale", "outer"),
        ])
    );
}
