#!/usr/bin/env bash
# Fail if the remote tag does not exist.
# Usage: require-remote-tag.sh [tag]
# Tag may be passed as $1 or via env TAG.
# Requires: gh, and GH_TOKEN or gh auth when talking to GitHub.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

require_cmd gh

if [[ $# -eq 1 ]]; then
  TAG="$1"
elif [[ $# -eq 0 && -n "${TAG:-}" ]]; then
  :
else
  usage_error "Usage: $0 <tag>  (or set TAG in the environment)"
fi

REPO="${GITHUB_REPOSITORY:-}"
if [[ -z "${REPO}" ]]; then
  usage_error "GITHUB_REPOSITORY is not set"
fi

if ! gh api "repos/${REPO}/git/refs/tags/${TAG}" >/dev/null; then
  fail "Tag ${TAG} does not exist. Push the tag first, or re-run with create_tag enabled on the intended branch."
fi

printf 'release:require-remote-tag OK tag=%s\n' "${TAG}"
