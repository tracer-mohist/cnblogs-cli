#!/usr/bin/env bash
# Build and package for the host platform without creating a tag or publishing.
# Usage: dry-run.sh [target-triple]
# Default target is the host triple from rustc.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd rustc

if [[ $# -gt 1 ]]; then
  usage_error "Usage: $0 [target-triple]"
fi

if [[ $# -eq 1 ]]; then
  TARGET="$1"
else
  TARGET="$(rustc -vV | sed -n 's/^host: //p')"
  if [[ -z "${TARGET}" ]]; then
    fail "Failed to detect host triple from rustc"
  fi
fi

VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)"
if [[ -z "${VERSION}" ]]; then
  fail "Failed to read version from Cargo.toml"
fi

TAG="v${VERSION}"
bash "${SCRIPT_DIR}/verify-tag.sh" "${TAG}"
bash "${SCRIPT_DIR}/prepare-target.sh" "${TARGET}"
bash "${SCRIPT_DIR}/build.sh" "${TARGET}"
bash "${SCRIPT_DIR}/package.sh" "${TARGET}" "${VERSION}"

printf 'release:dry-run OK tag=%s target=%s (no tag created, no publish)\n' "${TAG}" "${TARGET}"
