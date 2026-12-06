#!/usr/bin/env bash
# Fail if the version tag does not match Cargo.toml.
# Usage: verify-tag.sh <tag>
# Accepts vMAJOR.MINOR.PATCH with optional pre-release suffix.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root

if [[ $# -ne 1 ]]; then
  usage_error "Usage: $0 <tag>"
fi

TAG="$1"
TAG="$(printf '%s' "${TAG}" | tr -d '[:space:]')"
case "${TAG}" in
  v*) ;;
  *) TAG="v${TAG}" ;;
esac

if ! printf '%s' "${TAG}" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$'; then
  fail "Invalid tag '${TAG}'. Expected vMAJOR.MINOR.PATCH (optional pre-release suffix)."
fi

VERSION="${TAG#v}"
CARGO_VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)"
if [[ -z "${CARGO_VERSION}" ]]; then
  fail "Failed to read version from Cargo.toml"
fi

if [[ "${VERSION}" != "${CARGO_VERSION}" ]]; then
  fail "Tag ${TAG} does not match Cargo.toml version ${CARGO_VERSION}"
fi

printf 'release:verify OK tag=%s version=%s\n' "${TAG}" "${VERSION}"
# Structured output for CI consumers.
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    echo "tag=${TAG}"
    echo "version=${VERSION}"
  } >>"${GITHUB_OUTPUT}"
fi
