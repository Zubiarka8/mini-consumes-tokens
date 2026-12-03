#!/usr/bin/env bash
set -euo pipefail

. ./lib.sh

TMP_DIR=$(mktemp -d)
trap cleanup EXIT
trap 'on_signal' INT

version="$(current_version)"
log "building $version"
