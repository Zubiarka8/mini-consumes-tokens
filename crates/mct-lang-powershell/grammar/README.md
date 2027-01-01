# Patched PowerShell grammar

`tree-sitter-powershell` 0.26.6 (MIT, see [Licenses](#licenses)) with changes to `grammar.js` and `src/scanner.c` so that valid PowerShell it rejects parses. `build.rs` compiles it into this crate: a `[patch.crates-io]` entry would block publishing. The commit that adds this directory holds the unmodified sources, so `git diff` from it shows every change.

After a change to `grammar.js`, regenerate with tree-sitter CLI 0.26.5 from this directory and commit `src/`:

```sh
tree-sitter generate
```

Changed rules: empty script blocks, paths that start with a variable (`$PSScriptRoot/x.ps1`), bare words in argument lists, dotted and generic base classes, `: base(…)`, attributes on enums, classes, several per member and on values, `OutputType([T], Name = …)`, nested and arity type names, jagged arrays, upper-case number suffixes, `-band`/`-bor`/`-bxor` in method arguments, `.Where{…}`/`.Where(…)`/`.ForEach(…)`, `??`, `??=`, `? :`, `switch` clauses on one line, a statement after `param()` on its line, `break`/`continue` with a bare label, a method call as a command argument (`F $a.B().C`), and script-level `begin`/`process`/`end` blocks. The scanner no longer ends a statement before an `else`, `elseif`, `catch` or `finally` on the next line (`$x = if (…) {…}`).

## Licenses

The upstream code is MIT, and stays under it. The changes that mini-consumes-tokens makes to `grammar.js` and `src/scanner.c` are original code of this project and, like the rest of it, are licensed under [Apache-2.0](../LICENSE). A diff against the published `tree-sitter-powershell` 0.26.6 crate shows which lines those are. The generated `src/parser.c`, `src/grammar.json` and `src/node-types.json` contain both. Hence the crate's `Apache-2.0 AND MIT`.

Keep these files and the header of `src/scanner.c` when the grammar is updated:

- [LICENSE](LICENSE), Airbus CERT: [`airbus-cert/tree-sitter-powershell`](https://github.com/airbus-cert/tree-sitter-powershell) 0.26.6, commit `65ea6919`, the source of this copy.
- [LICENSE-MICROSOFT](LICENSE-MICROSOFT), Microsoft: `src/scanner.c` has a Microsoft copyright header that says it is under the MIT License and refers to a LICENSE file. Upstream does not include that file or say where the scanner comes from.
  - The closest source found is commit `1ac09052` (2019) of [`PowerShell/tree-sitter-PowerShell`](https://github.com/PowerShell/tree-sitter-PowerShell), and this is the license of that repository. It has the same header, and 41 of the 50 non-blank lines of upstream's first scanner (`dfefad07`, 2023) match it, apart from the case of a function prefix.
  - That strongly suggests a connection. It does not prove that the file was copied from there: no record of it was found, and both could come from another source. The year 2019 is that of the repository's license; the header has none.
- [LICENSE-TREE-SITTER](LICENSE-TREE-SITTER), Max Brunsfeld: the headers in `src/tree_sitter/`, which the tree-sitter CLI writes; each is identical to a version in the [`tree-sitter/tree-sitter`](https://github.com/tree-sitter/tree-sitter) history. This is the license of tree-sitter 0.26.5.
