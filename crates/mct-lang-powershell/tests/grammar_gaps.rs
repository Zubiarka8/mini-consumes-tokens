//! Valid PowerShell that tree-sitter-powershell 0.26.6 rejects and the
//! patched grammar reads (see `grammar/README.md`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind, TokenSource};
use mct_lang_powershell::{PowerShellParser, PowerShellTokenSource};

fn try_parse(source: &str) -> Result<ParsedFile, mct_core::ParseError> {
    PowerShellParser.parse(&SourceFile {
        relative_path: "src/Tool.ps1".to_string(),
        contents: source.to_string(),
    })
}

fn parse(source: &str) -> ParsedFile {
    try_parse(source).unwrap_or_else(|e| panic!("{source}\n{e:?}"))
}

fn targets(parsed: &ParsedFile, kind: RelationKind) -> Vec<&str> {
    let of_kind = parsed.relations.iter().filter(|r| r.kind == kind);
    of_kind.map(|r| r.to_name.as_str()).collect()
}

#[test]
fn each_construct_parses_and_keeps_the_function_after_it() {
    for construct in [
        "Mock Get-Thing { }",
        "Mock Get-Thing {}",
        "It 'is empty' {\n}",
        "Mock Get-Thing { # nothing\n}",
        "$x = @{ Refresh = { } }",
        "Get-ChildItem $root/*.md -Exclude README.md",
        "Remove-Item $env:TEMP\\lib\\$name* -Force",
        "New-Object Thing -ArgumentList 'a',$x.Extent,Warning,$null",
        "Get-Module Alpha, Beta, Gamma | Remove-Module",
        "$x | Should-Be $y.GetCredential().Password",
        "$x = [Outer+Inner]",
        "$x = New-Object 'x' ([List`1[string]])",
        "$x = [Math]::Round($bytes / 1MB)",
        "$x = [T]::Run($false, $mode -bor [Flag]::On)",
        "$x = $list.Where({ $_.On }, 'First').Count",
        "$x = $list.Where{ $_.On }.Name",
        "$x = $list.ForEach({ $_.Name })",
        "$x = $a ?? 1",
        "$x ??= 1",
        "$x = $a ? 1 : 2",
        "$x = switch ($a) { 'one' { 1 } default { 2 } }",
        "[SuppressMessage('Rule', '')] $x = 1",
        "foreach ($a in $b) { continue outer }",
        "enum Plain { A }\n[Flags()]\nenum Bits { A = 1 }",
    ] {
        let parsed = parse(&format!("{construct}\nfunction Get-After {{ 1 }}\n"));
        let after = parsed.symbols.iter().find(|s| s.name == "Get-After");
        let line = construct.lines().count() as u32 + 1;
        assert_eq!(after.map(|s| s.location.line), Some(line), "{construct}");
        PowerShellTokenSource
            .tokenize("src/Tool.ps1", construct)
            .unwrap_or_else(|e| panic!("{construct}\n{e:?}"));
    }
}

#[test]
fn broken_scripts_are_still_rejected() {
    for broken in [
        "function F {",
        "Mock F { } }",
        "if ($x { 1 }",
        "class A : { }",
        "$x = $a ? 1",
        "$x = $a ??",
        "F $a,",
    ] {
        assert!(try_parse(broken).is_err(), "{broken}");
    }
}

#[test]
fn a_class_names_its_dotted_and_generic_bases_and_calls_its_base_constructor() {
    let parsed = parse(
        "class Gone : System.Exception, System.IEquatable[Object] {\n\
         \x20   [DscProperty()]\n    [ValidateSet('a')]\n    [string] $Name\n\
         \x20   Gone([string] $m) : base($m) { Write-Gone }\n\
         \x20   [Alias('x')] [int] Size() { return 1 }\n}\n",
    );
    assert_eq!(
        targets(&parsed, RelationKind::Extends),
        ["System.Exception"]
    );
    assert_eq!(
        targets(&parsed, RelationKind::Implements),
        ["System.IEquatable[Object]"]
    );
    assert_eq!(targets(&parsed, RelationKind::Calls), ["Write-Gone"]);
    let size = parsed.symbols.iter().find(|s| s.name == "Size").unwrap();
    assert_eq!(size.kind, SymbolKind::Method);
    let detail = parsed.symbol_details.iter().find(|d| d.symbol == size.id);
    let returned = detail.and_then(|d| d.return_type.as_ref());
    assert_eq!(returned.map(|t| t.text.as_str()), Some("int"));
}

#[test]
fn output_type_ignores_the_parameter_set_name() {
    let parsed =
        parse("function F {\n [OutputType([Agent], ParameterSetName = 'A')]\n param()\n 1\n}\n");
    let returned = parsed
        .symbol_details
        .iter()
        .find_map(|d| d.return_type.as_ref());
    assert!(returned.is_some_and(|t| t.text.starts_with("Agent")));
}

#[test]
fn a_path_under_the_script_root_is_an_import() {
    for (source, target) in [
        (". $PSScriptRoot/lib/Common.ps1", "./lib/Common.ps1"),
        (". $PSScriptRoot\\Common.ps1", "./Common.ps1"),
        (". \"$psscriptroot/Common.ps1\"", "./Common.ps1"),
        (
            "Import-Module $PSScriptRoot/../Tools.psm1",
            "./../Tools.psm1",
        ),
        (
            "Import-Module \"$PSScriptRoot\\Tools.psm1\" -Force",
            "./Tools.psm1",
        ),
        ("using module ./Tools.psm1", "./Tools.psm1"),
        ("using module Installed", "Installed"),
    ] {
        let parsed = parse(source);
        let imports = targets(&parsed, RelationKind::Imports);
        assert!(imports.contains(&target), "{source}: {imports:?}");
        assert!(!targets(&parsed, RelationKind::Calls).contains(&"using"));
    }
}

#[test]
fn a_target_only_a_run_can_know_is_no_import() {
    for source in [
        ". $script",
        ". $PSScriptRoot/$name.ps1",
        ". $PSScriptRootOther/x.ps1",
        ". { Get-Thing }",
        "& $PSScriptRoot/run.ps1",
        "Import-Module (Join-Path $PSScriptRoot 'X.psm1')",
        "using namespace System.IO",
    ] {
        let parsed = parse(source);
        assert!(
            targets(&parsed, RelationKind::Imports).is_empty(),
            "{source}"
        );
    }
}

#[test]
fn an_else_on_the_next_line_belongs_to_the_assigned_if() {
    let parsed = parse(
        "$x = if ($a) {\n  Get-One\n}\nelseif ($b) { Get-Two }\n\nelse {\n  Get-Three\n}\n\
         $y = try { Get-Four }\ncatch { Get-Five }\nfinally { Get-Six }\nelse-thing\n",
    );
    assert_eq!(
        targets(&parsed, RelationKind::Calls),
        [
            "Get-One",
            "Get-Two",
            "Get-Three",
            "Get-Four",
            "Get-Five",
            "Get-Six",
            "else-thing"
        ]
    );
}

#[test]
fn script_level_named_blocks_are_not_calls() {
    let parsed = parse("param($a)\nbegin { Get-One }\nprocess { Get-Two }\nend { }\n");
    assert_eq!(
        targets(&parsed, RelationKind::Calls),
        ["Get-One", "Get-Two"]
    );
}

#[test]
fn a_braced_variable_has_the_name_inside_its_braces() {
    let parsed = parse(
        "function F {\n param(${Name})\n ${local} = 1\n $local = ${Name}\n}\n${script:Top} = 1\n",
    );
    let variables = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Variable);
    let mut names: Vec<_> = variables.map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Name", "Top", "local"]);
    let detail = parsed
        .symbol_details
        .iter()
        .find(|d| !d.parameters.is_empty());
    assert_eq!(detail.unwrap().parameters[0].name.as_deref(), Some("Name"));
}

#[test]
fn a_parameter_is_at_its_variable_not_at_a_type_of_the_same_name() {
    let parsed = parse("function F {\n param(\n  [Agent]\n  $Agent)\n}\n");
    let agent = parsed.symbols.iter().find(|s| s.name == "Agent").unwrap();
    assert_eq!(agent.location.line, 4);
}

/// Each verdict is PowerShell 7.7.1's own: the argument's AST node is an
/// expandable string or a constant, or the script does not parse.
#[test]
fn only_an_expandable_argument_reads_the_script_root() {
    for (source, expected) in [
        (
            r#"Import-Module "$PSScriptRoot/A.psm1""#,
            vec!["A", "./A.psm1"],
        ),
        (
            r#"Import-Module -Name "$PSScriptRoot/A.psm1" -Force"#,
            vec!["A", "./A.psm1"],
        ),
        (
            r#"Import-Module "$PSScriptRoot/A's.psm1""#,
            vec!["A's", "./A's.psm1"],
        ),
        (r"Import-Module '$PSScriptRoot/A.psm1'", vec![]),
        (r"Import-Module -Name '$PSScriptRoot/A.psm1' -Force", vec![]),
        (r"Import-Module '$PSScriptRoot\A.psm1'", vec![]),
        (r"Import-Module './A.psm1'", vec!["A", "./A.psm1"]),
        // Only the outer quotes delimit; the inner ones are part of the name.
        (r#"Import-Module "'$PSScriptRoot/A.psm1'""#, vec![]),
        (r#"Import-Module '"$PSScriptRoot/A.psm1"'"#, vec![]),
        // A backtick makes the `$` literal, or changes the character after it.
        (r#"Import-Module "`$PSScriptRoot/A.psm1""#, vec![]),
        (r#"Import-Module "$PSScriptRoot/A`e.psm1""#, vec![]),
        (r#"Import-Module "$PSScriptRoot/$Name.psm1""#, vec![]),
        (r#"Import-Module "$PSScriptRoot/$(Get-Name).psm1""#, vec![]),
        (
            r#"Import-Module '$PSScriptRoot/A.psm1', "$PSScriptRoot/B.psm1""#,
            vec!["B", "./B.psm1"],
        ),
        (
            r#"Import-Module "$PSScriptRoot/A.psm1", '$PSScriptRoot/B.psm1'"#,
            vec!["A", "./A.psm1"],
        ),
        (r". '$PSScriptRoot/A.ps1'", vec![]),
        (r#". "$PSScriptRoot/A.ps1""#, vec!["A", "./A.ps1"]),
        (r#". "`$PSScriptRoot/A.ps1""#, vec![]),
        (r". './A.ps1'", vec!["A", "./A.ps1"]),
        // `using module` takes a constant: a variable in it is an error.
        (r"using module '$PSScriptRoot/A.psm1'", vec![]),
        (r#"using module "$PSScriptRoot/A.psm1""#, vec![]),
        (r"using module $PSScriptRoot/A.psm1", vec![]),
        (r"using module './A.psm1'", vec!["A", "./A.psm1"]),
        (r#"using module "./A.psm1""#, vec!["A", "./A.psm1"]),
    ] {
        let parsed = parse(source);
        assert_eq!(
            targets(&parsed, RelationKind::Imports),
            expected,
            "{source}"
        );
    }
}
