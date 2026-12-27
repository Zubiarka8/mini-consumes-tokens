#!/bin/sh
# Usage: replay-indexed.sh <path to mct-cli> [path to an installed node_modules]
# Indexes three temporary copies of this fixture:
#   excluded  as committed, where `src/vendor` is excluded by default
#   arrow     the helper moved, byte for byte, to the indexed `src/localcopy`
#   method    as `arrow`, with the helper's arrow property as a method shorthand
# With node_modules, each copy is also run; those lines go to stderr.
set -eu
cli=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
modules=${2:+$(cd "$2" && pwd)}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
call() {
  echo "== $1 $2"
  "$cli" --root . call --tool "$1" --args "$2"
}
for case in excluded arrow method; do
  mkdir "$work/$case"
  cp -R "$here/package.json" "$here/src" "$work/$case"
  cd "$work/$case"
  if [ "$case" != excluded ]; then
    mv src/vendor src/localcopy
    sed 's#\./vendor/#./localcopy/#' src/helpers.js >"$work/edited.js"
    cp "$work/edited.js" src/helpers.js
  fi
  if [ "$case" = method ]; then
    sed 's#map: (rows, f) => rows.map(f),#map(rows, f) { return rows.map(f); },#' \
      src/localcopy/helpers.js >"$work/edited.js"
    cp "$work/edited.js" src/localcopy/helpers.js
  fi
  echo "#### $case"
  "$cli" --root . init --no-obsidian | grep '^Reindex complete'
  call get_file_tree '{}'
  call list_symbols '{"path":"src","limit":100}'
  call find_symbol '{"name":"map"}'
  for name in viaControl viaDefaultAlias viaNamespaceAlias viaSpecifierAlias \
    viaDynamic viaRequire viaImportEquals viaFunctionAlias viaUnbound \
    viaOtherModule viaProject; do
    call find_calls "{\"function\":\"$name\"}"
  done
  call find_callers '{"function":"map"}'
  call find_references '{"symbol":"U"}'
  call get_dependency_graph '{"module":"src/helpers.js"}'
  if [ -n "$modules" ]; then
    cp "$here/run.mjs" .
    ln -s "$modules" node_modules
    node --experimental-transform-types run.mjs >"$work/run.txt"
    echo "$case: $(grep '^helpers.js' "$work/run.txt")" >&2
  fi
done >"$work/rows.txt"
# The last query ends with a blank line, which `git diff --check` rejects at EOF.
printf '%s\n' "$(cat "$work/rows.txt")"
