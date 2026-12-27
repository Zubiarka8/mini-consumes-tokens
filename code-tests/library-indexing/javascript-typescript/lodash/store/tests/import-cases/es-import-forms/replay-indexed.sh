#!/bin/sh
# Usage: replay-indexed.sh <path to mct-cli>
# Indexes two temporary copies of this fixture: as committed, where `src/vendor`
# is excluded by default, and with those three modules moved to `src/localcopy`,
# where they are indexed.
set -eu
cli=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
call() {
  echo "== $1 $2"
  "$cli" --root . call --tool "$1" --args "$2"
}
rows() {
  "$cli" --root . init --no-obsidian | grep '^Reindex complete'
  call get_file_tree '{}'
  call list_symbols '{"path":"src","limit":100}'
  call find_symbol '{"name":"map"}'
  for name in control viaNamespace viaDefault viaAlias viaDefaultAlias viaNamed \
    viaMethod viaChain viaShadow viaMixin viaProject viaSpelled viaLocal \
    viaLocalEs viaLocalOther; do
    call find_calls "{\"function\":\"$name\"}"
  done
  call find_callers '{"function":"map"}'
  call find_references '{"symbol":"_"}'
  for file in control default named namespace method local locales localother \
    project; do
    call get_dependency_graph "{\"module\":\"src/$file.js\"}"
  done
}
for case in excluded indexed; do
  mkdir "$work/$case"
  cp -R "$here/package.json" "$here/src" "$work/$case"
  cd "$work/$case"
  if [ "$case" = indexed ]; then
    mv src/vendor src/localcopy
    for file in local locales localother; do
      sed 's#\./vendor/#./localcopy/#' "src/$file.js" >"$work/edited.js"
      cp "$work/edited.js" "src/$file.js"
    done
  fi
  echo "#### $case"
  rows
done
