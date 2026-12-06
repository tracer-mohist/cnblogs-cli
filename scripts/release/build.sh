#!/usr/bin/env bash
# Build the release binary for one target triple.
# Usage: build.sh <target-triple>
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd cargo

if [[ $# -ne 1 ]]; then
  usage_error "Usage: $0 <target-triple>"
fi

TARGET="$1"
cargo build --release --target "${TARGET}" --bin "${BINARY_NAME}"
printf 'release:build OK target=%s binary=%s\n' "${TARGET}" "${BINARY_NAME}"
