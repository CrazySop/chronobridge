#!/usr/bin/env bash
set -euo pipefail
# Enforces directory-level isolation between Devin Workers in CI & VM sandboxes
# so Worker 2 (Rust porter) cannot inspect or weaken Worker 1's differential oracle.

ROLE="${1:-}"
CHANGED_FILES="$(git diff --name-only HEAD)"

case "$ROLE" in
  oracle-worker)
    if echo "$CHANGED_FILES" | grep -qvE '^(fuzz-oracle/|legacy-cpp/)'; then
      echo "ERROR: oracle-worker touched files outside fuzz-oracle/ or legacy-cpp/" >&2
      exit 1
    fi
    ;;
  rust-porter)
    if echo "$CHANGED_FILES" | grep -qE '^(fuzz-oracle/|legacy-cpp/|\.github/)'; then
      echo "ERROR: rust-porter attempted to modify fuzz-oracle/, legacy-cpp/, or CI gates!" >&2
      exit 1
    fi
    ;;
  abi-client-worker)
    if echo "$CHANGED_FILES" | grep -qvE '^(clients/|crates/ffi-bridge/include/)'; then
      echo "ERROR: abi-client-worker touched files outside clients/ or ffi headers" >&2
      exit 1
    fi
    ;;
  *)
    echo "Usage: $0 {oracle-worker|rust-porter|abi-client-worker}" >&2
    exit 2
    ;;
esac
