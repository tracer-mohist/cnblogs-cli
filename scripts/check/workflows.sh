#!/usr/bin/env bash
# Run workflow static checks: actionlint then zizmor.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd actionlint zizmor

actionlint
zizmor .

printf 'check:workflows OK\n'
