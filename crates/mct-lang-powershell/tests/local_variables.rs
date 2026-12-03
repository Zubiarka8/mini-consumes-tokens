//! A function's locals are `variable`s parented to it, named without `$`:
//! what its assignments (typed and multiple included) and `foreach` loops
//! bind, first binding only, ignoring case. A parameter assigned again,
//! writes through another scope, member and index writes, and automatic
//! variables are not locals; a script block's locals are the function's.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_powershell::PowerShellParser;

const SOURCE: &str = r#"$Limit = 10

function Get-Data {
    param([string]$Path, $Retries = 3)
    $data = Read-Item $Path
    $Data = $data.Trim()
    [int]$count = 2
    $first, $second = 1, 2
    foreach ($line in $data) { }
    $path = 'other'
    $script:shared = 1
    $env:MODE = 'x'
    $data.Name = 'n'
    $null = Invoke-Thing
    $local:kept = 1
    $block = { $inBlock = 1 }
    return $data
}

function Invoke-Run {
    $result = 1
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_assignments_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&PowerShellParser, "tools/data.ps1", "PowerShell", SOURCE),
        [
            // Parameters of `Get-Data`.
            row("Path", "Get-Data"),
            row("Retries", "Get-Data"),
            row("data", "Get-Data"),
            row("count", "Get-Data"),
            row("first", "Get-Data"),
            row("second", "Get-Data"),
            row("line", "Get-Data"),
            row("kept", "Get-Data"),
            row("block", "Get-Data"),
            row("inBlock", "Get-Data"),
            row("result", "Invoke-Run"),
        ]
    );
}
