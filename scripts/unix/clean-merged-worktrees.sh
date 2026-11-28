#!/usr/bin/env bash
# Runs `cargo clean` in every linked worktree whose branch is already merged
# into origin/main (or main, when there is no origin/main). Each worktree keeps
# its own target/ folder, which is where the gigabytes go on a contributor
# machine (10-22 GB each). Sources, branches and the primary checkout are not
# touched.
#
# Skipped, with the reason printed: the primary checkout, detached HEAD, the
# main branch, branches not merged yet, folders that are missing, worktrees
# without Cargo.toml, and worktrees with a running process in them (its
# working directory or its command line names the worktree).
#
# "Merged" is a plain ancestor check against the last fetched base, so run
# `git fetch` first; a stale base only skips more worktrees. Squash-merged
# branches are not ancestors of main, so they are skipped too. Nothing is
# fetched, pushed or deleted here.
#
# Usage:
#   scripts/unix/clean-merged-worktrees.sh            # clean the merged worktrees
#   scripts/unix/clean-merged-worktrees.sh --dry-run  # list what would be cleaned
# Exit status: 0 when every merged, idle worktree was cleaned or would be; 1 when
# a `cargo clean` failed (its output is in the log).

source "$(dirname "$0")/lib.sh"

dry=0
case "${1:-}" in
  "") ;;
  --dry-run) dry=1 ;;
  -h | --help)
    echo "usage: scripts/unix/clean-merged-worktrees.sh [--dry-run]"
    exit 0 ;;
  *) die "usage: scripts/unix/clean-merged-worktrees.sh [--dry-run]" ;;
esac

command -v cargo >/dev/null 2>&1 || die "cargo not found on PATH"
# With a shared target dir, `cargo clean` in each worktree would empty that one
# folder, which is not the per-worktree cleanup this script promises.
[ -z "${CARGO_TARGET_DIR:-}" ] || die "CARGO_TARGET_DIR is set; unset it so each worktree cleans its own target/"

base=origin/main
git rev-parse --verify --quiet "$base^{commit}" >/dev/null || base=main
git rev-parse --verify --quiet "$base^{commit}" >/dev/null || die "neither origin/main nor main exists"

log="$LOG_DIR/clean-merged-worktrees.log"
new_log "$log"

# A worktree is busy when a process has it as its working directory (lsof) or
# has its path in its command line (ps). Both lookups tolerate failure: a
# missing tool or a permission error must not make a busy worktree look idle,
# so the lookups read the output, not the exit status. The path goes through
# the environment, so this awk's own command line does not contain it.
busy_worktree() {
  local wt="$1" cwds cmds
  cwds="$(lsof -a -d cwd -Fn 2>/dev/null || true)"
  cmds="$(ps -axww -o command= 2>/dev/null || true)"
  if printf '%s\n' "$cwds" | MCT_WT="$wt" awk '
    substr($0, 1, 1) == "n" {
      d = substr($0, 2); p = ENVIRON["MCT_WT"]
      if (d == p || index(d, p "/") == 1) found = 1
    }
    END { exit !found }'; then
    return 0
  fi
  printf '%s\n' "$cmds" | MCT_WT="$wt" awk '
    index($0, ENVIRON["MCT_WT"]) > 0 { found = 1 }
    END { exit !found }'
}

# Size of a folder in KB; 0 when it does not exist.
size_kb() {
  local kb
  kb="$(du -sk "$1" 2>/dev/null | awk '{ print $1 }' || true)"
  echo "${kb:-0}"
}

kb_text() {
  awk -v k="${1:-0}" 'BEGIN {
    if (k >= 1048576) printf "%.1f GB", k / 1048576
    else printf "%.0f MB", k / 1024
  }'
}

# One "kind<TAB>path<TAB>branch-or-detached<TAB>flag" line per worktree; the
# first worktree git lists is the primary checkout.
worktrees="$(git worktree list --porcelain | awk '
  function emit() {
    if (w != "") print (n++ == 0 ? "primary" : "linked") "\t" w "\t" (b == "" ? "detached" : b) "\t" p
  }
  /^worktree / { emit(); w = substr($0, 10); b = ""; p = "" }
  /^branch /   { b = substr($0, 8); sub(/^refs\/heads\//, "", b) }
  /^prunable/  { p = "prunable" }
  END { emit() }
')"

echo "worktrees merged into $base:"
freed_kb=0
failed=0
while IFS=$'\t' read -r kind wt wtb flag; do
  [ "$kind" = primary ] && continue
  if [ "$flag" = prunable ] || [ ! -d "$wt" ]; then
    echo "  skipped  $wt: folder missing"
    continue
  fi
  if [ "$wtb" = detached ]; then
    echo "  skipped  $wt: detached HEAD"
    continue
  fi
  if [ "$wtb" = main ]; then
    echo "  skipped  $wt: main branch"
    continue
  fi
  if ! git merge-base --is-ancestor "$wtb" "$base" 2>/dev/null; then
    echo "  skipped  $wt ($wtb): not merged into $base"
    continue
  fi
  if [ ! -f "$wt/Cargo.toml" ]; then
    echo "  skipped  $wt ($wtb): no Cargo.toml"
    continue
  fi
  if busy_worktree "$wt"; then
    echo "  skipped  $wt ($wtb): a process is running in it"
    continue
  fi

  before="$(size_kb "$wt/target")"
  if [ "$dry" = 1 ]; then
    echo "  would clean  $wt ($wtb): $(kb_text "$before") of target/"
    continue
  fi
  if ! cargo clean --manifest-path "$wt/Cargo.toml" >>"$log" 2>&1; then
    echo "  failed   $wt ($wtb): cargo clean failed, see $log"
    failed=1
    continue
  fi
  after="$(size_kb "$wt/target")"
  freed_kb=$((freed_kb + before - after))
  echo "  cleaned  $wt ($wtb): freed $(kb_text $((before - after)))"
done <<<"$worktrees"

if [ "$dry" = 1 ]; then
  echo "dry run: nothing was cleaned"
else
  echo "freed $(kb_text "$freed_kb") in total"
fi
exit "$failed"
