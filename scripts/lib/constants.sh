#!/usr/bin/env bash
# Mutable product and release constants. Change names here only.
# Variables are consumed by scripts that source this file.
# shellcheck disable=SC2034

# Binary and archive naming (keep stable this round).
BINARY_NAME="cnb"
ARCHIVE_PREFIX="cnb"

# Supported release target triples (must match release.yml matrix).
RELEASE_TARGETS=(
  "aarch64-apple-darwin"
  "x86_64-apple-darwin"
  "x86_64-unknown-linux-gnu"
  "x86_64-unknown-linux-musl"
  "x86_64-pc-windows-msvc"
)

# Distinct script exit codes.
EXIT_OK=0
EXIT_FAIL=1
EXIT_USAGE=2
