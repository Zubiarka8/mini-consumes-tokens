#!/usr/bin/env bash
# The CI `web-bundles` job on this machine, with one line per step: web-ui
# Prettier and tests, the bundle rebuild and its freshness, then the
# dashboard's Prettier and tests (src/web/app against the bundles). check.sh
# runs none of these, so run this after touching crates/mct-cli/web-ui or
# crates/mct-cli/src/web.
#
# Usage:
#   scripts/unix/web-check.sh          # every step, like CI
#   scripts/unix/web-check.sh --fix    # run Prettier --write first
#   scripts/unix/web-check.sh --clean  # remove both node_modules at the end
#
# Installs node_modules with `npm ci` when missing. Full output of each step:
# target/script-logs/web-check-<step>.log.
#
# Exit status: 0 when every step passed, 1 otherwise, 2 on usage errors.

source "$(dirname "$0")/lib.sh"

fix=0 clean=0
while [ $# -gt 0 ]; do
  case "$1" in
    --fix) fix=1; shift ;;
    --clean) clean=1; shift ;;
    -h | --help) sed -n '2,17p' "$SCRIPTS_DIR/$(basename "$0")" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown argument: $1 (see --help)" ;;
  esac
done

UI="crates/mct-cli/web-ui"
DASH="crates/mct-cli/tests/dashboard"
BUNDLES="crates/mct-cli/src/web/review-dist crates/mct-cli/src/web/notes-dist crates/mct-cli/src/web/graph-dist"
failed=0

# `step <name> <dir> <command…>`: runs the command in dir, logs it, prints one line.
step() {
  local name="$1" dir="$2" log="$LOG_DIR/web-check-$1.log"
  shift 2
  new_log "$log"
  if (cd "$dir" && "$@") >>"$log" 2>&1; then
    echo "ok    $name"
  else
    echo "FAIL  $name ($log)"
    grep -E '✖|×|FAIL|not ok|\[warn\]|error' "$log" | cap 15 "$log"
    failed=1
  fi
}

[ -d "$UI/node_modules" ] || step install-web-ui "$UI" npm ci
[ -d "$DASH/node_modules" ] || step install-dashboard "$DASH" npm ci

if [ "$fix" = 1 ]; then
  step format-web-ui "$UI" npx prettier --write .
  step format-dashboard "$DASH" node_modules/.bin/prettier --write . ../../src/web/app
fi

# Bundle freshness compares against what the bundles were before this run:
# a source change whose bundle was never rebuilt shows up as a new diff.
before="$(git diff -- $BUNDLES | git hash-object --stdin)"
step prettier-web-ui "$UI" npm run format:check
step test-web-ui "$UI" npm test
step build-bundles "$UI" npm run build
after="$(git diff -- $BUNDLES | git hash-object --stdin)"
if [ "$before" = "$after" ]; then
  echo "ok    bundles-fresh"
else
  echo "FAIL  bundles-fresh: the rebuild changed review-dist/, notes-dist/ or graph-dist/; commit them"
  git diff --stat -- $BUNDLES | cap 10 "(git diff)"
  failed=1
fi
step prettier-dashboard "$DASH" npm run format:check
step test-dashboard "$DASH" npm test

if [ "$clean" = 1 ]; then
  rm -rf "$UI/node_modules" "$DASH/node_modules"
  echo "removed node_modules"
fi
exit "$failed"
