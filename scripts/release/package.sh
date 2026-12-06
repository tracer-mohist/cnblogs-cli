#!/usr/bin/env bash
# Create the named zip archive for one built binary.
# Usage: package.sh <target-triple> [version]
# Version defaults to Cargo.toml package version.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root

if [[ $# -lt 1 || $# -gt 2 ]]; then
  usage_error "Usage: $0 <target-triple> [version]"
fi

TARGET="$1"
if [[ $# -eq 2 ]]; then
  VERSION="$2"
else
  VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)"
  if [[ -z "${VERSION}" ]]; then
    fail "Failed to read version from Cargo.toml"
  fi
fi

BIN_PATH="target/${TARGET}/release/${BINARY_NAME}"
if [[ "${TARGET}" == *"-windows-"* ]]; then
  BIN_PATH="${BIN_PATH}.exe"
fi

if [[ ! -f "${BIN_PATH}" ]]; then
  fail "Binary not found: ${BIN_PATH} (build the target first)"
fi

OUT="${ARCHIVE_PREFIX}-${VERSION}-${TARGET}.zip"
rm -f "${OUT}"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*|Windows_NT)
    if command -v powershell.exe >/dev/null 2>&1; then
      powershell.exe -NoProfile -Command \
        "Compress-Archive -Path '${BIN_PATH}' -DestinationPath '${OUT}' -Force"
    elif command -v zip >/dev/null 2>&1; then
      zip -j "${OUT}" "${BIN_PATH}"
    else
      fail "Neither powershell.exe nor zip is available to create ${OUT}"
    fi
    ;;
  *)
    require_cmd zip
    zip -j "${OUT}" "${BIN_PATH}"
    ;;
esac

if [[ ! -f "${OUT}" ]]; then
  fail "Failed to create archive ${OUT}"
fi

printf 'release:package OK archive=%s\n' "${OUT}"
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "archive=${OUT}" >>"${GITHUB_OUTPUT}"
fi
