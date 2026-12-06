#!/usr/bin/env bash
# Fail if any mise task run is multi-step or uses shell chaining.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/common.sh
source "${SCRIPT_DIR}/../lib/common.sh"

cd_repo_root
require_cmd python3

MISE_TOML="$(repo_root)/mise.toml"
if [[ ! -f "${MISE_TOML}" ]]; then
  usage_error "mise.toml not found at ${MISE_TOML}"
fi

export MISE_TOML
python3 - <<'PY'
import os
import re
import sys

try:
    import tomllib
except ImportError:  # pragma: no cover
    import tomli as tomllib  # type: ignore

path = os.environ["MISE_TOML"]
with open(path, "rb") as f:
    data = tomllib.load(f)

tasks = data.get("tasks") or {}
# Chaining / multi-statement markers inside a single run string.
CHAIN = re.compile(r"(?:&&|\|\||;|\n|\r|`|\|)")

errors = []

def check_script(name: str, script: str) -> None:
    s = script.strip()
    if not s:
        errors.append(f"{name}: empty run")
        return
    if CHAIN.search(s):
        errors.append(f"{name}: run uses shell chaining or multiple statements: {script!r}")

for name, body in tasks.items():
    if not isinstance(body, dict):
        # Shorthand string task: treat as single run.
        if isinstance(body, str):
            check_script(name, body)
        continue

    run = body.get("run")
    depends = body.get("depends")

    if run is None:
        if depends:
            continue  # aggregator / depends-only task
        errors.append(f"{name}: task has neither run nor depends")
        continue

    if isinstance(run, str):
        check_script(name, run)
        continue

    if isinstance(run, list):
        if len(run) != 1:
            errors.append(f"{name}: run must be a single call, found {len(run)} steps")
            continue
        entry = run[0]
        if isinstance(entry, str):
            check_script(name, entry)
        elif isinstance(entry, dict):
            errors.append(
                f"{name}: run step must be one command string, not a task reference or group"
            )
        else:
            errors.append(f"{name}: unsupported run entry type {type(entry).__name__}")
        continue

    errors.append(f"{name}: unsupported run type {type(run).__name__}")

if errors:
    print("check:task-run-once failed:", file=sys.stderr)
    for err in errors:
        print(f"  - {err}", file=sys.stderr)
    sys.exit(1)

print("check:task-run-once OK")
PY
