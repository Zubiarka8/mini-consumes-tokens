# ADR-071: Migration 59 parses Ruby files again

## Status
Proposed (2027-01-02). The owner has not approved the migration or its cost.

## Context
- The Ruby parser now records bare calls, calls in default values, constant uses, aliases, what `Struct.new`, `Class.new` and `Data.define` blocks define, fields and constants set by every assignment form, and what a call on `self` proves. A superclass written `Base[7.0]` is `Base`.
- A plain `reindex` skips files whose content is unchanged, so an existing index would mix old and new rows until each file changes. [ADR-070](070-r-reparse-migration.md) solved the same problem for R.

## Decision
- Migration 59 changes data only: it clears `files.content_hash` of Ruby files. No table, column, index or view changes, and no row is deleted.
- Syntax errors keep their hash: this parser change accepts no file that was rejected before.

## Alternatives
- No migration, and a changelog note to run `init --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Add Ruby to migration 58: an index already at 58 would never run it.
- Record only constants that the same file defines: smaller, but a class used from other files only as a constant is still reported as dead code.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 59.
- The index holds more relations, and each takes about 100 bytes with its indexes. Release builds of both versions on one laptop that was running other work, in alternating order, on four Ruby projects of different sizes (`init`: median of 3; one-file `reindex`: up to eight files per project, one line added to each):

  | Measure | Change, lowest to highest project |
  |---|--:|
  | `init` instructions | +6% to +19% |
  | Index size after `init` | +13% to +43% |
  | One-file `reindex` instructions, median | +1% to +12% |
  | One-file `reindex` instructions, worst file | +9% to +25% |

  Most of the growth is constant uses. A project that writes type annotations as Ruby code grows most, because every annotation names constants.
- A one-file `reindex` decides again every relation that names something the file declares. A file that reopens a namespace module declares its name, so every use of that module is decided again. A call on `self` carries the type's name only when the file repeats the method's name: with it, every subclass of a superclass the file names was decided again too.
- The first reindex after the upgrade takes about twice the instructions of a new `init`, as for R.
- `find_symbol`, `find_callers`, `find_calls`, `impact_analysis`, `build_context_pack`, `type_hierarchy` and the Obsidian vault took the same time in both versions. `find_references` takes longer for a name that had no reference before.
- On one project `find_dead_code` reports 92% fewer candidates.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback). `status` is enough to migrate the index, and the migration makes no backup.

## Verification
- `mct-index/src/schema.rs` `ruby_migration_reparses_only_ruby_files`.
- `mct-cli/tests/ruby_upgrade.rs`: an index of schema 58 with a saved decision is upgraded, gets a second decision and is rolled back to the copy; both decisions still apply.
- `mct-lang-ruby/tests/scope_and_objects.rs` for the parser.
- Release builds of both versions on a project of several languages: a plain `reindex` parsed the Ruby files and no other, and the index equaled a new one (`compare-index`: no symbol or relation differs). The old binary refused the migrated index and opened the copy made before the upgrade.
- Prism (`@ruby/prism`), Ruby's own parser, as the oracle on the same projects, by name and line. Share of what is in the source and not in the index:

  | | Before | After |
  |---|--:|--:|
  | Bare calls | 99.6% | 0 |
  | Other calls | 0.14% | 0.04% |
  | Constant uses | 92% | under 0.01% |
  | Aliases | 100% | 0 |
  | Classes, modules and constants | 0.06% | 0 |
  | Fields | 16% | 13% |
  | Locals | 0.9% | 0.3% |

  The fields left are the caches of methods of the same name, left out on purpose, but for a few in types built by `Struct.new`, which the comparison does not model. Most of the calls left are `autoload`, now an import, or build a closure, which has its own row.
- Not tested: an upgrade while another process writes or that is interrupted, an index older than version 58, decisions with real binaries, and Linux or Windows.

## Known limits
- `a.f = x` calls `f`, so a `def f=` is not reached by it.
- A call that no type in the file explains still resolves by name alone: one method of that name in an unrelated class is reported as its target.
- When a type defines both `def x` and `def self.x`, a call on `self` to `x` is ambiguous between the two, as `self.x` was before. The parser knows which one it is, but the index stores no level to match it with; that needs a column and a rule in the candidates view. About 0.1% of the pinned calls measured are affected.
- A method of another object (`class << obj`, `def obj.x`) inside a type is still listed as a member of that type, as before, so `Type.x` finds it. A call on `self` is not pinned across the two.
- Two objects are the same only when the same constant names them. Calls between methods that separate `def obj.x` give to one variable are ambiguous.
- The grammar rejects a few files that Ruby accepts, as before.
- A block in the body of a type may run on an instance (`helpers { total }`). Its calls on `self` are pinned only to methods of the type itself, so one to an instance method resolves by name.
- `.rake`, `.gemspec`, `Rakefile` and `Gemfile` are not indexed.
