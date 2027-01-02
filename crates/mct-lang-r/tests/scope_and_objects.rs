//! Regressions found by comparing the parser with R's own `parse()`: calls
//! in defaults and assignment targets, functions used as values, lexical
//! evidence of calls, and the argument forms of S4, R6 and S7 declarations.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId, SymbolKind,
};
use mct_lang_r::RParser;

fn parse(source: &str) -> ParsedFile {
    RParser
        .parse(&SourceFile {
            relative_path: "R/model.R".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

/// `kind parent.name` of every symbol but the module.
fn symbols(parsed: &ParsedFile) -> Vec<String> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind != SymbolKind::Module)
        .map(|s| match &s.parent {
            Some(parent) => format!("{:?} {parent}.{}", s.kind, s.name),
            None => format!("{:?} {}", s.kind, s.name),
        })
        .collect()
}

fn name(parsed: &ParsedFile, id: SymbolId) -> &str {
    &parsed.symbols.iter().find(|s| s.id == id).unwrap().name
}

/// `from -> to` of every relation of `kind`.
fn relations(parsed: &ParsedFile, kind: RelationKind) -> Vec<String> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| format!("{} -> {}", name(parsed, r.from), r.to_name))
        .collect()
}

fn target(parsed: &ParsedFile, kind: RelationKind, to: &str) -> RelationTarget {
    let relation = parsed
        .relations
        .iter()
        .position(|r| r.kind == kind && r.to_name == to)
        .unwrap_or_else(|| panic!("no {kind:?} {to} in {:?}", parsed.relations));
    let found = parsed
        .relation_targets
        .iter()
        .find(|t| t.relation == relation);
    RelationTarget {
        relation: 0,
        ..found.cloned().unwrap_or_default()
    }
}

#[test]
fn calls_in_defaults_and_assignment_targets_are_recorded() {
    let parsed = parse(
        "f <- function(x, n = size(x)) {
  x[[pick(n)]] <- 1
  label(x) <- text(n)
  x$rows[first(x)] = 2
}
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::Calls),
        [
            "f -> size",
            "f -> pick",
            "f -> label<-",
            "f -> text",
            "f -> first"
        ]
    );
}

#[test]
fn a_data_table_column_is_no_variable() {
    let parsed = parse("dt[, total := sum(a)]\nf <- function(d) { d[, share := ratio(b)]; d }\n");
    assert_eq!(symbols(&parsed), ["Function f", "Variable f.d"]);
    assert_eq!(
        relations(&parsed, RelationKind::Calls),
        ["model -> sum", "f -> ratio"]
    );
}

#[test]
fn a_function_used_as_a_value_is_referenced_unless_shadowed() {
    let parsed = parse(
        "helper <- function(x) x
run <- function(xs) {
  inner <- function(y) y
  lapply(xs, inner)
  list(on = helper, xs$helper, helper = 1, y ~ helper)
}
shadowed <- function(helper) lapply(1, helper)
local_value <- function() { helper <- 2; print(helper) }
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        ["run -> inner", "run -> helper"]
    );
    let inner = target(&parsed, RelationKind::References, "inner");
    assert_eq!(inner.qualifier.as_deref(), Some("run"));
    assert_eq!(inner.path.as_deref(), Some("R/model.R"));
}

#[test]
fn a_function_of_another_file_is_referenced_where_r_expects_a_function() {
    let parsed = parse(
        "sapply(xs, score)
Reduce(f = merge_two, xs)
do.call(\"build\", args)
xs |> lapply(clean)
purrr::map(xs, tidy)
head(xs, count)
f <- function(g) Map(g, 1)
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        [
            "model -> score",
            "model -> merge_two",
            "model -> build",
            "model -> clean",
            "model -> tidy"
        ]
    );
    let score = target(&parsed, RelationKind::References, "score");
    assert_eq!(score.kind, Some(SymbolKind::Function));
}

/// R 4.6.2 calls `callback` in every call of the first list and in none of
/// the second (with magrittr for `%>%`).
#[test]
fn a_callback_is_matched_to_its_parameter_as_r_does() {
    for call in [
        "lapply(xs, callback)",
        "lapply(X = xs, callback)",
        "lapply(callback, X = xs)",
        "lapply(xs, FUN = callback)",
        "lapply(FUN = callback, xs)",
        "lapply(xs, FU = callback)",
        "lapply(xs, f = 1, callback)",
        "sapply(simplify = FALSE, xs, callback)",
        "apply(MARGIN = 1, m, callback)",
        "outer(Y = xs, xs, callback)",
        "Map(xs, f = callback)",
        "Reduce(x = xs, callback)",
        "do.call(args = list(1), callback)",
        "xs |> lapply(callback)",
        "xs |> lapply(X = _, callback)",
        "xs %>% lapply(X = ., callback)",
        "callback |> lapply(X = xs)",
        "callback |> lapply(X = xs, FUN = _)",
        "callback |> lapply(FUN = _, xs)",
        "callback |> lapply(X = xs, FU = _)",
        "callback |> do.call(list(1), what = _)",
        "callback %>% lapply(xs, .)",
        "(callback) |> lapply(X = xs)",
        "\"callback\" |> lapply(X = xs, FUN = _)",
        "xs |> rev() |> lapply(callback)",
        "lapply(xs, (callback))",
        "lapply(xs, `callback`)",
        "lapply(xs, \"FUN\" = callback)",
        "lapply(xs, `FUN` = callback)",
    ] {
        let parsed = parse(call);
        assert_eq!(
            relations(&parsed, RelationKind::References),
            ["model -> callback"],
            "{call}"
        );
    }
    for call in [
        "lapply(callback, g$f)",
        "lapply(X = callback, g$f)",
        "lapply(xs, g$f, callback)",
        "lapply(xs, FUN = g$f, callback)",
        "Reduce(g$f, callback)",
        "callback |> lapply(X = _, FUN = g$f)",
        "callback |> lapply(X = _, g$f)",
        "callback |> lapply(X = xs, FUN = g$f, extra = _)",
    ] {
        let parsed = parse(call);
        assert!(
            relations(&parsed, RelationKind::References).is_empty(),
            "{call}"
        );
    }
}

#[test]
fn a_piped_function_of_the_file_is_referenced_once() {
    for call in [
        "callback |> lapply(X = xs)",
        "callback |> lapply(X = xs, FUN = _)",
    ] {
        let parsed = parse(&format!("callback <- function(x) x\n{call}\n"));
        assert_eq!(
            relations(&parsed, RelationKind::References),
            ["model -> callback"],
            "{call}"
        );
        let parsed = parse(&format!("f <- function(callback) {call}\n"));
        assert!(
            relations(&parsed, RelationKind::References).is_empty(),
            "{call}"
        );
    }
}

#[test]
fn calls_carry_the_evidence_their_scope_proves() {
    let parsed = parse(
        "top <- function() 1
run <- function(given) {
  inner <- function() 2
  inner(); top(); given(); other(); stats::sd(1); dplyr::filter(x)
}
",
    );
    let of = |to| target(&parsed, RelationKind::Calls, to);
    assert_eq!(of("inner").qualifier.as_deref(), Some("run"));
    assert_eq!(of("top").path.as_deref(), Some("R/model.R"));
    assert!(of("top").top_level);
    assert!(of("sd").external);
    for unproven in ["given", "other", "filter"] {
        assert_eq!(of(unproven), RelationTarget::default(), "{unproven}");
    }
}

#[test]
fn self_calls_reach_the_method_of_their_class() {
    let parsed = parse(
        "push <- function() 0
Stack <- R6::R6Class(\"Stack\", public = list(
  push = function(x) x,
  add = function(x) { self$push(x); self$inherited(x) }))
",
    );
    let push = target(&parsed, RelationKind::Calls, "push");
    assert_eq!(push.qualifier.as_deref(), Some("Stack"));
    let inherited = target(&parsed, RelationKind::Calls, "inherited");
    assert_eq!(inherited, RelationTarget::default());
}

#[test]
fn s4_declarations_accept_named_arguments() {
    let parsed = parse(
        "setClass(Class = \"Shape\", representation = representation(\"Base\", \"VIRTUAL\", w = \"numeric\"))
setGeneric(name = \"area\", def = function(shape, ...) standardGeneric(\"area\"))
setMethod(f = \"area\", signature = \"Shape\", definition = function(shape, ...) callNextMethod())
setReplaceMethod(\"width\", \"Shape\", function(object, value) object)
setMethod(\"show\", \"Shape\", show_shape)
setClassUnion(\"Any\", c(\"Shape\", \"NULL\"))
",
    );
    assert_eq!(
        symbols(&parsed),
        [
            "Class Shape",
            "Field Shape.w",
            "Function area",
            "Variable area.shape",
            "Variable area....",
            "Method Shape.area",
            "Variable area.shape",
            "Variable area....",
            "Method Shape.width<-",
            "Variable width<-.object",
            "Variable width<-.value",
            "Method Shape.show",
            "Class Any",
        ]
    );
    assert_eq!(
        relations(&parsed, RelationKind::Extends),
        ["Shape -> Base", "Shape -> Any"]
    );
    assert_eq!(
        relations(&parsed, RelationKind::Calls),
        ["area -> standardGeneric", "area -> super"]
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        ["show -> show_shape"]
    );
}

#[test]
fn a_generator_with_another_name_is_a_variable_that_references_its_class() {
    let parsed = parse(
        ".Shape <- setClass(\"Shape\", slots = c(w = \"numeric\"))
Queue <- R6Class(classname = \"QueueImpl\", list(items = start(), size = function() 1))
",
    );
    assert_eq!(
        symbols(&parsed),
        [
            "Class Shape",
            "Field Shape.w",
            "Variable .Shape",
            "Class QueueImpl",
            "Field QueueImpl.items",
            "Method QueueImpl.size",
            "Variable Queue",
        ]
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        [".Shape -> Shape", "Queue -> QueueImpl"]
    );
    assert_eq!(
        relations(&parsed, RelationKind::Calls),
        ["QueueImpl -> start"]
    );
}

#[test]
fn s7_classes_generics_and_methods() {
    let parsed = parse(
        "Shape <- new_class(\"Shape\", parent = Base, properties = list(w = class_double),
  validator = function(self) check(self))
area <- S7::new_generic(\"area\", \"shape\")
method(area, Shape) <- function(shape) width(shape)
",
    );
    assert_eq!(
        symbols(&parsed),
        [
            "Class Shape",
            "Field Shape.w",
            "Function area",
            "Method Shape.area",
            "Variable area.shape",
        ]
    );
    assert_eq!(relations(&parsed, RelationKind::Extends), ["Shape -> Base"]);
    assert_eq!(
        relations(&parsed, RelationKind::Calls),
        ["Shape -> check", "area -> width"]
    );
}

#[test]
fn s7_names_a_class_or_a_generic_with_the_walrus() {
    let parsed = parse("Circle := new_class(Shape)\nOld := new_class(getClass(\"Old4\"))\narea := new_generic(\"shape\")\n");
    assert_eq!(
        symbols(&parsed),
        ["Class Circle", "Class Old", "Function area"]
    );
    assert_eq!(
        relations(&parsed, RelationKind::Extends),
        ["Circle -> Shape"]
    );
    assert_eq!(relations(&parsed, RelationKind::Calls), ["Old -> getClass"]);
}

#[test]
fn an_s3_generic_references_its_methods_in_the_file() {
    let parsed = parse(
        "area <- function(x) UseMethod(\"area\")
area.circle <- function(x) NextMethod()
areas <- function(x) 1
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        ["area -> area.circle"]
    );
    assert!(relations(&parsed, RelationKind::Calls).contains(&"area.circle -> super".to_string()));
}

#[test]
fn only_a_named_package_is_an_import() {
    let parsed = parse(
        "library(pkg, character.only = TRUE)
library(\"real\", character.only = TRUE)
library(lib.loc = where, package = named)
server$source(\"x.R\")
source(file.path(\"R\", \"y.R\"))
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::Imports),
        ["model -> real", "model -> named"]
    );
    assert!(relations(&parsed, RelationKind::Calls).contains(&"model -> file.path".to_string()));
}

#[test]
fn a_quoted_member_loses_its_quotes() {
    let parsed = parse("setClass(\"A\", slots = list(\"x\" = \"numeric\", `y z` = \"list\"))\n");
    assert_eq!(symbols(&parsed), ["Class A", "Field A.x", "Field A.y z"]);
}

#[test]
fn a_backticked_local_loses_its_quotes() {
    let parsed = parse("f <- function() { `a b` <- 1; `g<-` <- function(x, value) x }\n");
    assert_eq!(
        symbols(&parsed),
        [
            "Function f",
            "Function f.g<-",
            "Variable g<-.x",
            "Variable g<-.value",
            "Variable f.a b",
        ]
    );
}
