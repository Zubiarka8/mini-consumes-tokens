# store-indexing-project

A small online store written in Python 3 with the standard library only. It has no real payments. It is a test corpus for MCT: the MCP server that indexes code. You can use it to see which symbols and relations MCT indexes, misses, gets wrong or finds ambiguous.

## Run

Python 3.11 or newer (developed on 3.14). Run these from this folder.

```
python3 run.py products
python3 run.py products --help
python3 run.py demo-order --coupon WELCOME10
python3 run.py report sales
python3 run.py deposit --help
```

Each command starts a fresh in-memory app with sample data. A report run on its own therefore starts empty. `report sales` shows nothing unless the same process placed orders.

## Test

```
python3 -m unittest discover -s tests -t .
```

193 tests: unit, integration (checkout, reservation, cancellation, returns, persistence, CLI, reports) and indexing (checks that `expected-index/` matches the source).

## Structure

- `src/store/`: `common`, `persistence`, `catalog`, `customers`, `identity`, `inventory`, `carts`, `pricing`, `payments`, `shipping`, `notifications`, `orders`, `reporting`, `interface` (CLI), `application.py`.
- `src/store/edge_cases/`: the only place with deliberately odd code (signatures, shadowing, decorators, async, generators, intentionally unused and duplicated code). Each module says which case it covers.
- `tests/{unit,integration,indexing}`
- `expected-index/`: `symbols.json` is generated from the source with `ast` (declared annotations only, no runtime values). `cases.json` is written by hand. See its README.
- `scripts/`: `count_lines.py`, `build_expected_index.py` (`--check` finds stale output), `compare_with_mct.py`.

## Line counts (nonblank Python lines, `scripts/count_lines.py`)

| Part | Files | Lines |
| --- | --- | --- |
| Application (`src/`) | 95 | 4133 |
| Tests (`tests/`) | 22 | 1142 |
| Scripts | 3 | 381 |

Application and tests together: 5275. Blank lines, data, docs and generated files are not counted.

## Known limits (by design)

- Identity: PBKDF2 hashing, lockout after 5 failures, sessions with a TTL, role permissions. There is no TLS, no rate limiting beyond lockout, no password reset, no CSRF handling and no persistence of sessions. Not for production.
- Persistence: `SnapshotManager` saves brands, categories, warehouses and stock only. Products are not persisted.
- Payments and shipping are simulated.

## MCT comparison

Needs `mct-cli` (checked with 0.3.2).

```
mct-cli --root . init --force --no-obsidian
python3 scripts/compare_with_mct.py
```

The script prints JSON. The table formats it parses (`list_symbols`, `type_hierarchy`, `find_callers`, `find_dead_code`, `find_duplicate_code`) are the ones the real CLI returned.

Results from the last run, reproducible with the commands above:

- **Symbols:** all 1221 declared symbols were found by file and name. None were missing.
- **Kinds that differ** (80). These are labels, not errors, but a consumer must know them:
  - 44 `@property` methods are listed as `field`. Example: `Temperature.fahrenheit`, `Cart.subtotal`.
  - 18 module constants are listed as `constant`.
  - 17 enums are listed as `enum`.
  - 1 Protocol (`Closeable`) is listed as `interface`.
- **Property getter and setter:** `Temperature.celsius` has a getter (line 43) and a setter (line 47). MCT returns one `field celsius` row spanning lines 43 to 48. The setter has no row of its own.
- **Parameters and locals:** all appear as plain `variable` rows. Nothing marks a parameter versus a local, and `self`/`cls` are not listed. Parameter kinds (`*args`, keyword-only) and annotations are not exposed by `list_symbols`.
- **Extra declarations** (137): instance attributes assigned in `__init__` or declared as dataclass fields are listed as `field`. My expected index does not record `self.x` assignments. This is a difference in what is declared, not an MCT error.
- **Inheritance:** all 10 expected class → base relations matched through `type_hierarchy`. `ABC` is `unresolved` because it is an import from the standard library.
- **Calls:** `OrderService.ship` → `InventoryService.commit_reference`, `OrderService.cancel` → `release_reference` and `ReturnService.refund` → `OrderService.transition` are `resolved`. `ReturnService.refund` → `PaymentService.refund` is `ambiguous` with 4 candidates: the call goes through `self._payments`, and several classes define `refund`. Reproduce: `mct-cli --root . call --tool find_callers --args '{"function":"refund"}'`. In `find_calls` for `refund`, `get` is ambiguous with 7 candidates and `update` with 2. `super` and `isinstance` are `external`.
- **Dead code:** `unused_helper`, `unused_formatter` and `UnusedRegistry` were reported. `UNUSED_LIMIT` (a module variable) was not reported. MCT also reported `Closeable`, `Priority`, `LowLevelError` and `returns_nothing`. A grep shows the reports are accurate for `src/`: `LowLevelError` and `returns_nothing` have no use outside their definition. `Closeable` and `Priority` are used only by `tests/unit/test_edge_cases.py` (and `Priority` inside its own method), so MCT ignored test references or the isinstance/enum use. I did not determine which. My `cases.json` dead-code list was incomplete, not MCT wrong.
- **Duplicates:** with default thresholds MCT reported no group for `edge_cases/duplicates.py`. With `min_lines=2, min_tokens=5` and a path filter it reported the pair `normalize_name_a`/`normalize_name_b` and the methods `add` and `average` of the two `ScoreKeeper` classes. It did not report the two classes as a group.

## Not verified

- Only the Python tools listed above were run. `find_references`, `impact_analysis`, `get_dependency_graph`, `semantic_search` and `hybrid_search` were not compared.
- Runtime-observed values (see `expected-index/README.md`) are not compared with MCT because MCT does not execute code.
- The whole-project duplicates run (no path filter) was not checked beyond its first page, so I do not know whether the groups show up on later pages.
- `mct-cli dead-code` (the CSV report) was run but its contents were not compared; the comparison used the `find_dead_code` tool.
