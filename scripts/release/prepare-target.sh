#!/usr/bin/env bash
# Install the requested Rust target and host packages for that target.
# Usage: prepare-target.sh <target-triple>
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd rustup

if [[ $# -ne 1 ]]; then
  usage_error "Usage: $0 <target-triple>"
fi

TARGET="$1"
known=0
for t in "${RELEASE_TARGETS[@]}"; do
  if [[ "${t}" == "${TARGET}" ]]; then
    known=1
    break
  fi
done
if [[ "${known}" -ne 1 ]]; then
  fail "Unsupported release target: ${TARGET}"
fi

if [[ "${TARGET}" == "x86_64-unknown-linux-musl" ]]; then
  if ! command -v musl-gcc >/dev/null 2>&1; then
    if command -v apt-get >/dev/null 2>&1; then
      if command -v sudo >/dev/null 2>&1; then
        sudo apt-get update -y
        sudo apt-get install -y musl-tools
      else
        apt-get update -y
        apt-get install -y musl-tools
      fi
    else
      fail "musl-tools required for ${TARGET}, and apt-get is not available"
    fi
  fi
fi

rustup target add "${TARGET}"
printf 'release:prepare OK target=%s\n' "${TARGET}"
