# ADR-064: Migration 52 parses Objective-C files and headers again

## Status
Proposed (2026-12-31).

## Context
- `.h` files went to the C++ parser only, which rejects `@interface`, so an Objective-C project had no header in its index.
- The Objective-C parser now claims a header by its content, reads annotation macros it used to reject and records more uses.
- A plain `reindex` skips unchanged files and rejected files, so an existing index would keep the old rows.

## Decision
- A parser can declare extensions it shares with another one (`LanguageParser::shared_extensions`) and claim a file by content (`claims`). A header is Objective-C when it has `#import` or an Objective-C `@` directive outside comments. If the Objective-C parser cannot read it, the C++ parser still tries.
- Migration 52 changes data only: it clears the content hash of Objective-C and C files (the C walker both share records more uses), of `.h` files indexed as C++, and of `.m` and `.h` syntax errors. No row is deleted.

## Alternatives
- Try C++ first and Objective-C only after a failure: a header with only `#import` and C declarations would stay C++, and names do not resolve across languages.
- No migration, and a changelog note to run `reindex --force`: indexes stay mixed without any warning.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 52.
- The first reindex after the upgrade parses every `.c` file and every C and C++ `.h` file once more, also in projects without Objective-C.
- A class or method declared in a header and defined in a `.m` is two symbols, as in C++, so a call to it lists both as candidates.
- Upgrade and rollback are as in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `objc_migration_reparses_objc_files_and_headers`.
- `mct-languages/src/lib.rs` `a_header_goes_to_the_language_it_is_written_in`.
- `mct-lang-objc/tests/parse.rs` and the unit tests of `annotations.rs`.
