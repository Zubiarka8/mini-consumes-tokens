# ADR-073: Migration 61 parses Solidity files again

## Status
Proposed (2027-01-02). The owner has not approved the migration or its cost.

## Context
- The Solidity parser now records calls with options (`v.f{value: x}()`), and uses of types, state variables, constants, enum values, and functions, events and errors as values. `import {A as B}` is a reference to `A`, and `B` means `A` in the file. Named return values and what an `assembly` block binds are variables. `new T[](n)` is no call, and `new L.C()` and the modifier `A.m()` name `C` and `m`.
- It also states what the file proves about a target: the contract, library or base that holds the member, or this file.
- A `library` is a `class`. It was a `module`, like its file, so an import of `Math.sol` was ambiguous between the file and the library in it, and `calls` skips modules.
- A plain `reindex` skips files whose content is unchanged, so an existing index would mix old and new rows until each file changes. [ADR-072](072-rust-reparse-migration.md) solved the same problem for Rust.

## Decision
- Migration 61 changes data only: it clears `files.content_hash` of Solidity files. No table, column, index or view changes, and no row is deleted.
- Syntax errors keep their hash: the grammar is the same, so no rejected file is accepted now.

## Alternatives
- No migration, and a changelog note to run `init --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Keep `library` as a `module` and tell the two apart in the candidates view: every language shares that view.
- Pin an imported name to the file in its `import`: wrong when that file only exports the name again, which the parser cannot see.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 61.
- A query or script that looks for Solidity libraries by kind `module` has to look for `class`. `find_dead_code` now considers libraries.
- `get_file_skeleton` and `get_project_overview` list what is at the top level of a file: the members of a `module`, and not those of a class. A library keeps its functions listed because the parser gives it the modifier `namespace` (`Modifier::Namespace`) in `symbol_details`; no other language uses it. The library itself is listed too. A contract stays collapsed.
- Release builds of both versions on one private Solidity project, on one laptop that was running other work. Rounded:

  | Measure | Approximate change |
  |---|--:|
  | `init`, time and CPU instructions, median of 9 pairs | +20% |
  | Index size after `init` | +25% |
  | One-file `reindex`, time, four files, median of 6 pairs each | +20% to +60% |
  | One-file `reindex`, CPU instructions, same runs | +20% to +70% |

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback). `status` is enough to migrate the index, and the migration makes no backup.

## Verification
- `mct-index/src/schema.rs` `solidity_migration_reparses_only_solidity_files`.
- `mct-lang-solidity/tests/uses.rs` for the parser. The Solidity compiler accepts its fixtures.
- Release builds of both versions on a Solidity project with one Python file: a plain `reindex` parsed the Solidity files and no other, a second one parsed nothing, and the index equaled a new one (`compare-index`: no symbol or relation differs). The old binary refused the migrated index and opened the copy made before the upgrade.
- The Solidity compiler (`solc` 0.8.31) as the oracle, on the files of the same private project that it can compile without other packages: each use it resolves to a declaration that is no parameter or local, by position. Rounded, over several thousand uses:

  | | Before | After |
  |---|--:|--:|
  | Exactly the compiler's declaration | about 24% | about 73% |
  | That declaration among several | about 23% | about 19% |
  | Not recorded | about 53% | about 8% |
  | Another declaration, or no candidate | under 1% | under 1% |

  With a `library` as a `module` and nothing else changed, about 65% of the uses reach exactly the compiler's declaration.

  Almost all the uses not recorded are struct fields. It is one project, so these are not an estimate for Solidity code in general.
- On the same project `find_dead_code` reports about 30% fewer candidates. In the files `solc` compiled, about a third of the candidates were in use before, and none is now.
- Not tested: more than one project, saved review decisions across the upgrade, an upgrade while another process writes or that is interrupted, and Linux or Windows.

## Known limits
- `value.field` and `value.f()` on a variable: its type is not followed. A field is not recorded, and a call is matched by name alone, as before.
- A file that only exports a type again (an import and no declaration) is a module with the type's name, so a use of the type is ambiguous between the two.
- Overloads are kept as several candidates. When a base may add one, a call or `emit` is pinned to its own contract only if the written types of the arguments prove that the contract's function accepts them: parameters, locals and the contract's own state variables, `msg.sender`, `msg.value`, casts, and integer and boolean literals. Otherwise it is matched by name alone.
- An inherited member that hides an import alias is not seen: the parser reads one file, so the name still means the import.
- `State.Done` is taken for a member of a type `State` the file does not declare only because the name starts with a capital.
- The parent of an enum value is the enum's simple name, so `A.Mode.On` and `B.Mode.On` are ambiguous.
- `super.f()` is pinned to the base only when there is one, and that base is in the same file and has no bases.
- `import "x.sol";` brings in names the parser cannot list, so a name the file does not declare resolves by name alone.
- The grammar reads `a == L.E.X` as `(a == L.E).X`, so `X` is not recorded there.
- A local that has the name of a declaration hides it in the whole function, also before the local is declared.
- A function declared in an `assembly` block, and a call of it, is not recorded.
- State variables and struct fields have no type in their details.
