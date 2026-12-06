#!/usr/bin/env bash
# Normalize a release tag string to vMAJOR.MINOR.PATCH[suffix].
# Usage: normalize-tag.sh <tag>
# Prints tag and version lines; also writes GITHUB_OUTPUT when set.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

if [[ $# -ne 1 ]]; then
  usage_error "Usage: $0 <tag>"
fi

TAG="$(printf '%s' "$1" | tr -d '[:space:]')"
case "${TAG}" in
  v*) ;;
  *) TAG="v${TAG}" ;;
esac

if ! printf '%s' "${TAG}" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$'; then
  fail "Invalid tag '${TAG}'. Expected vMAJOR.MINOR.PATCH (optional pre-release suffix)."
fi

VERSION="${TAG#v}"
printf 'tag=%s\n' "${TAG}"
printf 'version=%s\n' "${VERSION}"

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    echo "tag=${TAG}"
    echo "version=${VERSION}"
  } >>"${GITHUB_OUTPUT}"
fi
