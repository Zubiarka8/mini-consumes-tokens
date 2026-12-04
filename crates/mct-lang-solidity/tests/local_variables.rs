//! Parameters and locals are `Variable`s of their callable: declarations,
//! each named slot of a tuple declaration, `for` variables and the
//! variables `try … returns (…)` and `catch (…)` bind. Events and errors
//! declare no variables, and state variables stay `Field`s.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::SymbolKind;
use mct_lang_solidity::SolidityParser;

fn locals(source: &str) -> Vec<(String, String)> {
    mct_corpus::local_variables(&SolidityParser, "contracts/Shop.sol", "solidity", source)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
        .collect()
}

#[test]
fn parameters_then_locals_of_each_callable() {
    let source = "\
contract Shop {
    uint256 public total;
    event Paid(uint256 amount);

    function pay(uint256[] memory prices, uint256 rate) public returns (uint256) {
        uint256 sum = 0;
        for (uint256 i = 0; i < prices.length; i++) {
            sum += prices[i];
        }
        (uint256 net, , bool ok) = split(sum * rate);
        return ok ? net : 0;
    }

    function safe(address token) public {
        try IToken(token).balance() returns (uint256 amount) {
            total = amount;
        } catch Error(string memory reason) {
            revert(reason);
        }
    }

    constructor(uint256 start) {
        uint256 doubled = start * 2;
        total = doubled;
    }
}
";
    assert_eq!(
        locals(source),
        pairs(&[
            ("prices", "pay"),
            ("rate", "pay"),
            ("sum", "pay"),
            ("i", "pay"),
            ("net", "pay"),
            ("ok", "pay"),
            ("token", "safe"),
            ("amount", "safe"),
            ("reason", "safe"),
            ("start", "constructor"),
            ("doubled", "constructor"),
        ])
    );
}

#[test]
fn state_variables_stay_fields() {
    let parsed = mct_corpus::parse_source(
        &SolidityParser,
        "contracts/Shop.sol",
        "solidity",
        "contract Shop {\n    uint256 public total;\n    function f() public {}\n}\n",
    );
    let total = parsed.symbols.iter().find(|s| s.name == "total").unwrap();
    assert_eq!(total.kind, SymbolKind::Field);
    assert!(parsed
        .symbols
        .iter()
        .all(|s| s.kind != SymbolKind::Variable));
}
