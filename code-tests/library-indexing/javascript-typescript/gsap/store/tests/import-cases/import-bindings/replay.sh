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
# probe <case> <project module name, or -> <its source> <importers...>
probe() {
  echo "== case $1"
  mkdir -p "$work/$1/src/lib"
  cd "$work/$1"
  cp "$here/package.json" .
  base=$2 lib=$3
  shift 3
  # The relative importer follows the module name; npm importers never change.
  for file; do sed "s#\./lib/gsap\.js#./lib/$base.js#" "$here/src/$file" >"src/$file"; done
  [ "$base" = "-" ] || cp "$here/src/$lib" "src/lib/$base.js"
  "$cli" --root . init --no-obsidian | grep '^Reindex complete'
  call get_file_tree '{}'
  [ "$base" = "-" ] || call list_symbols "{\"path\":\"src/lib/$base.js\"}"
  for file; do
    case $file in
      named.js) call find_calls '{"function":"viaNamed"}' ;;
      aliased.js) call find_calls '{"function":"viaAliased"}' ;;
      rebound.js) call find_calls '{"function":"viaRebound"}' ;;
      relative.js) call find_calls '{"function":"viaRelativeNamed"}' ;;
      relative-aliased.js) call find_calls '{"function":"viaRelativeAliased"}' ;;
    esac
  done
  call find_callers '{"function":"from"}'
  for name in from gsap motion; do
    call find_symbol "{\"name\":\"$name\"}"
    call find_references "{\"symbol\":\"$name\"}"
  done
  for file; do call get_dependency_graph "{\"module\":\"src/$file\"}"; done
}
probe npm - - named.js aliased.js rebound.js
for base in gsap helpers; do
  probe "$base-export-gsap" "$base" lib/gsap.js named.js aliased.js rebound.js
  probe "$base-export-motion" "$base" variants/export-motion.js named.js aliased.js rebound.js
  probe "$base-relative" "$base" lib/gsap.js relative.js
  probe "$base-relative-aliased" "$base" lib/gsap.js relative-aliased.js
done
echo '== get_indexing_status {"dependency":"gsap"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"gsap"}' |
  grep -A1 '^Dependency `gsap`'
