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
for name in control viaNamespace viaDefault viaAlias viaDefaultAlias viaNamed \
  viaMethod viaChain viaShadow viaMixin viaProject viaSpelled viaLocal \
  viaLocalEs viaLocalOther; do
  call find_calls "{\"function\":\"$name\"}"
done
call find_callers '{"function":"map"}'
call find_references '{"symbol":"_"}'
call find_symbol '{"name":"map"}'
for file in control default local localother project; do
  call get_dependency_graph "{\"module\":\"src/$file.js\"}"
done
echo '== get_indexing_status {"dependency":"lodash-es"} (dependency lines only)'
"$cli" --root . call --tool get_indexing_status --args '{"dependency":"lodash-es"}' |
  grep -A1 '^Dependency `lodash-es`'
