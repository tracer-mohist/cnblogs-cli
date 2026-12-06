#!/usr/bin/env bash
# Resolve release tag and dry-run flag from GitHub Actions event context.
# Env:
#   EVENT_NAME=push|workflow_dispatch|...
#   INPUT_TAG= (workflow_dispatch)
#   INPUT_DRY_RUN=true|false (workflow_dispatch)
#   GITHUB_REF_NAME= (tag push)
# Writes tag, version, and dry_run to GITHUB_OUTPUT when set; always prints them.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

EVENT_NAME="${EVENT_NAME:-}"
if [[ -z "${EVENT_NAME}" ]]; then
  usage_error "EVENT_NAME is not set"
fi

if [[ "${EVENT_NAME}" == "workflow_dispatch" ]]; then
  RAW_TAG="${INPUT_TAG:-}"
  DRY_RUN="${INPUT_DRY_RUN:-false}"
else
  RAW_TAG="${GITHUB_REF_NAME:-}"
  DRY_RUN="false"
fi

if [[ -z "${RAW_TAG}" ]]; then
  usage_error "No tag input available for event ${EVENT_NAME}"
fi

# Capture normalize-tag output without double-writing GITHUB_OUTPUT yet.
unset_github_output=0
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  SAVED_GITHUB_OUTPUT="${GITHUB_OUTPUT}"
  unset GITHUB_OUTPUT
  unset_github_output=1
fi

mapfile -t LINES < <(bash "${SCRIPT_DIR}/normalize-tag.sh" "${RAW_TAG}")
TAG=""
VERSION=""
for line in "${LINES[@]}"; do
  case "${line}" in
    tag=*) TAG="${line#tag=}" ;;
    version=*) VERSION="${line#version=}" ;;
  esac
done

if [[ "${unset_github_output}" -eq 1 ]]; then
  GITHUB_OUTPUT="${SAVED_GITHUB_OUTPUT}"
  export GITHUB_OUTPUT
fi

if [[ -z "${TAG}" || -z "${VERSION}" ]]; then
  fail "Failed to normalize tag from '${RAW_TAG}'"
fi

# Normalize boolean dry_run to true|false.
case "${DRY_RUN}" in
  true|True|TRUE|1) DRY_RUN="true" ;;
  *) DRY_RUN="false" ;;
esac

printf 'tag=%s\n' "${TAG}"
printf 'version=%s\n' "${VERSION}"
printf 'dry_run=%s\n' "${DRY_RUN}"

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    echo "tag=${TAG}"
    echo "version=${VERSION}"
    echo "dry_run=${DRY_RUN}"
  } >>"${GITHUB_OUTPUT}"
fi

printf 'release:resolve-inputs OK tag=%s version=%s dry_run=%s\n' "${TAG}" "${VERSION}" "${DRY_RUN}"
