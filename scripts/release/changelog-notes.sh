#!/usr/bin/env bash
# scripts/release/changelog-notes.sh: Extract one Keep a Changelog section body from CHANGELOG.md.
# Usage: changelog-notes.sh <version>
# Args: <version> — SemVer without leading v (matches ## [version] in CHANGELOG.md)
# Exit: 0 ok; 1 missing section, empty body, or bad usage
# Machine stdout: the section body (no heading line)
set -euo pipefail

cd "$(cd "$(dirname "$0")/../.." && pwd)"

if [[ $# -ne 1 ]]; then
	printf '%s\n' "Usage: $0 <version>  (e.g. 1.0.0; no leading v)" >&2
	exit 1
fi

version="$1"
if [[ -z "${version}" ]]; then
	printf '%s\n' "Version argument is empty" >&2
	exit 1
fi

if [[ ! -f CHANGELOG.md ]]; then
	printf '%s\n' "CHANGELOG.md is missing" >&2
	exit 1
fi

# Escape regex metacharacters in the SemVer so 1.0.0 does not match 1x0y0.
# sed pattern is single-quoted on purpose (literal class, not shell expand).
# shellcheck disable=SC2016
version_re="$(printf '%s' "${version}" | sed 's/[.[\*^$()+?{|]/\\&/g')"
notes="$(mktemp)"
trap 'rm -f "${notes}"' EXIT
# awk program is single-quoted on purpose so the shell does not expand it.
# shellcheck disable=SC2016
awk -v ver_re="${version_re}" '
	$0 ~ "^## \\[" ver_re "\\]" { p=1; next }
	p && /^## \[/ { exit }
	p && /^\[[Uu]nreleased\]:/ { exit }
	p && /^\[[0-9]/ { exit }
	p { print }
' CHANGELOG.md >"${notes}"

if [[ ! -s "${notes}" ]]; then
	printf '%s\n' "CHANGELOG.md has no extractable body for ${version}" >&2
	exit 1
fi

cat "${notes}"
printf 'release:changelog-notes OK version=%s\n' "${version}" >&2
