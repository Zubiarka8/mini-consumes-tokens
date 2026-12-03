#!/usr/bin/env bash

log() {
  printf '%s\n' "$*" >&2
}

cleanup() {
  rm -rf "$TMP_DIR"
}

current_version() {
  git describe --tags 2>/dev/null || echo "0.0.0"
}

unused_helper() {
  echo "never called"
}

function also_unused {
  :
}

on_signal() {
  log "interrupted"
}
