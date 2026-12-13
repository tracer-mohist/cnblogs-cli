#!/usr/bin/env bash
# scripts/release/verify.sh: Check that a v* tag matches Cargo.toml version and CHANGELOG section.
# Usage: verify.sh <tag>
# Args: <tag> — required vMAJOR.MINOR.PATCH (optional pre-release); leading v required
# Exit: 0 ok; 1 invalid tag, version mismatch, or missing CHANGELOG section
# Machine stdout: tag= version= sha= (sha is HEAD; check out the tag first)
set -euo pipefail

cd "$(cd "$(dirname "$0")/../.." && pwd)"

if [[ $# -ne 1 ]]; then
	printf '%s\n' "Usage: $0 <tag>  (e.g. v0.3.0; the leading v is required)" >&2
	exit 1
fi

tag="$1"
if ! printf '%s' "${tag}" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$'; then
	printf '%s\n' "Invalid tag '${tag}'. Expected vMAJOR.MINOR.PATCH (optional pre-release). Do not omit the leading v." >&2
	exit 1
fi

version="${tag#v}"
cargo_version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)"
if [[ -z "${cargo_version}" ]]; then
	printf '%s\n' "Failed to read version from Cargo.toml" >&2
	exit 1
fi

if [[ "${version}" != "${cargo_version}" ]]; then
	printf '%s\n' "Tag ${tag} does not match Cargo.toml version ${cargo_version}. Bump or retag so they match." >&2
	exit 1
fi

if [[ ! -f CHANGELOG.md ]]; then
	printf '%s\n' "CHANGELOG.md is missing" >&2
	exit 1
fi

# Escape `.` (and other ERE metacharacters) so 1.0.0 does not match 1x0y0.
# sed pattern is single-quoted on purpose (literal class, not shell expand).
# shellcheck disable=SC2016
version_re="$(printf '%s' "${version}" | sed 's/[.[\*^$()+?{|]/\\&/g')"
if ! grep -Eq "^## \[${version_re}\]" CHANGELOG.md; then
	printf '%s\n' "CHANGELOG.md has no '## [${version}]' section. Add it before releasing this version." >&2
	exit 1
fi

sha="$(git rev-parse HEAD)"
printf 'tag=%s\n' "${tag}"
printf 'version=%s\n' "${version}"
printf 'sha=%s\n' "${sha}"
printf 'release:verify OK tag=%s version=%s sha=%s\n' "${tag}" "${version}" "${sha}" >&2
