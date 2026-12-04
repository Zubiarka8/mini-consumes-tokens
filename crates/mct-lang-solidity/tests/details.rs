//! Declaration details (ADR-034): each function, modifier, constructor,
//! event and error keeps its header, its parameters with their type and
//! data location, the `returns (…)` type and its visibility.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParameterKind, ParsedFile, SymbolDetail, Visibility};
use mct_lang_solidity::SolidityParser;

const VAULT: &str = "\
contract Vault {
    event Deposited(address indexed from, uint256 amount);
    error Insufficient(uint256 wanted);

    constructor(address owner_) {}

    modifier onlyOwner(address who) {
        _;
    }

    function deposit(address from, uint256 amount) external payable {}

    function name() public pure returns (string memory) {
        return \"vault\";
    }

    function split(uint256 total) internal pure returns (uint256 half, bool odd) {
        half = total / 2;
        odd = total % 2 == 1;
    }

    function _audit(bytes calldata data) private {}
}
";

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&SolidityParser, "contracts/Vault.sol", "solidity", source)
}

fn detail<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolDetail {
    let id = parsed
        .symbols
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no symbol {name}"))
        .id;
    parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == id)
        .unwrap_or_else(|| panic!("no details for {name}"))
}

type Row<'a> = (Option<&'a str>, Option<&'a str>, ParameterKind);

fn parameters(detail: &SymbolDetail) -> Vec<Row<'_>> {
    detail
        .parameters
        .iter()
        .map(|p| {
            (
                p.name.as_deref(),
                p.type_text.as_ref().map(|t| t.text.as_str()),
                p.kind,
            )
        })
        .collect()
}

#[test]
fn parameters_keep_their_type_and_data_location() {
    let parsed = parse(VAULT);
    let deposit = detail(&parsed, "deposit");
    assert_eq!(
        deposit.signature.as_deref(),
        Some("function deposit(address from, uint256 amount) external payable")
    );
    assert!(deposit.parameters_known);
    assert_eq!(
        parameters(deposit),
        [
            (Some("from"), Some("address"), ParameterKind::Positional),
            (Some("amount"), Some("uint256"), ParameterKind::Positional),
        ]
    );
    assert_eq!(deposit.return_type, None);
    assert_eq!(
        parameters(detail(&parsed, "_audit")),
        [(
            Some("data"),
            Some("bytes calldata"),
            ParameterKind::Positional
        )]
    );
}

#[test]
fn returns_lists_give_the_return_type() {
    let parsed = parse(VAULT);
    let name = detail(&parsed, "name");
    assert_eq!(
        name.return_type.as_ref().map(|t| t.text.as_str()),
        Some("string memory")
    );
    let split = detail(&parsed, "split");
    assert_eq!(
        split.return_type.as_ref().map(|t| t.text.as_str()),
        Some("(uint256 half, bool odd)")
    );
}

#[test]
fn visibility_keywords_are_read() {
    let parsed = parse(VAULT);
    let visibility = |name| detail(&parsed, name).visibility;
    assert_eq!(visibility("deposit"), Some(Visibility::Public));
    assert_eq!(visibility("name"), Some(Visibility::Public));
    assert_eq!(visibility("split"), Some(Visibility::Internal));
    assert_eq!(visibility("_audit"), Some(Visibility::Private));
    assert_eq!(visibility("Deposited"), None);
}

#[test]
fn constructors_modifiers_events_and_errors_have_parameters() {
    let parsed = parse(VAULT);
    assert_eq!(
        parameters(detail(&parsed, "constructor")),
        [(Some("owner_"), Some("address"), ParameterKind::Positional)]
    );
    assert_eq!(
        parameters(detail(&parsed, "onlyOwner")),
        [(Some("who"), Some("address"), ParameterKind::Positional)]
    );
    assert_eq!(
        parameters(detail(&parsed, "Deposited")),
        [
            (Some("from"), Some("address"), ParameterKind::Positional),
            (Some("amount"), Some("uint256"), ParameterKind::Positional),
        ]
    );
    assert_eq!(
        parameters(detail(&parsed, "Insufficient")),
        [(Some("wanted"), Some("uint256"), ParameterKind::Positional)]
    );
}
