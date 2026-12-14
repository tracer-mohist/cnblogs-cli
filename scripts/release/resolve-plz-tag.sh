#!/usr/bin/env bash
# scripts/release/resolve-plz-tag.sh: Resolve the first tag from release-plz releases JSON.
# Usage: resolve-plz-tag.sh <releases-json>
# Args: <releases-json> — release-plz action `releases` output (JSON array)
# Exit: 0 ok; 1 missing/null tag or bad usage
# Machine stdout: tag=
set -euo pipefail

cd "$(cd "$(dirname "$0")/../.." && pwd)"

if [[ $# -ne 1 ]]; then
	printf '%s\n' "Usage: $0 <releases-json>" >&2
	exit 1
fi

releases="$1"
tag="$(printf '%s\n' "${releases}" | jq -r '.[0].tag')"
if [[ -z "${tag}" || "${tag}" == "null" ]]; then
	printf '%s\n' "release-plz reported releases_created but no tag in outputs" >&2
	exit 1
fi

printf 'tag=%s\n' "${tag}"
printf 'release:resolve-plz-tag OK tag=%s\n' "${tag}" >&2
