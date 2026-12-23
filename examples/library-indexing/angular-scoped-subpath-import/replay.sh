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
  mkdir -p "$work/$1/src"
  cd "$work/$1"
  cp "$here/package.json" .
  shift
  for file; do cp "$here/src/$file" "src/$file"; done
  "$cli" --root . init --no-obsidian | grep '^Reindex complete'
  call get_file_tree '{}'
  call find_symbol '{"name":"toSignal"}'
  call find_calls '{"function":"viaScoped"}'
  call find_calls '{"function":"viaLocal"}'
  call find_callers '{"function":"toSignal"}'
  call find_references '{"symbol":"toSignal"}'
  for file; do
    case $file in
      rxjs-interop.js) ;;
      *) call get_dependency_graph "{\"module\":\"src/$file\"}" ;;
    esac
  done
}
probe isolated scoped.js
probe decoy scoped.js rxjs-interop.js
probe local local.js rxjs-interop.js
probe combined scoped.js local.js rxjs-interop.js
echo '== get_indexing_status {"dependency":"@angular/core"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"@angular/core"}' |
  grep -A1 '^Dependency `@angular/core`'
