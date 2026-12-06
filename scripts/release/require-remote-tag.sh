#!/usr/bin/env bash
# Fail if the remote tag does not exist.
# Usage: require-remote-tag.sh <tag>
# Requires: gh, and GH_TOKEN or gh auth when talking to GitHub.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

require_cmd gh

if [[ $# -ne 1 ]]; then
  usage_error "Usage: $0 <tag>"
fi

TAG="$1"
REPO="${GITHUB_REPOSITORY:-}"
if [[ -z "${REPO}" ]]; then
  usage_error "GITHUB_REPOSITORY is not set"
fi

if ! gh api "repos/${REPO}/git/refs/tags/${TAG}" >/dev/null; then
  fail "Tag ${TAG} does not exist. Push the tag first, or re-run with create_tag enabled on the intended branch."
fi

printf 'release:require-remote-tag OK tag=%s\n' "${TAG}"
