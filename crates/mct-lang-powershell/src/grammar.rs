//! The PowerShell grammar `build.rs` compiles from `grammar/`.

use tree_sitter_language::LanguageFn;

extern "C" {
    fn tree_sitter_powershell() -> *const ();
}

// SAFETY: the generated `tree_sitter_powershell` takes no arguments and
// returns a pointer to a static `TSLanguage`, as `LanguageFn` requires.
pub(crate) const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_powershell) };
