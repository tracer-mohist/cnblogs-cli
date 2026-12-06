#!/usr/bin/env bash
# scripts/check/rust-version.sh: Fail if Cargo.toml rust-version and rust-toolchain.toml channel major.minor differ.
# Usage: rust-version.sh
# Args: none
# Exit: 0 match; 1 mismatch or unreadable fields
set -euo pipefail

cd "$(cd "$(dirname "$0")/../.." && pwd)"

channel="$(awk -F'"' '/^channel[[:space:]]*=/ { print $2; exit }' rust-toolchain.toml || true)"
if [[ -z "${channel}" ]]; then
	printf '%s\n' "Could not read channel from rust-toolchain.toml" >&2
	exit 1
fi

rust_version="$(awk -F'"' '/^rust-version[[:space:]]*=/ { print $2; exit }' Cargo.toml || true)"
if [[ -z "${rust_version}" ]]; then
	printf '%s\n' "Could not read rust-version from Cargo.toml" >&2
	exit 1
fi

channel_mm="$(printf '%s\n' "${channel}" | sed -E 's/^([0-9]+\.[0-9]+)(\..*)?$/\1/')"
version_mm="$(printf '%s\n' "${rust_version}" | sed -E 's/^([0-9]+\.[0-9]+)(\..*)?$/\1/')"

if [[ "${channel_mm}" != "${version_mm}" ]]; then
	printf '%s\n' \
		"rust-version (${rust_version}) major.minor must equal rust-toolchain channel (${channel}). Update both in the same change." >&2
	exit 1
fi

printf 'check:rust-version OK (%s matches channel %s)\n' "${rust_version}" "${channel}" >&2
