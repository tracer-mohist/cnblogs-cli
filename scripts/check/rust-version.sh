#!/usr/bin/env bash
# Fail if Cargo.toml rust-version major.minor != rust-toolchain.toml channel major.minor.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd awk sed

channel="$(
  awk -F'"' '/^channel[[:space:]]*=/ { print $2; exit }' rust-toolchain.toml
)"
if [[ -z "${channel}" ]]; then
  usage_error "Could not read channel from rust-toolchain.toml"
fi

rust_version="$(
  awk -F'"' '/^rust-version[[:space:]]*=/ { print $2; exit }' Cargo.toml
)"
if [[ -z "${rust_version}" ]]; then
  usage_error "Could not read rust-version from Cargo.toml"
fi

channel_mm="$(printf '%s\n' "${channel}" | sed -E 's/^([0-9]+\.[0-9]+)(\..*)?$/\1/')"
version_mm="$(printf '%s\n' "${rust_version}" | sed -E 's/^([0-9]+\.[0-9]+)(\..*)?$/\1/')"

if [[ "${channel_mm}" != "${version_mm}" ]]; then
  usage_error "rust-version (${rust_version}) major.minor must equal rust-toolchain channel (${channel})"
fi

printf 'check:rust-version OK (%s matches channel %s)\n' "${rust_version}" "${channel}"
