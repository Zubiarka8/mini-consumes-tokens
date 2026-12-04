//! String literals are kept for exact-text search: `"…"`, `'…'` and
//! `unicode"…"` text. Import paths are not messages and are skipped.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_solidity::SolidityParser;

#[test]
fn strings_are_collected_but_import_paths_are_not() {
    let parsed = mct_corpus::parse_source(
        &SolidityParser,
        "contracts/Vault.sol",
        "solidity",
        "import \"./Base.sol\";\ncontract Vault {\n    function pay(uint256 amount) public {\n        require(amount > 0, \"amount must be positive\");\n        emit Log('payment received');\n        revert(unicode\"vault closed\");\n    }\n}\n",
    );
    let texts: Vec<_> = parsed.literals.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "amount must be positive",
            "payment received",
            "vault closed"
        ]
    );
}
