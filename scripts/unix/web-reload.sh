#!/usr/bin/env bash
# Puts the dashboard you are editing on localhost, and proves the page served
# is the current source. The dashboard's files are embedded in the mct-cli
# binary, so an edit only shows after three steps: rebuild the web-ui bundles
# (when their sources changed), rebuild mct-cli, restart the server. Skipping
# one shows the old screens; this script does all three, then compares every
# served file with its source and fails if any differs.
#
# Usage:
#   scripts/unix/web-reload.sh               # port 8787, this checkout's target/
#   scripts/unix/web-reload.sh --port N      # another port
#   scripts/unix/web-reload.sh --stop        # stop the server it started, and exit
#
# Builds with CARGO_TARGET_DIR=<checkout>/target (parallel sessions do not
# share a build) and RUSTUP_TOOLCHAIN=1.96.0 unless already set. Only this
# checkout's `mct-cli --root <checkout>` on the port is stopped; anything else
# there is an error. The server runs in the background with --idle-timeout 0; its
# output is in target/script-logs/web-reload-server.log.
#
# Exit status: 0 when the served page matches the source, 1 when a build
# failed, the server did not start or a served file is stale, 2 on usage errors.

source "$(dirname "$0")/lib.sh"

port=8787 stop_only=0
while [ $# -gt 0 ]; do
  case "$1" in
    --port) port="${2:?--port needs a number}"; shift 2 ;;
    --stop) stop_only=1; shift ;;
    -h | --help) sed -n '2,22p' "$SCRIPTS_DIR/$(basename "$0")" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown argument: $1 (see --help)" ;;
  esac
done

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.96.0}"
WEB="crates/mct-cli/src/web"
UI="crates/mct-cli/web-ui"
BUILD_LOG="$LOG_DIR/web-reload-build.log"
SERVER_LOG="$LOG_DIR/web-reload-server.log"
URL="http://localhost:$port"

# 1. Stop this project's mct-cli on the port, and nothing else.
stop_server() {
  local pids pid command
  pids="$(lsof -ti "tcp:$port" -sTCP:LISTEN 2>/dev/null || true)"
  for pid in $pids; do
    command="$(ps -o command= -p "$pid" 2>/dev/null || true)"
    case "$command" in
      *mct-cli\ --root\ "$ROOT"\ *) kill "$pid" ;;
      *) die "port $port is used by something other than this project's dashboard: $command" ;;
    esac
  done
  for _ in $(seq 1 50); do
    lsof -ti "tcp:$port" -sTCP:LISTEN >/dev/null 2>&1 || return 0
    sleep 0.1
  done
  die "the server on port $port did not stop"
}
stop_server
if [ "$stop_only" = 1 ]; then
  echo "stopped: $URL"
  exit 0
fi

new_log "$BUILD_LOG"

# 2. The React bundles, only when a web-ui source is newer than its bundle.
if [ -n "$(find "$UI/src" -newer "$WEB/review-dist/review.js" -type f 2>/dev/null | head -n1)" ] ||
  [ -n "$(find "$UI/src" -newer "$WEB/graph-dist/graph.js" -type f 2>/dev/null | head -n1)" ]; then
  echo "bundles: web-ui changed, rebuilding"
  [ -d "$UI/node_modules" ] || (cd "$UI" && npm ci --silent) >>"$BUILD_LOG" 2>&1
  if ! (cd "$UI" && npm run build) >>"$BUILD_LOG" 2>&1; then
    echo "bundles: FAILED, see $BUILD_LOG"
    exit 1
  fi
else
  echo "bundles: up to date"
fi

# 3. The binary that embeds them.
if ! cargo build -p mct-cli >>"$BUILD_LOG" 2>&1; then
  echo "mct-cli: build FAILED"
  grep -E '^error' "$BUILD_LOG" | cap 20 "$BUILD_LOG"
  exit 1
fi
echo "mct-cli: built ($CARGO_TARGET_DIR/debug/mct-cli)"

# 4. A fresh server. Its first analysis can take a while on a large project.
new_log "$SERVER_LOG"
nohup "$CARGO_TARGET_DIR/debug/mct-cli" --root "$ROOT" web --port "$port" --idle-timeout 0 \
  >>"$SERVER_LOG" 2>&1 &
server=$!
up=0
for _ in $(seq 1 300); do
  if ! kill -0 "$server" 2>/dev/null; then break; fi
  if [ "$(curl -s -o /dev/null -w '%{http_code}' "$URL/")" = 200 ]; then up=1; break; fi
  sleep 0.5
done
if [ "$up" = 0 ]; then
  echo "server: did not start, see $SERVER_LOG"
  tail -n 5 "$SERVER_LOG"
  exit 1
fi

# 5. Every served file must be byte-for-byte its source.
stale=0 checked=0
check() {
  local path="$1" source="$2"
  checked=$((checked + 1))
  if ! curl -sf "$URL/$path" | cmp -s - "$source"; then
    echo "stale: /$path differs from $source"
    stale=1
  fi
}
check "app.css" "$WEB/app/app.css"
for file in "$WEB"/app/*.js; do check "js/$(basename "$file")" "$file"; done
# The bundles, under the names assets.rs serves them by.
check "js/review.js" "$WEB/review-dist/review.js"
check "review.css" "$WEB/review-dist/review.css"
check "js/notes.js" "$WEB/notes-dist/notes.js"
check "js/graph-gl.js" "$WEB/graph-dist/graph.js"
if [ "$stale" = 1 ]; then
  echo "served page: STALE (the binary does not embed the current source)"
  exit 1
fi
echo "served page: matches the source ($checked files)"
echo "dashboard: $URL/  (pid $server; stop with scripts/unix/web-reload.sh --stop)"
echo "reload the browser tab: the server sends Cache-Control: no-store, a normal reload is enough"
