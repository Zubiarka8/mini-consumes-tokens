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
# $lib is copied to src/$dest; $names are the symbols queried.
lib=lib/modernizr.js
names=build
symbols=
dest=lib/modernizr.js
probe() {
  echo "== case $1"
  mkdir -p "$work/$1/src/lib"
  cd "$work/$1"
  cp "$here/package.json" .
  shift
  for file; do
    case $file in
      lib/*) cp "$here/src/$lib" "src/$dest" ;;
      *) cp "$here/src/$file" "src/$file" ;;
    esac
  done
  "$cli" --root . init --no-obsidian | grep '^Reindex complete'
  call get_file_tree '{}'
  [ -z "$symbols" ] || call list_symbols "{\"path\":\"src/$dest\"}"
  for name in $names; do call find_symbol "{\"name\":\"$name\"}"; done
  for file; do
    case $file in
      lib/*) ;;
      local.js)
        call find_calls '{"function":"viaLocalNamed"}'
        call find_calls '{"function":"viaLocalMember"}'
        ;;
      aliased.js) call find_calls '{"function":"viaAliased"}' ;;
      member.js) call find_calls '{"function":"viaMember"}' ;;
      named.js) call find_calls '{"function":"viaNamed"}' ;;
    esac
  done
  for name in $names; do
    call find_callers "{\"function\":\"$name\"}"
    call find_references "{\"symbol\":\"$name\"}"
  done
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
# Variants: the file name stays, the export or the npm binding changes.
symbols=yes
names='build assemble'
lib=variants/export-renamed.js
probe export-renamed member.js named.js lib/modernizr.js
names='build compile'
lib=lib/modernizr.js
probe import-aliased member.js aliased.js lib/modernizr.js
lib=variants/export-as-alias.js
probe export-as-alias member.js aliased.js lib/modernizr.js
# Basename controls: the same project files under a name no package has.
dest=lib/flags.js
names='build compile'
lib=lib/modernizr.js
probe other-basename member.js named.js aliased.js lib/modernizr.js
lib=variants/export-as-alias.js
probe other-basename-as-alias member.js aliased.js lib/modernizr.js
echo '== get_indexing_status {"dependency":"modernizr"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"modernizr"}' |
  grep -A1 '^Dependency `modernizr`'
