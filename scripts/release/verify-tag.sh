#!/usr/bin/env bash
# Fail if the version tag does not match Cargo.toml, or CHANGELOG lacks that section.
# Usage: verify-tag.sh <tag>
# Accepts vMAJOR.MINOR.PATCH with optional pre-release suffix.
# Tag may also come from env TAG when no argument is given (CI).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root

if [[ $# -eq 1 ]]; then
  TAG="$1"
elif [[ $# -eq 0 && -n "${TAG:-}" ]]; then
  :
else
  usage_error "Usage: $0 <tag>  (or set TAG in the environment)"
fi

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

if [[ ! -f CHANGELOG.md ]]; then
  fail "CHANGELOG.md is missing"
fi

# Keep a Changelog section header for this version must exist before release/dry-run.
if ! grep -Eq "^## \[${VERSION}\]" CHANGELOG.md; then
  fail "CHANGELOG.md has no '## [${VERSION}]' section. Add it before releasing or dry-running this version."
fi

printf 'release:verify OK tag=%s version=%s changelog=ok\n' "${TAG}" "${VERSION}"
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    echo "tag=${TAG}"
    echo "version=${VERSION}"
  } >>"${GITHUB_OUTPUT}"
fi
