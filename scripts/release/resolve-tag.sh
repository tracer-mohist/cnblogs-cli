#!/usr/bin/env bash
# scripts/release/resolve-tag.sh: Resolve the publish tag from event, ref, or release-plz.
# Usage: resolve-tag.sh <event_name> <input_tag> <ref> <ref_name> <plz_tag>
# Args: <event_name> — github.event_name (workflow_dispatch | push | …)
#       <input_tag> — workflow_dispatch inputs.tag (empty when unused)
#       <ref> — github.ref (e.g. refs/tags/v1.0.0 or refs/heads/main)
#       <ref_name> — github.ref_name
#       <plz_tag> — release-plz-release job output tag (empty when unused)
# Exit: 0 ok; 1 could not resolve or bad usage
# Machine stdout: tag=
set -euo pipefail

cd "$(cd "$(dirname "$0")/../.." && pwd)"

if [[ $# -ne 5 ]]; then
	printf '%s\n' "Usage: $0 <event_name> <input_tag> <ref> <ref_name> <plz_tag>" >&2
	exit 1
fi

event_name="$1"
input_tag="$2"
ref="$3"
ref_name="$4"
plz_tag="$5"

tag=""
if [[ "${event_name}" == "workflow_dispatch" ]]; then
	tag="${input_tag}"
elif [[ "${ref}" == refs/tags/v* ]]; then
	tag="${ref_name}"
else
	tag="${plz_tag}"
fi

if [[ -z "${tag}" ]]; then
	printf '%s\n' "Could not resolve a version tag to publish" >&2
	exit 1
fi

printf 'tag=%s\n' "${tag}"
printf 'release:resolve-tag OK tag=%s\n' "${tag}" >&2
