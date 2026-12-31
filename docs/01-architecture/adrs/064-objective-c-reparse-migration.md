# ADR-064: Migration 52 parses Objective-C files and headers again

## Status
Accepted (2026-12-31). The owner directed to proceed and take the recommended choices, without a separate approval of this migration or its cost; the direction is recorded in issue [#824](https://github.com/Zubiarka8/mini-consumes-tokens/issues/824).

## Context
- `.h` files went to the C++ parser only, which rejects `@interface`, so an Objective-C project had no header in its index.
- The Objective-C parser now claims a header by its content, reads annotation macros it used to reject and records more uses.
- A plain `reindex` skips unchanged files and rejected files, so an existing index would keep the old rows.

## Decision
- A parser can declare extensions it shares with another one (`LanguageParser::shared_extensions`) and claim a file by content (`claims`). A header is Objective-C when it has an Objective-C `@` directive outside comments and macro bodies, which the C++ parser cannot read even inside an `#if`, or when every build of it imports `Foundation`, `UIKit`, `AppKit` or `Cocoa`, which C and C++ cannot compile. Every build does so outside any `#if` except an include guard: an `#ifndef X`, `#define X` … `#endif` around the whole file. Around a part of it, that is a feature guard. A header with such an import only inside an `#if`, or with any other `#import`, can be valid C and C++ too, so the C++ parser reads it and the Objective-C one only if C++ fails. Whichever goes first, the other tries a file the first cannot read.
- Migration 52 changes data only: it clears the content hash of Objective-C and C files (the C walker both share records more uses), of `.h` files indexed as C++, and of `.m` and `.h` syntax errors. No row is deleted.

## Alternatives
- Try C++ first for every header: one with `<Foundation/Foundation.h>` and only C declarations or constants would stay C++, and names do not resolve across languages.
- Take any `#import` as Objective-C: C++ files lose the declarations of a C++ header that uses it.
- No migration, and a changelog note to run `reindex --force`: indexes stay mixed without any warning.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 52.
- Version 52 was in development for several commits. An index that an earlier build of this branch brought to 52 is not cleared again, so a plain `reindex` keeps its old rows: run `mct-cli --root . reindex --force` once. No release has version 52, and an upgrade from 51 or older needs nothing.
- The first reindex after the upgrade parses every `.c` file and every C and C++ `.h` file once more, also in projects without Objective-C.
- A class or method declared in a header and defined in a `.m` is two symbols, as in C++. A relation whose only two candidates are such a pair (same name, class and kind, and for a method both `+` or both `-`) resolves to the definition when it is read, so walks go on through it; both stay stored as candidates. With a third candidate, such as a protocol's declaration or a second class with the selector, it stays ambiguous: the receiver's type is not inferred.
- A `static` function or variable of a `.m` is file-scoped, so it is a candidate only in its own file and never the pair of a header's declaration. A pair of external functions or variables stays ambiguous when a C or C++ source file has a non-`static` one of the same name, since the header may declare that one.
- A saved decision stays in its file, but it is shown as `needs-reevaluation` when the finding's code extent changed between versions. This happens to a class whose extension (`@interface X ()`) the old parser listed as a second class.
- On eight public Objective-C projects, rejected headers went from 1069 to 52 and rejected `.m` files from 114 to 35. On two of them, every method, field and function that clang's AST lists in the checked directories is indexed.
- Release builds before and after, 7 alternating runs on one laptop also running other work, so instructions are the reliable figure. Medians:

  | Set | Indexed files | `init` instructions | One-file `reindex` instructions | The same without the vault | One-file `reindex` wall | Peak memory of `init` | Index size |
  |---|---|---|---|---|---|---|---|
  | 1 | 21 → 33 | +4% | +35% | +34% | 90 → 120 ms | 32 → 32 MB | +35% |
  | 2 | 148 → 244 | -4% | +18% | +10% | 140 → 170 ms | 49 → 53 MB | +35% |
  | 3 | 1,135 → 1,493 | -8% | +20% | +7% | 210 → 270 ms | 62 → 70 MB | +28% |
  | 4 | 279 → 363 | +11% | +9% | +7% | 210 → 250 ms | 125 → 136 MB | +12% |

  The growth comes from the files that were rejected before. On the larger sets most of the extra reindex time is the Obsidian vault, which checks every indexed file; the rest is candidates for names that now also have a header symbol. Query time did not change.
- Calls resolved to one definition, before the change and after it: 866 → 1,622, 1,704 → 1,893, 337 → 749 and 1,043 → 17,064 on the same sets. Without the pairing of declaration and definition the first two fell to 357 and 916.
- A header whose only sign of Objective-C is a quoted `#import` or a macro body stays C++, as before, so an Objective-C call to a function or macro it declares is unresolved. On eight projects this is 25 headers; in one of them 159 calls, mostly to logging macros, stay unresolved for it. On all eight, C and C++ calls resolve as they did before the change.
- `find_dead_code` lists more candidates on projects that use their headers from `.mm` or Swift files, whose uses are not linked.
- Upgrade and rollback are as in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `objc_migration_reparses_objc_files_and_headers`.
- `mct-languages/src/lib.rs` `a_header_goes_to_the_language_it_is_written_in`, with C, C++, Objective-C and mixed headers.
- `mct-lang-objc/tests/parse.rs` and the unit tests of `annotations.rs`.
- Four projects indexed by the previous build and upgraded with a plain `reindex` list the same symbols as a new index.
- `mct-cli/tests/objc_headers.rs`: resolution and walks through a header declaration, linkage, name collisions with C, and incremental changes of both and of a header's language.
- Upgrade, refusal by the old binary, both ways back and a second upgrade on two of the projects, with decisions saved on real findings before the upgrade and after the backup: `review-decisions.toon` was byte-identical after each rollback, every decision applied again where its finding exists, and each index listed the same symbols as a new one. Restoring the whole folder loses the later decisions, as ADR-063 warns.
- Not verified: the dashboard was not opened. The decisions were saved and read through the store it uses.
- Not tested: an upgrade while another process writes, a power loss, and the rollback on Linux or Windows.
