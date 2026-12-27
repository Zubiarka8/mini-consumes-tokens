#!/bin/sh
# Usage: replay.sh <path to mct-cli>
# Indexes a temporary copy of this fixture and prints the observed rows.
set -eu
cli=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$here/package.json" "$here/src" "$work"
cd "$work"
call() {
  echo "== $1 $2"
  "$cli" --root . call --tool "$1" --args "$2"
}
"$cli" --root . init --no-obsidian | grep '^Reindex complete'
for name in viaControl viaDefaultAlias viaNamespaceAlias viaSpecifierAlias \
  viaDynamic viaRequire viaImportEquals viaFunctionAlias viaUnbound \
  viaOtherModule viaProject; do
  call find_calls "{\"function\":\"$name\"}"
done
call find_callers '{"function":"map"}'
call find_references '{"symbol":"_"}'
call find_references '{"symbol":"U"}'
call find_symbol '{"name":"map"}'
for file in control.js default.js namespace.js required.cjs equals.cts helpers.js; do
  call get_dependency_graph "{\"module\":\"src/$file\"}"
done
echo '== get_indexing_status {"dependency":"underscore"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"underscore"}' |
  grep -A1 '^Dependency `underscore`'
