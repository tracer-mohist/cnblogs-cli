#!/usr/bin/env bash
# After checkout, assert the release tag points at HEAD.
# Usage: assert-tag-commit.sh [tag]
# Tag may be passed as $1 or via env TAG.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd git

if [[ $# -eq 1 ]]; then
  TAG="$1"
elif [[ $# -eq 0 && -n "${TAG:-}" ]]; then
  :
else
  usage_error "Usage: $0 <tag>  (or set TAG in the environment)"
fi

SHA="$(git rev-parse HEAD)"
printf 'sha=%s\n' "${SHA}"

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "sha=${SHA}" >>"${GITHUB_OUTPUT}"
fi

git fetch origin "refs/tags/${TAG}:refs/tags/${TAG}" 2>/dev/null || true
if git rev-parse -q --verify "refs/tags/${TAG}" >/dev/null; then
  TAG_SHA="$(git rev-parse "${TAG}^{commit}")"
  if [[ "${TAG_SHA}" != "${SHA}" ]]; then
    fail "Tag ${TAG} points at ${TAG_SHA}, which differs from the checked-out commit ${SHA}."
  fi
  printf 'release:assert-tag-commit OK tag=%s sha=%s\n' "${TAG}" "${SHA}"
else
  fail "Tag ${TAG} was not found after checkout."
fi
