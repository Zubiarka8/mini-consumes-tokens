#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_solidity::SolidityParser;

fn parse(source: &str) -> ParsedFile {
    SolidityParser
        .parse(&SourceFile {
            relative_path: "contracts/Vault.sol".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

fn symbol<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no symbol `{name}` in {:?}", parsed.symbols))
}

fn member<'a>(parsed: &'a ParsedFile, parent: &str, name: &str) -> &'a SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name && s.parent.as_deref() == Some(parent))
        .unwrap_or_else(|| panic!("no {parent}.{name} in {:?}", parsed.symbols))
}

fn relations<'a>(parsed: &'a ParsedFile, from: &SymbolRecord, kind: RelationKind) -> Vec<&'a str> {
    parsed
        .relations
        .iter()
        .filter(|r| r.from == from.id && r.kind == kind)
        .map(|r| r.to_name.as_str())
        .collect()
}

const VAULT: &str = "\
// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;
import \"./Base.sol\";
import {Foo, Bar as B} from \"./Lib.sol\";
uint256 constant LIMIT = 10;
type Price is uint256;
error NotOwner(address who);
event Sent(address indexed to, uint256 amount);
struct Point { uint256 x; uint256 y; }
enum Status { Active, Paused }
function free(uint a) pure returns (uint) { return a + 1; }
interface IToken is IBase { function transfer(address to, uint256 v) external returns (bool); }
library Math { function max(uint a, uint b) internal pure returns (uint) { return a > b ? a : b; } }
abstract contract Token is Base, IToken {
    uint256 public total;
    mapping(address => uint256) balances;
    address immutable owner;
    uint256 constant FEE = 3;
    struct Info { uint256 id; }
    enum Mode { A, B }
    event Transfer(address indexed from, address indexed to, uint256 value);
    error Insufficient(uint256 needed);
    modifier onlyOwner() { require(msg.sender == owner); _; }
    constructor(address o) Base(o) { owner = o; }
    function transfer(address to, uint256 v) public override onlyOwner returns (bool) {
        balances[to] += v;
        emit Transfer(msg.sender, to, v);
        _check(to);
        Math.max(1, 2);
        Other o = new Other(to);
        o.ping();
        if (v == 0) revert Insufficient(v);
        return true;
    }
    function _check(address a) internal view virtual {}
    receive() external payable {}
    fallback() external {}
}
";

#[test]
fn registers_solidity_sources_only() {
    assert_eq!(SolidityParser.language_id(), "solidity");
    assert_eq!(SolidityParser.file_extensions(), &["sol"]);
}

#[test]
fn declarations_get_their_kind() {
    let parsed = parse(VAULT);
    for (name, kind) in [
        ("Token", SymbolKind::Class),
        ("IToken", SymbolKind::Interface),
        ("Math", SymbolKind::Module),
        ("Point", SymbolKind::Struct),
        ("Status", SymbolKind::Enum),
        ("Price", SymbolKind::TypeAlias),
        ("LIMIT", SymbolKind::Constant),
        ("free", SymbolKind::Function),
        ("NotOwner", SymbolKind::Function),
        ("Sent", SymbolKind::Function),
        ("Vault", SymbolKind::Module),
    ] {
        let found = parsed
            .symbols
            .iter()
            .any(|s| s.name == name && s.kind == kind && s.parent.is_none());
        assert!(found, "{name} as {kind:?}");
    }
}

#[test]
fn inherited_contracts_are_extends() {
    let parsed = parse(VAULT);
    assert_eq!(
        relations(&parsed, symbol(&parsed, "Token"), RelationKind::Extends),
        ["Base", "IToken"]
    );
    assert_eq!(
        relations(&parsed, symbol(&parsed, "IToken"), RelationKind::Extends),
        ["IBase"]
    );
}

#[test]
fn imports_are_recorded_without_quotes() {
    let parsed = parse(VAULT);
    assert_eq!(
        relations(&parsed, symbol(&parsed, "Vault"), RelationKind::Imports),
        ["./Base.sol", "./Lib.sol"]
    );
}

#[test]
fn contract_members_have_the_contract_as_parent() {
    let parsed = parse(VAULT);
    for (name, kind) in [
        ("total", SymbolKind::Field),
        ("balances", SymbolKind::Field),
        ("owner", SymbolKind::Constant),
        ("FEE", SymbolKind::Constant),
        ("onlyOwner", SymbolKind::Method),
        ("constructor", SymbolKind::Method),
        ("transfer", SymbolKind::Method),
        ("_check", SymbolKind::Method),
        ("receive", SymbolKind::Method),
        ("fallback", SymbolKind::Method),
        ("Transfer", SymbolKind::Method),
        ("Insufficient", SymbolKind::Method),
        ("Info", SymbolKind::Struct),
        ("Mode", SymbolKind::Enum),
    ] {
        assert_eq!(member(&parsed, "Token", name).kind, kind, "Token.{name}");
    }
    assert_eq!(member(&parsed, "Math", "max").kind, SymbolKind::Method);
}

#[test]
fn struct_members_and_enum_values_belong_to_their_type() {
    let parsed = parse(VAULT);
    assert_eq!(member(&parsed, "Point", "x").kind, SymbolKind::Field);
    assert_eq!(member(&parsed, "Info", "id").kind, SymbolKind::Field);
    assert_eq!(
        member(&parsed, "Status", "Paused").kind,
        SymbolKind::Constant
    );
    assert_eq!(member(&parsed, "Mode", "A").kind, SymbolKind::Constant);
}

#[test]
fn calls_attach_to_the_enclosing_function() {
    let parsed = parse(VAULT);
    let transfer = member(&parsed, "Token", "transfer");
    let mut callees = relations(&parsed, transfer, RelationKind::Calls);
    callees.sort_unstable();
    // A modifier in the header, `emit`, `revert`, `new`, plain and member calls.
    assert_eq!(
        callees,
        [
            "Insufficient",
            "Other",
            "Transfer",
            "_check",
            "max",
            "onlyOwner",
            "ping"
        ]
    );
    let constructor = member(&parsed, "Token", "constructor");
    assert_eq!(
        relations(&parsed, constructor, RelationKind::Calls),
        ["Base"]
    );
}

#[test]
fn parameters_and_locals_are_not_symbols() {
    let parsed = parse(VAULT);
    for name in ["to", "v", "a", "b", "o"] {
        assert!(
            parsed
                .symbols
                .iter()
                .all(|s| !(s.name == name && s.parent.as_deref() == Some("Token"))),
            "{name}"
        );
    }
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5_000;
    let source = format!(
        "contract C {{ uint x = {}1{}; }}\n",
        "(".repeat(depth),
        ")".repeat(depth)
    );
    let _ = SolidityParser.parse(&SourceFile {
        relative_path: "deep.sol".to_string(),
        contents: source,
    });
}

#[test]
fn a_syntax_error_is_reported() {
    let err = SolidityParser
        .parse(&SourceFile {
            relative_path: "bad.sol".to_string(),
            contents: "contract C {\n  function broken( {\n".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, ParseError::Syntax { .. }));
}
