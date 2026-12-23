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
  call get_file_tree '{}'
  call find_symbol '{"name":"build"}'
  for file; do
    case $file in
      lib/*) ;;
      local.js)
        call find_calls '{"function":"viaLocalNamed"}'
        call find_calls '{"function":"viaLocalMember"}'
        ;;
      member.js) call find_calls '{"function":"viaMember"}' ;;
      named.js) call find_calls '{"function":"viaNamed"}' ;;
    esac
  done
  call find_callers '{"function":"build"}'
  call find_references '{"symbol":"build"}'
  call find_references '{"symbol":"Modernizr"}'
  for file; do
    case $file in
      lib/*) ;;
      *) call get_dependency_graph "{\"module\":\"src/$file\"}" ;;
    esac
  done
}
probe isolated member.js named.js
probe decoy member.js named.js lib/modernizr.js
probe local local.js lib/modernizr.js
probe combined member.js named.js local.js lib/modernizr.js
echo '== get_indexing_status {"dependency":"modernizr"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"modernizr"}' |
  grep -A1 '^Dependency `modernizr`'
