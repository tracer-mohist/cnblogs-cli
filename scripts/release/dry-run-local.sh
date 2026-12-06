#!/usr/bin/env bash
# Host-only release dry-run: build and zip for the current platform.
# Does not create a tag, does not publish, and does not cross-compile.
# Usage: dry-run-local.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd cargo rustc zip

VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)"
if [[ -z "${VERSION}" ]]; then
  fail "Failed to read version from Cargo.toml"
fi

TAG="v${VERSION}"
bash "${SCRIPT_DIR}/verify-tag.sh" "${TAG}"

TARGET="$(rustc -vV | sed -n 's/^host: //p')"
if [[ -z "${TARGET}" ]]; then
  fail "Failed to detect host triple from rustc"
fi

cargo build --release --locked --bin "${BINARY_NAME}"

BIN_PATH="target/release/${BINARY_NAME}"
if [[ "${TARGET}" == *"-windows-"* || -f "${BIN_PATH}.exe" ]]; then
  if [[ -f "${BIN_PATH}.exe" ]]; then
    BIN_PATH="${BIN_PATH}.exe"
  fi
fi

if [[ ! -f "${BIN_PATH}" ]]; then
  fail "Binary not found: ${BIN_PATH}"
fi

OUT="${ARCHIVE_PREFIX}-${VERSION}-${TARGET}.zip"
rm -f "${OUT}"
zip -j "${OUT}" "${BIN_PATH}"

printf 'release:dry-run-local OK archive=%s (no tag created, no publish)\n' "${OUT}"
