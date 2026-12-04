# scripts/

Wrappers for the commands this repo's contributors (and coding agents) run
over and over. Each one prints a short summary and sends the full output to
`target/script-logs/`, so a routine check costs a few lines of terminal
output — or of an agent's context — instead of hundreds.

Scripts are split by operating system, one directory each, with the same
script names and flags wherever both exist:

| Directory | For | Status |
|---|---|---|
| `unix/` | macOS and Linux (bash 3.2+, so macOS's `/bin/bash` works) | the scripts below |
| `windows/` | Windows (Windows PowerShell 5.1+ or PowerShell 7+) | the same scripts as `.ps1` — see `windows/README.md` |

## ci/

The CI planner, used by `.github/workflows/ci.yml` and `ci-recovery.yml`. It needs only Python 3.11+ (standard library) and git, plus cargo for `plan`, and it runs on every OS. Design and evidence: [docs/01-architecture/ci-cd.md](../docs/01-architecture/ci-cd.md). Exit codes: 0 ok, 1 the check failed, 2 usage or environment error. Logs are `key=value` lines on stderr.

| Command | What it does |
|---|---|
| `python3 scripts/ci/main.py plan --base <sha> [--head <sha>] [--event E]` | Risk level R0 to R4, the crates and platforms to test, and one reason per changed path, from `git diff` against the merge base, `cargo metadata` and `ci_policy.toml`. A missing base, an unknown path or a failed `cargo metadata` means the full suite. `--strict` makes them an error instead. |
| `python3 scripts/ci/main.py plan --event schedule --scope extra` | The platform matrix of `ci-full.yml`: every target a PR does not test. `--scope all` gives all eight. |
| `python3 scripts/ci/main.py run … --dry-run` | The cargo build, test and clippy commands the plan selects. Without `--dry-run` it runs them and stops at the first failure. |
| `python3 scripts/ci/main.py gate` | The `ci-gate` job: reads `toJSON(needs)` from `$NEEDS_JSON` and fails unless every required job succeeded. |
| `python3 scripts/ci/main.py recovery --repo R --run ID [--apply]` | Classifies a run's failed jobs as infrastructure or code failures. `--apply` reruns only the infrastructure ones, within `max_attempts`. Needs `gh`. |
| `python3 scripts/ci/main.py metrics --repo R --since YYYY-MM-DD` | Queue time, run time and outcomes per job, plus total runner minutes. Needs `gh`. |
| `python3 scripts/ci/main.py cache-key --target T` | A cache key with the target and host arch. Fails when the runner's arch does not match a native target. |
| `cd scripts/ci/tests && python3 -m unittest discover -t . -s .` | The planner's own tests. |

## Documentation checks

Python 3 standard library (`check-specs.py` needs 3.9+), any OS. Exit codes: 0 ok, 1 the check failed; `check-specs.py` also exits 2 on a usage error. Neither runs in `check.sh` or CI.

| Command | What it does |
|---|---|
| `python3 scripts/check-parser-checklists.py` | The parser checklists agree with each other and with their totals. |
| `python3 scripts/check-specs.py [--root DIR]` | Structure and cross-references of `specs/`: links and anchors, requirement IDs, `INDEX.md` rows, change folders, templates. One `file:line: problem` line each. What it checks and what it leaves to review: [specs/README.md](../specs/README.md#checks). Tests: `python3 scripts/tests/test_check_specs.py`. |

## unix/

| Script | What it does |
|---|---|
| `check.sh` | CI's checks locally: `cargo fmt --check`, `cargo test`, the CI clippy invocation (unwrap/expect/panic denied), the `mct-eval` quality gate. One line per step; on failure, only the unformatted files, the failing tests' panic messages, the lint headlines with their location, or the eval regressions. The status lines are also kept in `target/script-logs/check-summary.md` for `pr-body.sh`. `-p <crate>` for one crate (skips eval), `--only fmt\|test\|clippy\|eval`, `--no-eval`, `--no-fail-fast` (run every test target after a failure), `--isolated-target` (this checkout's own Cargo target, `target/review-check` or `MCT_CHECK_TARGET_DIR`). |
| `review-check.sh [check.sh options]` | `check.sh --isolated-target --no-fail-fast`, then a Markdown table of the results in `target/script-logs/review-check-table.md` (and the failed test targets). Other options are forwarded to `check.sh`. Windows: `scripts/windows/review-check.ps1`. |
| `pr-body.sh [file]` | A PR description draft whose Verification section is copied from the last `check.sh` run and whose token figures come from the last `token-report.sh` run, so the numbers are not written from memory. Runs nothing. Warns when a log is from another commit than HEAD, from a dirty tree, or from a partial `check.sh` run. Default output: `target/script-logs/pr-body.md`. |
| `branch-worktree.sh <branch> [base]` | A new branch in its own worktree, cut from `origin/main` (or `base`), in a sibling directory of this checkout. Fetches origin first, refuses an existing branch or path, and prints the directory to `cd` into. |
| `sync-skills.sh [worktree]` | Makes every project-local skill available in a worktree: copies the skills missing from the primary checkout's `.agents/skills` (never overwrites or deletes, skips caches) and ensures `.claude/skills` points at them. `branch-worktree.sh` runs it automatically. |
| `preview-branches.sh [--no-build] [--base-path P] [--port-start N] <branch>...` | Builds each branch's website with the deployment base path and serves it on its own free port (from 4700), after syncing skills and running `npm ci` when needed. Checks the page and its CSS answer 200 before printing the URL. `--stop` stops every preview it started. The branches need worktrees. |
| `clean-merged-worktrees.sh [--dry-run]` | Runs `cargo clean` in each linked worktree whose branch is already merged into `origin/main` (or `main`), freeing its `target/` folder. Skips the primary checkout, detached and main branches, unmerged branches, worktrees without `Cargo.toml`, and worktrees with a running process in them (working directory or command line). Refuses when `CARGO_TARGET_DIR` is set. Compares against the last fetched base, so run `git fetch` first; squash-merged branches are not detected. Sources and branches are never touched. |
| `branches-status.sh [--all]` | What hasn't reached origin: local branches with commits missing from their upstream (or from every remote branch, when they have no upstream), diverged branches, worktrees with uncommitted changes, and stashes. Each branch line shows how many commits are new relative to `main`. Only `git fetch` touches the remote. `--all` lists every branch. |
| `pr-conflicts.sh [--pr <number>] [--no-fetch]` | Fetches origin once, queries open PRs and CI once, and computes merges without changing the checkout. Reports conflicting files, overlap between PRs, divergence and PRs whose merged tree adds nothing to the base. Logs exact base/head revisions in `target/script-logs/pr-conflicts.json`. `--prepare <number> --worktree <new-path>` creates a new branch/worktree and starts a merge for manual review; it never commits, pushes or closes PRs. Python 3.9+ and authenticated `gh` required. Exit 0: no conflicts, 1: conflicts found (including a prepared conflicted merge), 2: usage/tool error. Windows: `scripts/windows/pr-conflicts.ps1`, same flags. |
| `publish-branch.sh <branch> [--title <t>] [--dry-run]` | Pushes a local branch to origin and opens a PR against `main`. Fast-forward only: refuses when the push would need a force, and when the branch has nothing new relative to `main`. Pushes only when a PR is already open. Uses the branch's upstream name when it is on origin, otherwise the same name. The PR body lists the commits and ends with the Claude Code footer. Needs `gh`. `--dry-run` shows the plan without pushing. |
| `release.sh bump <x.y.z\|patch\|minor\|major>`, `dry-run`, `publish` | The scriptable steps of `RELEASING.md`. `bump` sets every workspace and internal dependency version and the README badge, refreshes `Cargo.lock` and the fuzz lockfiles and commits (on `main`, on a new `release-<x.y.z>` branch). `dry-run` checks the dated CHANGELOG section, runs `check.sh` and the installer test, opens the PR with `publish-branch.sh` and waits for a manual Release run. `publish` checks `origin/main`'s version, CHANGELOG and CI, pushes the `v<x.y.z>` tag (this publishes the GitHub Release) and waits until the release has its twelve assets. Never runs `cargo publish`. Needs `gh`. |
| `review-compat.sh [commit]` | Live compatibility tests of review decisions: this checkout's `mct-cli web` and the one at `commit` (default `e68aec9`) save decisions in one temporary project, alternately and concurrently (`crates/mct-cli/tests/review_compat.rs`, ignored by default). Builds the older binary once from a `git archive` under `target/review-compat/`. macOS and Linux only. |
| `reinstall.sh` | `cargo install` of `mct-mcp-server` and `mct-cli` from this checkout, rebuilds `.mct-index/index.sqlite3` if its schema is newer than the checkout's, then runs `mcp-smoke.sh`. `--reindex` to always rebuild, `--semantic` for `--features semantic`, `--server-only`. Run it after switching branches or merging a server change, then `/mcp`. |
| `mcp-smoke.sh` | Starts the server over stdio, sends `initialize` + `tools/list`, reports the tool count or the real startup error behind Claude Code's `CONNECTION_CLOSED`. `--dev` for a fresh `target/debug` build, `--expect <tool>` to assert a tool is listed, `--list`. |
| `web.sh` | Serves the local dashboard (`mct-cli web`) and opens it in the default browser (`open` on macOS, `xdg-open` on Linux). `--dev` runs this checkout via `cargo run`, `--port N`, `--no-obsidian`, `--no-open`, `--root DIR`. Ctrl-C stops it. |
| `web-reload.sh` | Puts the dashboard being edited on localhost and proves the page is current: rebuilds the web-ui bundles when their sources changed, rebuilds `mct-cli` (this checkout's `target/`, toolchain 1.96.0), restarts the server on the port (only an `mct-cli` process there is stopped), then compares every served file with its source and fails on any difference. `--port N`, `--stop`. |
| `web-check.sh` | CI's `web-bundles` job locally, one line per step: web-ui Prettier and tests, bundle rebuild and freshness, dashboard Prettier and tests. `check.sh` runs none of them. `--fix` runs Prettier `--write` first, `--clean` removes both `node_modules` at the end. |
| `new-tool-check.sh <tool>` | The wiring checklist for a new MCP tool (`#[tool]` method, `tools.ttc`, `KNOWN_TOOL_NAMES`, `TOOL_CATEGORIES`, `batch` dispatch, tests, eval suite, README, CLAUDE.md, protocol spec) with what's still missing, then the catalog tests. `--no-tests` to skip them. |
| `new-language-check.sh <suffix>` | The same for a new `crates/mct-lang-<suffix>` (CONTRIBUTING.md's checklist): `mct-core`/grammar dependencies, `LanguageParser` impl, workspace member and dependency, both `Cargo.toml`s and `build_registry`s, `tests/parse.rs` with a `ParseError::Syntax` case, fuzz harness and its CI matrix entry, README and `internal/checklist.md`. Then the crate's tests and mct-cli's registry tests. `--readme-name 'C++'` when README spells it differently, `--no-tests`. |
| `token-report.sh` | Every token measurement in one screen: MCP tool vs grep+read per language (`token_benchmark`), JSON/TOON/text per response shape (`format_benchmark`), each composite tool vs separate calls (any `mct-mcp-server` test printing `% fewer`), and `mct-eval`'s catalog/response totals. `--markdown <file>` for a PR body, `--no-eval`. |
| `reindex-delay-smoke.sh` | Smoke test for incremental indexing delay behavior. |
| `corpus-report.sh <lang>` | One language's long-fixture corpus (issue #74): its `tests/corpus.rs` tests, then the `mct-corpus` report — files/lines/symbols/relations totals and relations name-matched across files, per-kind counts, the `internal/corpus-progress.md` cells, and heuristic checks for the usual parser bugs (file module ending past EOF, locals or nested bodies taken as symbols, relations outside their owner's range, members without a parent, odd names, a name that is both a method and a function, the most frequent callees not defined in the corpus). Replaces reading `expected.snap`. `--bless` regenerates the snapshot first, `--update-progress` rewrites the crate's counts and the summary line in the progress table. |
| `ci-failures.sh [<run-id>]` | Why a CI run failed, in one screen: the jobs that failed and the first error lines of each (compiler errors, panics, failed assertions with the line after), instead of the full `gh run view --log-failed` output. Default: the latest failed run on the current branch. While the run is still going, `--log-failed` has nothing, so the logs of the jobs that already failed are read through the API. Full log in `target/script-logs/ci-failures.log`. Needs `gh`. |
| `pr-status.sh <number>` | A pull request in a few lines: title and state, review decision, merge readiness, checks passed/failed/running with the first failing names, and the latest comment. Filtered by `gh`'s own `--jq`, so no jq install. Needs `gh`. |
| `pr-sync.sh <branch> [--base <b>] [--push] [--no-fetch]` | Brings a PR branch up to date: merges its base (the PR's base branch, else `main`) into it, in the worktree where the branch is checked out or a new sibling one. Conflicts in the append-only ledgers (`docs/plans/2026-11-10-phase-2-3-tracker.md`, `errors/HISTORY.md`) keep both sides (the base section of a three-way conflict is dropped); any other conflict stops with the merge in progress and the files listed. Plain push only with `--push`; never forces. Exit 0 merged or up to date, 1 conflicts left, 2 usage error. Windows: `scripts/windows/pr-sync.ps1`. |
| `pr-overview.sh [--all] [--limit N]` | Every open PR in one screen: merge state, base branch when it is not `main`, and checks passed/failed/running. Lists only the PRs that need attention unless `--all`. One small `gh` query per PR, retried, because one big GraphQL query times out on a repository with many PRs. Exit 1 when a PR conflicts or has failing checks. Needs `gh`. Windows: `scripts/windows/pr-overview.ps1`. |
| `check-many.sh [--toolchain T] [--timeout MIN] <worktree>... [-- check.sh options]` | `check.sh` in several worktrees, one after the other, each with its own Cargo target directory, the CI toolchain (default `1.96.0`) and a time limit (default 40 minutes) after which the run is killed and reported as timed out, so a hanging test does not block the batch. One line per worktree and a table in `target/script-logs/check-many.md`. Windows: `scripts/windows/check-many.ps1`. |
| `corpus-progress-check.sh` | Checks the issue #74 progress table against GitHub: every row marked `In PR` must name an open PR, every `Done` row a merged one. Exits 1 and says which row to fix. Needs `gh` authenticated. The table's own consistency (statuses, PR numbers, summary counts) is a CI test, `repo_ledgers.rs`. |
| `parse-probe.sh <files…>` | Parses each file with this project's parsers (`mct-cli probe`), nothing indexed: symbol/relation counts, or the first syntax error with its source line. For finding which construct a grammar rejects — one suspect snippet per file, all probed at once. |
| `install-hooks.sh` | Installs the git hooks under `hooks/` (copied, so they survive checking out older branches; re-run to update, `--uninstall` to remove). Today one: `post-checkout`, which on a branch switch that changes the index schema's migration count rebuilds `.mct-index/index.sqlite3` if it's now newer than the installed binaries (the `CONNECTION_CLOSED` failure) and says how to serve the branch. Silent otherwise; `MCT_SKIP_HOOKS=1` skips it. |

### Reviewing an existing PR

Use `scripts/unix/pr-review.sh <start|status|push|cleanup> <number>` (or `scripts/windows/pr-review.ps1` on Windows) to prepare a detached worktree, inspect its state, push committed changes, or remove a clean published worktree. Use `--worktree <path>` to choose a worktree and `--dry-run` to preview actions. The script requires Git, authenticated `gh`, and Python 3.9 or later. It does not review code, run tests, edit PR descriptions, or merge PRs.

Run `python3 scripts/unix/tests/test_pr_review.py` for tests using disposable repositories.

### Installer regression

Run `python3 scripts/unix/tests/test_pr_sync.py` to verify `pr-sync.sh` (ledger conflicts keep both sides,
other conflicts stop the merge, an up-to-date branch is left alone) against a bare origin and a clone.
Run `python3 scripts/unix/tests/test_pr_conflicts.py` to verify conflict detection,
redundant changes, stale-head rejection and isolated merge preparation using
temporary Git repositories. No network access is required.

For conflict recovery, use short-lived branches and sequence PRs that edit the
same files. Update a published branch by merging its current base when history
must be preserved, review both sides, regenerate snapshots from the combined
code, and run `check.sh` before a normal fast-forward push. Close a redundant
PR after verifying its changes are already incorporated. The report and prepare
mode automate diagnosis and isolation; semantic resolution remains a reviewed
change. See [GitHub's conflict guidance](https://docs.github.com/en/pull-requests/reference/merge-conflicts).

Run `python3 scripts/unix/tests/test_install.py` (Python 3) to exercise
`install.sh` against a local release fixture. It verifies both executables
are installed into the requested directory, including paths with spaces,
without downloading or installing a remote release. CI runs this check on
Linux and macOS.

### Logs

Every log in `target/script-logs/` has a fixed name per script and step,
and the next run of that script overwrites it, so the directory stays at a
few dozen small files and never needs emptying. Deleting it, or
`cargo clean`, is always safe. The scripts create no other temporary files.

Each log starts with a line recording the command, when it ran and which
checkout it ran against, so you can tell an old log from the one you just
produced:

```
# scripts/unix/check.sh -p mct-core — 2026-09-26 19:21:05 +0200 — chore/scripts@9e362dc-dirty
```

`head -n1 target/script-logs/*` shows all of them at once (PowerShell:
`Get-ChildItem target\script-logs | % { Get-Content $_.FullName -TotalCount 1 }`).
`smoke-stdout.jsonl` is the exception: it holds the server's raw JSON-RPC
replies, so it gets no header line (its file date is the only record).
`token-report.md` has the same line as an HTML comment, so it doesn't show
in a PR body.

`lib.sh` holds the shared helpers and refuses to run on anything but macOS
or Linux; `windows/lib.ps1` is its counterpart and refuses anything but
Windows. Every script takes `--help`; `mcp-smoke.sh` needs `jq` or
`python3` (`mcp-smoke.ps1` needs nothing extra). Exit status is 0 on
success, 1 on a failed check, 2 on a usage error.

## windows/

`check.ps1`, `reinstall.ps1`, `mcp-smoke.ps1`, `new-tool-check.ps1`,
`new-language-check.ps1`, `token-report.ps1`, `corpus-report.ps1`,
`parse-probe.ps1`, `web.ps1` and `install-hooks.ps1` — one
per script above, same flags, output lines, logs and exit codes. `branches-status`, `clean-merged-worktrees`, `preview-branches`, `publish-branch`, `reindex-delay-smoke`, `release`, `review-compat` and `sync-skills` are unix-only for now. The
differences are Windows ones, listed in `windows/README.md`.

## Codex review scripts

| Script | What it does |
|---|---|
| `codex/review/00-setup-dirs.sh` | Creates review output directories. |
| `codex/review/01-validate-config.sh` | Validates the Codex multi-agent configuration. |
| `codex/review/02-validate-agents.sh` | Validates the reviewer agent definitions. |
| `codex/review/03-launch-native.sh` | Starts the native multi-agent review. |
| `codex/review/04-launch-parallel.sh` | Starts the manual parallel review. |
| `codex/review/05-aggregate.sh` | Combines individual reports. |
| `codex/review/06-cleanup.sh` | Archives and cleans review output. |

The review flow is read-only and writes reports under `.review-output/`. See
`codex/review/README.md` for setup, roles, requirements and the full sequence.

## Command helpers

`./scripts/run.sh <subcommand>` dispatches common checks and reports, including
`review`, `review-parallel` and `review-cleanup`. Run `./scripts/run.sh` for
the full subcommand list. `./scripts/help.sh [category]` lists commands by
category.
