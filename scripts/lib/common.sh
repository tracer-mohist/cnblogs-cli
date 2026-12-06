#!/usr/bin/env bash
# Shared helpers for project scripts.
# Exit codes: 0 success, 1 check or build failure, 2 usage error.

set -euo pipefail

SCRIPT_LIB_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/constants.sh
source "${SCRIPT_LIB_DIR}/constants.sh"

repo_root() {
  local dir
  dir="$(cd "${SCRIPT_LIB_DIR}/../.." && pwd)"
  printf '%s\n' "${dir}"
}

die() {
  local code="${1:-1}"
  shift || true
  printf '%s\n' "$*" >&2
  exit "${code}"
}

usage_error() {
  die 2 "$@"
}

fail() {
  die 1 "$@"
}

require_cmd() {
  local cmd
  for cmd in "$@"; do
    if ! command -v "${cmd}" >/dev/null 2>&1; then
      usage_error "Required command not found on PATH: ${cmd}"
    fi
  done
}

cd_repo_root() {
  cd "$(repo_root)"
}
