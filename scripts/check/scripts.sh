#!/usr/bin/env bash
# Fail if shell scripts under scripts/ do not pass shellcheck.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd shellcheck find

mapfile -t files < <(find scripts -type f \( -name '*.sh' -o -name '*.bash' \) | sort)
if [[ ${#files[@]} -eq 0 ]]; then
  usage_error "No shell scripts found under scripts/"
fi

shellcheck -x "${files[@]}"
printf 'check:scripts OK (%d files)\n' "${#files[@]}"
