#!/usr/bin/env bash
# Resolve release tag from GitHub Actions event context (tag push or workflow_call).
# Env:
#   EVENT_NAME=push|workflow_call|...
#   INPUT_TAG= (workflow_call input)
#   GITHUB_REF_NAME= (tag push)
# Writes tag and version to GITHUB_OUTPUT when set; always prints them.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

EVENT_NAME="${EVENT_NAME:-}"
if [[ -z "${EVENT_NAME}" ]]; then
  usage_error "EVENT_NAME is not set"
fi

RAW_TAG=""

case "${EVENT_NAME}" in
  workflow_call)
    RAW_TAG="${INPUT_TAG:-}"
    ;;
  push)
    RAW_TAG="${GITHUB_REF_NAME:-}"
    ;;
  *)
    usage_error "Unsupported event for release resolve-inputs: ${EVENT_NAME}"
    ;;
esac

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

printf 'tag=%s\n' "${TAG}"
printf 'version=%s\n' "${VERSION}"

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    echo "tag=${TAG}"
    echo "version=${VERSION}"
  } >>"${GITHUB_OUTPUT}"
fi

printf 'release:resolve-inputs OK tag=%s version=%s\n' "${TAG}" "${VERSION}"
