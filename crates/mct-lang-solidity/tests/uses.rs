//! Uses of types, state variables, constants and functions, and which
//! declaration each one reaches, mostly over `tests/fixtures/market/`. `Other.sol`
//! declares the same member names and is used by no file, so a use that
//! matched by name alone would show it. The Solidity compiler (0.8.31)
//! accepts the fixtures, and its AST gives the expected declarations.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mct_index::{Index, RelationHit, Resolution};
use mct_lang_solidity::SolidityParser;

fn fixture(project: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(project)
}

fn open(project: &str, files: usize) -> Index {
    mct_corpus::open_indexed(
        &fixture(project),
        Arc::new(SolidityParser),
        files,
        "the fixture should parse cleanly",
    )
}

fn open_indexed() -> Index {
    open("market", 4)
}

/// Every use of `name` in the callable `from` recorded as `kind`: the first
/// source line of each declaration it may reach, and whether it is resolved.
fn targets(index: &Index, project: &str, from: &str, kind: &str, name: &str) -> Vec<String> {
    let hits = index.find_references(name).unwrap();
    let hits = hits
        .iter()
        .filter(|hit| hit.kind == kind && hit.from_symbol == from);
    hits.map(|hit| {
        let lines: Vec<_> = hit
            .candidates
            .iter()
            .map(|c| declaration(project, &c.relative_path, c.line))
            .collect();
        format!("{:?}: {}", hit.resolution, lines.join(" | "))
    })
    .collect()
}

fn declaration(project: &str, path: &str, line: u32) -> String {
    let source = std::fs::read_to_string(fixture(project).join(path)).unwrap();
    let line = source.lines().nth(line as usize - 1).unwrap();
    line.trim()
        .trim_end_matches([' ', '{', ';', ',', '}'])
        .into()
}

/// `from -> declaration` of each use of `name` recorded as `kind` in `file`:
/// the file and the source line of what it reaches. One that is not resolved
/// shows its state.
fn uses(index: &Index, file: &str, kind: &str, name: &str) -> Vec<String> {
    let show = |hit: RelationHit| {
        let target = match hit.resolution {
            Resolution::Resolved => {
                let target = &hit.candidates[0];
                let found = declaration("market", &target.relative_path, target.line);
                format!("{}: {found}", target.relative_path)
            }
            other => format!("{other:?}"),
        };
        format!("{} -> {target}", hit.from_symbol)
    };
    index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|hit| hit.kind == kind && hit.relative_path == file)
        .map(show)
        .collect()
}

#[test]
fn calls_with_options_are_calls() {
    let index = open_indexed();
    // `vault.deposit{value: …}(id)` and, inside the option, `Fees.charge(…)`.
    assert_eq!(
        uses(&index, "Market.sol", "calls", "deposit"),
        ["buy -> Shapes.sol: function deposit(uint256 amount) external payable returns (uint256 shares)"]
    );
    assert_eq!(
        uses(&index, "Market.sol", "calls", "Receipt"),
        ["open -> Market.sol: contract Receipt"]
    );
    let from_buy: Vec<_> = index
        .find_calls("buy")
        .unwrap()
        .into_iter()
        .map(|hit| hit.to_name)
        .collect();
    assert!(from_buy.contains(&"charge".to_string()), "{from_buy:?}");
}

#[test]
fn a_library_member_is_reached_through_the_library() {
    let index = open_indexed();
    // Two overloads are both possible; `Other.charge` is not.
    let hits = index.find_callers("charge").unwrap();
    let market: Vec<_> = hits
        .iter()
        .filter(|hit| hit.relative_path == "Market.sol")
        .collect();
    assert_eq!(market.len(), 2);
    for hit in market {
        assert_eq!(hit.candidate_count, 2);
        assert!(hit
            .candidates
            .iter()
            .all(|c| c.relative_path == "Shapes.sol"));
    }
    assert_eq!(
        uses(&index, "Market.sol", "references", "Scaled"),
        ["open -> Shapes.sol: Scaled"]
    );
}

#[test]
fn constants_and_state_variables_are_references() {
    let index = open_indexed();
    assert_eq!(
        uses(&index, "Market.sol", "references", "LIMIT"),
        ["buy -> Market.sol: uint256 public constant LIMIT = 10"]
    );
    assert_eq!(
        uses(&index, "Shapes.sol", "references", "RATE"),
        [
            "charge -> Shapes.sol: uint256 internal constant RATE = 3",
            "charge -> Shapes.sol: uint256 internal constant RATE = 3"
        ]
    );
    // Inherited from `Base`, in another file.
    assert_eq!(
        uses(&index, "Market.sol", "references", "total"),
        [
            "buy -> Base.sol: uint256 internal total",
            "buy -> Base.sol: uint256 internal total"
        ]
    );
    assert_eq!(
        uses(&index, "Market.sol", "references", "Live"),
        ["open -> Base.sol: Live"]
    );
    // Read in an `assembly` block.
    assert_eq!(
        uses(&index, "Shapes.sol", "references", "SLOT"),
        ["read -> Shapes.sol: bytes32 internal constant SLOT = 0"]
    );
}

#[test]
fn types_are_references_under_their_own_name() {
    let index = open_indexed();
    // The import, `Purchase` in the mapping and `Shapes.Order` twice. The
    // other two are the struct being built.
    assert_eq!(
        uses(&index, "Market.sol", "references", "Order"),
        [
            "Market -> Shapes.sol: struct Order",
            "Market -> Shapes.sol: struct Order",
            "open -> Shapes.sol: struct Order"
        ]
    );
    assert_eq!(
        uses(&index, "Market.sol", "calls", "Order"),
        [
            "buy -> Shapes.sol: struct Order",
            "open -> Shapes.sol: struct Order"
        ]
    );
    assert!(index.find_references("Purchase").unwrap().is_empty());
    assert!(index.find_references("Shapes").unwrap().len() <= 2);
    assert_eq!(
        uses(&index, "Shapes.sol", "references", "State"),
        ["Order -> Shapes.sol: enum State"]
    );
    assert!(uses(&index, "Market.sol", "references", "IVault")
        .contains(&"Market -> Shapes.sol: interface IVault".to_string()));
}

#[test]
fn using_and_override_name_what_they_bind() {
    let index = open_indexed();
    assert_eq!(
        uses(&index, "Shapes.sol", "references", "addPrice"),
        ["Shapes -> Shapes.sol: function addPrice(Price a, Price b) pure returns (Price)"]
    );
    assert!(uses(&index, "Market.sol", "references", "Fees")
        .contains(&"Market -> Shapes.sol: library Fees".to_string()));
    assert!(uses(&index, "Market.sol", "references", "Base")
        .contains(&"close -> Base.sol: abstract contract Base".to_string()));
}

#[test]
fn functions_and_errors_used_as_values_are_references() {
    let index = open_indexed();
    assert_eq!(
        uses(&index, "Market.sol", "references", "half"),
        ["id -> Market.sol: function half(uint256 x) private pure returns (uint256)"]
    );
    assert!(uses(&index, "Market.sol", "references", "Denied")
        .contains(&"buy -> Shapes.sol: error Denied(address who)".to_string()));
}

#[test]
fn a_call_reaches_its_own_or_inherited_member() {
    let index = open_indexed();
    assert_eq!(
        uses(&index, "Market.sol", "calls", "id"),
        ["open -> Market.sol: function id(uint256 seed) private pure returns (uint256)"]
    );
    assert_eq!(
        uses(&index, "Market.sol", "calls", "whenLive"),
        ["buy -> Base.sol: modifier whenLive()"]
    );
    // `super.close()`: `Base` is in another file, and could inherit an
    // overload, so the other `close` stays possible.
    let close = targets(&index, "market", "close", "calls", "close");
    assert_eq!(close.len(), 1);
    assert!(close[0].starts_with("Ambiguous: "), "{close:?}");
    assert!(
        close[0].contains("function close() public virtual"),
        "{close:?}"
    );
}

#[test]
fn built_ins_bindings_and_array_types_are_no_use() {
    let index = open_indexed();
    // `abi.encode` is not `Other.encode`.
    assert_eq!(
        uses(&index, "Market.sol", "calls", "encode"),
        ["open -> External"]
    );
    for name in [
        "msg",
        "shares",
        "fee",
        "list",
        "f",
        "extra",
        "value",
        "uint256[]",
    ] {
        let hits = index.find_references(name).unwrap();
        assert!(hits.is_empty(), "{name}: {hits:?}");
    }
}

#[test]
fn named_returns_and_assembly_locals_are_variables() {
    let index = open_indexed();
    for (name, function) in [
        ("shares", "buy"),
        ("why", "buy"),
        ("fee", "charge"),
        ("value", "read"),
        ("extra", "read"),
    ] {
        let found = index
            .find_symbol(name)
            .unwrap()
            .into_iter()
            .any(|s| s.kind == "variable" && s.parent.as_deref() == Some(function));
        assert!(found, "{function}.{name}");
    }
}

#[test]
fn a_library_is_told_apart_from_its_file() {
    let parsed = mct_corpus::parse_source(
        &SolidityParser,
        "src/Math.sol",
        "solidity",
        "library Math {}\n",
    );
    let kinds: Vec<_> = parsed
        .symbols
        .iter()
        .map(|s| (s.name.as_str(), s.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("Math", mct_core::SymbolKind::Module),
            ("Math", mct_core::SymbolKind::Class)
        ]
    );
}

#[test]
fn an_inherited_overload_is_not_taken_for_the_own_one() {
    let index = open("overloads", 2);
    let reaches = |from: &str, kind: &str, name: &str, declaration: &str| {
        let found = targets(&index, "overloads", from, kind, name);
        assert_eq!(found.len(), 1, "{from} {name}: {found:?}");
        assert!(found[0].starts_with("Ambiguous: "), "{from}: {found:?}");
        assert!(found[0].contains(declaration), "{from}: {found:?}");
    };
    let post = "function post(address who) internal";
    // `Book.post(uint256)` takes one argument too, but not an address.
    reaches("inherited", "calls", "post", post);
    reaches("inherited", "calls", "Posted", "event Posted(address who)");
    // `Journal.post(bool)` is nearer than `Ledger.post(address)`.
    reaches("bare", "calls", "post", post);
    reaches("above", "calls", "post", post);
    // The compiler looks for `Journal.post` in `Journal` alone.
    assert_eq!(
        targets(&index, "overloads", "named", "calls", "post"),
        ["Resolved: function post(bool flag) internal"]
    );
    // The type of `list[0]` is not known to the parser.
    reaches(
        "unclear",
        "calls",
        "post",
        "function post(uint256 amount) internal",
    );
}

#[test]
fn argument_types_prove_the_own_overload() {
    let index = open("overloads", 2);
    // `uint amount`, the state variable `stored` and `7`.
    assert_eq!(
        targets(&index, "overloads", "own", "calls", "post"),
        ["Resolved: function post(uint256 amount) internal"; 3]
    );
    assert_eq!(
        targets(&index, "overloads", "post", "calls", "Posted")
            .iter()
            .filter(|found| *found == "Resolved: event Posted(uint256 amount)")
            .count(),
        1
    );
    assert_eq!(
        targets(&index, "overloads", "own", "calls", "note")[1],
        "Resolved: function note(uint256 amount) internal override"
    );
    // A library has no bases, and neither has `Ledger`.
    assert_eq!(
        targets(&index, "overloads", "own", "calls", "twice"),
        ["Resolved: function twice(uint256 amount) internal pure returns (uint256)"]
    );
}

#[test]
fn a_member_hides_an_import_of_the_same_name() {
    let index = open("shadowing", 2);
    let shadowed = |kind: &str, name: &str| targets(&index, "shadowing", "shadowed", kind, name);
    assert_eq!(
        shadowed("references", "Ticket"),
        ["Resolved: struct Ticket"]
    );
    assert_eq!(shadowed("calls", "Ticket"), ["Resolved: struct Ticket"]);
    assert_eq!(
        shadowed("calls", "cost"),
        ["Resolved: function cost() internal pure returns (uint256)"]
    );
    assert_eq!(
        shadowed("references", "Kit"),
        ["Resolved: Box internal Kit"]
    );
    assert_eq!(
        shadowed("references", "Whole"),
        ["Resolved: Box internal Whole"]
    );
    for original in ["Order", "rate", "Tools", "go"] {
        for kind in ["calls", "references"] {
            assert!(shadowed(kind, original).is_empty(), "{kind} {original}");
        }
    }
}

#[test]
fn an_alias_that_nothing_hides_names_the_import() {
    let index = open("shadowing", 2);
    let plain = |kind: &str, name: &str| targets(&index, "shadowing", "plain", kind, name);
    assert_eq!(plain("references", "Order"), ["Resolved: struct Order"]);
    assert_eq!(plain("calls", "Order"), ["Resolved: struct Order"]);
    assert_eq!(
        plain("calls", "rate"),
        ["Resolved: function rate() pure returns (uint256)"]
    );
    // `Kit.go()` and `Whole.Tools.go()`.
    assert_eq!(
        plain("calls", "go"),
        ["Resolved: function go() internal pure"; 2]
    );
    for alias in ["Ticket", "cost", "Kit"] {
        for kind in ["calls", "references"] {
            assert!(plain(kind, alias).is_empty(), "{kind} {alias}");
        }
    }
}
