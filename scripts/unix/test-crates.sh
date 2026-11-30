#!/usr/bin/env bash
# Focused test run over several packages: one integration test target (or all
# their tests) in each named package, one summary line per run, with the CI
# toolchain. Use it for refactors that touch the same test file in many
# crates. `check.sh -p` takes a single crate and runs every test. Full cargo
# output goes to target/script-logs/test-crates.log.
#
# Usage:
#   scripts/unix/test-crates.sh [--toolchain T] [--isolated-target] [--test NAME]... <package>...
#   scripts/unix/test-crates.sh --test overrides mct-lang-csharp mct-lang-java
#
#   --test NAME         run only that test target in each package (repeatable);
#                       without it, every test of each package runs
#   --toolchain T       Rust toolchain (default 1.96.0, the CI pin)
#   --isolated-target   build into target/test-crates instead of target/, so a
#                       parallel build in this checkout does not share a lock
#
# Exit status: 0 every run passed, 1 a run failed, 2 usage error.

source "$(dirname "$0")/lib.sh"

toolchain="1.96.0"
isolated_target=0
tests=()
packages=()

while [ $# -gt 0 ]; do
  case "$1" in
    --toolchain) toolchain="${2:?--toolchain needs a value}"; shift 2 ;;
    --isolated-target) isolated_target=1; shift ;;
    --test) tests+=("${2:?--test needs a test target name}"); shift 2 ;;
    -h | --help) sed -n '2,17p' "$SCRIPTS_DIR/$(basename "$0")" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "unknown argument: $1 (see --help)" ;;
    *) packages+=("$1"); shift ;;
  esac
done

[ "${#packages[@]}" -gt 0 ] || die "give at least one package name (see --help)"

if [ "$isolated_target" -eq 1 ]; then
  export CARGO_TARGET_DIR="$ROOT/target/test-crates"
fi

log="$LOG_DIR/test-crates.log"
run_log="$LOG_DIR/test-crates-run.log"
new_log "$log"
failed=0

# One package (and optionally one of its test targets): runs cargo, prints a
# status line, and appends the run's output to the log.
run_one() {
  local pkg="$1" test="$2" label status=0 counts
  local args=(-p "$pkg")
  label="$pkg"
  if [ -n "$test" ]; then
    args+=(--test "$test")
    label="$pkg/$test"
  fi
  RUSTUP_TOOLCHAIN="$toolchain" cargo test "${args[@]}" >"$run_log" 2>&1 || status=$?
  {
    printf '\n# cargo test %s\n' "${args[*]}"
    cat "$run_log"
  } >>"$log"
  counts=$(awk '/^test result:/ {
      for (i = 1; i <= NF; i++) {
        if ($i ~ /^passed;?$/) p += $(i-1)
        if ($i ~ /^failed;?$/) f += $(i-1)
      }
      seen = 1
    } END { if (seen) printf "%d passed, %d failed", p, f; else printf "no test result" }' "$run_log")
  if [ "$status" -eq 0 ]; then
    printf '%-52s ok      %s\n' "$label" "$counts"
    return
  fi
  failed=1
  printf '%-52s FAILED  %s  (full log: %s)\n' "$label" "$counts" "$log"
  # The first compiler error, or the names of the failing tests.
  grep -m3 -E '^error(\[E[0-9]+\])?:' "$run_log" | sed 's/^/      /' || true
  awk '/^---- .* stdout ----$/ { print "      ✗ " $2 }' "$run_log" | head -n 12
}

for pkg in "${packages[@]}"; do
  if [ "${#tests[@]}" -eq 0 ]; then
    run_one "$pkg" ""
  else
    for test in "${tests[@]}"; do
      run_one "$pkg" "$test"
    done
  fi
done

rm -f "$run_log"
exit "$failed"
