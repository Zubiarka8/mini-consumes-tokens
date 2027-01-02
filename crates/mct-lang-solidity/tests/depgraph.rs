//! File-level `Imports` evidence: a relative path names the module of the
//! file it resolves to; a package path (`@oz/contracts/access/Ownable.sol`)
//! names `Ownable` under `access`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Resolution;
use mct_lang_solidity::SolidityParser;

#[test]
fn relative_imports_resolve_across_directories() {
    let index = mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(SolidityParser),
        3,
        "shop fixture",
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "Shop.sol", "Cart"),
        [(Resolution::Resolved, Some("contracts/Cart.sol".to_string()))]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "contracts/Cart.sol", "Logger"),
        [(
            Resolution::Resolved,
            Some("contracts/Logger.sol".to_string())
        )]
    );
}

#[test]
fn package_imports_carry_their_directory() {
    let parsed = mct_corpus::parse_source(
        &SolidityParser,
        "src/Token.sol",
        "solidity",
        "import \"@openzeppelin/contracts/access/Ownable.sol\";\nimport {ERC20} from \"solmate/ERC20.sol\";\nimport \"Lone.sol\";\n",
    );
    let imports: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == mct_core::RelationKind::Imports)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["Ownable", "ERC20", "Lone"]);
    let targets: Vec<_> = parsed
        .relation_targets
        .iter()
        .filter(|t| parsed.relations[t.relation].kind == mct_core::RelationKind::Imports)
        .collect();
    assert_eq!(targets[0].module.as_deref(), Some("access"));
    assert_eq!(targets[1].module.as_deref(), Some("solmate"));
    assert_eq!(targets[2].module, None);
    assert!(targets.iter().all(|t| t.path.is_none()));
}
