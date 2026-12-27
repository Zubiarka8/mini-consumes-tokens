#!/bin/sh
# Usage: replay.sh <path to mct-cli>
# Indexes each case in its own temporary directory and prints the observed rows.
set -eu
cli=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
call() {
  echo "-- $1 $2"
  "$cli" --root . call --tool "$1" --args "$2"
}
# probe <case> <src files...>
probe() {
  echo "== case $1"
  mkdir -p "$work/$1/src/lib"
  cd "$work/$1"
  cp "$here/package.json" .
  shift
  for file; do cp "$here/src/$file" "src/$file"; done
  "$cli" --root . init --no-obsidian | grep '^Reindex complete'
  for name in viaRelative viaPlain viaControl; do
    call find_calls "{\"function\":\"$name\"}"
  done
  call find_callers '{"function":"from"}'
  call find_references '{"symbol":"from"}'
  call find_references '{"symbol":"gsap"}'
  call find_symbol '{"name":"from"}'
  for file; do
    case $file in
      lib/*) ;;
      *) call get_dependency_graph "{\"module\":\"src/$file\"}" ;;
    esac
  done
}
probe relative relative.js lib/gsap.js
probe plain plain.js lib/helpers.js
probe npm control.js
probe combined relative.js plain.js control.js lib/gsap.js lib/helpers.js
echo '== get_indexing_status {"dependency":"gsap"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"gsap"}' |
  grep -A1 '^Dependency `gsap`'
