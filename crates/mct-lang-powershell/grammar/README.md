# Patched PowerShell grammar

`tree-sitter-powershell` 0.26.6 (MIT, see [LICENSE](LICENSE)) with changes to `grammar.js` and `src/scanner.c` so that valid PowerShell it rejects parses. `build.rs` compiles it into this crate: a `[patch.crates-io]` entry would block publishing. The commit that adds this directory holds the unmodified sources, so `git diff` from it shows every change.

After a change to `grammar.js`, regenerate with tree-sitter CLI 0.26.5 from this directory and commit `src/`:

```sh
tree-sitter generate
```

Changed rules: empty script blocks, paths that start with a variable (`$PSScriptRoot/x.ps1`), bare words in argument lists, dotted and generic base classes, `: base(…)`, attributes on enums, classes, several per member and on values, `OutputType([T], Name = …)`, nested and arity type names, jagged arrays, upper-case number suffixes, `-band`/`-bor`/`-bxor` in method arguments, `.Where{…}`/`.Where(…)`/`.ForEach(…)`, `??`, `??=`, `? :`, `switch` clauses on one line, a statement after `param()` on its line, `break`/`continue` with a bare label, a method call as a command argument (`F $a.B().C`), and script-level `begin`/`process`/`end` blocks. The scanner no longer ends a statement before an `else`, `elseif`, `catch` or `finally` on the next line (`$x = if (…) {…}`).
