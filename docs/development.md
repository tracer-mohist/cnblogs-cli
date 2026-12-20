# Development

This repository uses [mise](https://mise.jdx.dev) as the only tool and task entry. Rust’s version comes from `rust-toolchain.toml`. Other tools are pinned in `mise.toml` and locked in `mise.lock`. Formatting follows rustfmt defaults (no `rustfmt.toml`).

## Enter the environment

```sh
curl https://mise.run | sh
cd /path/to/cnblogs-cli
mise install --locked
```

Optional shell activation:

```sh
eval "$(mise activate bash)"
```

Without activation, prefix commands with `mise exec --` or use `mise run`.

Confirm the toolchain:

```sh
mise exec -- rustc --version
# must match rust-toolchain.toml (currently 1.100.1)
```

## Rust version policy

This project tracks the latest stable Rust. There is no long-term support
channel. `rust-toolchain.toml` pins the exact toolchain used locally and in CI;
`Cargo.toml` `rust-version` holds the same major.minor. Bump both together in a
small PR about every six weeks when a new stable lands. Dependabot’s
`rust-toolchain` ecosystem opens that bump; `check:rust-version` fails if the
two files drift.

## Tasks

List tasks and their descriptions:

```sh
mise tasks
```

Run the full project gate (same entry as continuous integration):

```sh
mise run check
```

Apply formatting (Rust and shell):

```sh
mise run fmt
```

Convention: each mise task `run` is a single command (no shell chaining). Compose
work with `depends`, not multi-step `run` strings. Prefer putting real logic in
`scripts/` only when a tool needs project-specific checks; otherwise call the
tool directly from `mise.toml`.

## Scripts

Layout:

```text
scripts/
├── check/
│   └── rust-version.sh
└── release/
    ├── changelog-notes.sh
    ├── resolve-plz-tag.sh
    ├── resolve-tag.sh
    └── verify.sh
```

Conventions (every script under `scripts/`):

- Bash only: `#!/usr/bin/env bash`, executable bit (`100755`). Avoid bash 4-only
  features (`mapfile`, associative arrays, `${v,,}`) so macOS `/bin/bash` works.
- Header comment: shebang, one-line `# scripts/<area>/<name>.sh: purpose`, usage,
  arguments, exit codes. That header is the script’s only documentation.
- `set -euo pipefail`; `cd` to the repo root yourself; **do not `source` other
  files**; no hidden globals. Inputs are positional arguments only.
- Human messages on stderr; machine-readable results on stdout as `key=value`
  lines.
- Exit codes for **scripts**: `0` success, `1` failure (including usage errors).
  Errors say what is wrong and how to fix it. The **`cnblogs` binary** uses the
  typed exit-code table in [architecture.md](architecture.md) (not this `0`/`1`
  script convention).
- Idempotent and read-only: no workspace edits, no network, no `sudo`, no secrets.
- Aim for about 60 lines or fewer.

Release helpers used by `release.yml` (tag resolution, CHANGELOG notes, verify):

```sh
bash scripts/release/verify.sh vX.Y.Z
# or: mise run release:verify -- vX.Y.Z

bash scripts/release/resolve-tag.sh workflow_dispatch vX.Y.Z refs/heads/main main ''
# or: mise run release:resolve-tag -- workflow_dispatch vX.Y.Z refs/heads/main main ''

bash scripts/release/resolve-plz-tag.sh '[{"tag":"vX.Y.Z"}]'
# or: mise run release:resolve-plz-tag -- '[{"tag":"vX.Y.Z"}]'

bash scripts/release/changelog-notes.sh X.Y.Z
# or: mise run release:changelog-notes -- X.Y.Z
```

## Continuous integration

Only three workflow files live under `.github/workflows/`: `ci.yml`,
`cache-cleanup.yml`, and `release.yml`.

Workflow [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) has two jobs:

- **`check`** — push to `main`, PRs targeting `main` (not on title-only
  `edited`), and `workflow_dispatch`. Runs `mise run check` with mise + Rust
  cache (save only on `main`). Job-level concurrency `ci-${{ github.ref }}`
  with `cancel-in-progress: true` applies **only** to this job.
- **`pr-title`** — Conventional Commit title check on
  `opened` / `reopened` / `edited` / `synchronize` for any base branch (no
  `branches: [main]` shrink). Permissions: `pull-requests: read` only; no
  checkout. Title edits do not re-run `check`.

Workflow [`.github/workflows/cache-cleanup.yml`](../.github/workflows/cache-cleanup.yml)
runs when a pull request is closed and deletes caches scoped to
`refs/pull/<n>/merge` only (never `main`). It paginates the Actions cache API,
fails on list errors, tolerates only “already gone” deletes, and is isolated
from `ci.yml` cancel-in-progress. Permissions: `actions: write` only.

## Release

Versioning and publishing share one workflow
([`.github/workflows/release.yml`](../.github/workflows/release.yml)).
Tags created with `GITHUB_TOKEN` do **not** start a second workflow
([`GITHUB_TOKEN` trigger rules](https://docs.github.com/en/actions/concepts/security/github_token#when-github_token-triggers-workflow-runs)),
so the same run continues from the tag job into the publish DAG through
[job outputs and `needs`](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/use-jobs#defining-prerequisite-jobs).
Each job has its own least-privilege
[`permissions`](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#jobsjob_idpermissions);
the workflow-level default is `permissions: {}`. Publish continues in the
same workflow via job outputs and `needs` (no separate `workflow_call` entry).

```mermaid
flowchart TD
  mainPush["push to main"] --> plzPr["release-plz-pr"]
  mainPush --> plzRel["release-plz-release"]
  plzRel -->|"tag created"| prepare
  dispatch["workflow_dispatch(tag) or push v* tag"] --> prepare
  prepare --> build["build matrix (4 jobs, 5 target archives)"]
  build --> createRel["create-release"]
  createRel --> upload["upload-assets"]
```

1. Feature PRs squash into `main`; the squash commit message is the PR title
   (enforced by `ci.yml` / `pr-title`).
2. On push to `main`, `release-plz-pr` opens or updates a release PR that
   bumps `Cargo.toml` / `Cargo.lock` and prepends a Keep a Changelog section
   (git-cliff defaults). It runs **in parallel** with `release-plz-release`
   (no `needs` between them: the PR job only touches a release branch; tagging
   reads what is already on `main`).
3. Maintainers review that diff (version, changelog grouping, date) and merge.
4. On that merge, `release-plz-release` creates and pushes a `v*` tag
   (`git_only`, no crates.io publish, no GitHub Release from release-plz).
   Job concurrency `release-plz-release-${{ github.repository }}` with
   `cancel-in-progress: false` prevents overlapping tags from concurrent
   `main` pushes.
5. If a tag was created, the **same run** continues:
   `prepare` → `build` (four jobs → five target archives) → `create-release`
   → `upload-assets`. One `macos-latest` job builds both
   `aarch64-apple-darwin` and `x86_64-apple-darwin` sequentially so publish
   does not need two concurrent macOS runners. Linux and Windows stay
   one-target-per-job. `prepare` verifies tag / `Cargo.toml` / CHANGELOG
   (version dots escaped in the section regex). `create-release` drafts or
   reuses the GitHub Release only after every build job succeeds.
   `upload-assets` downloads all zips, uploads with
   `gh release upload --repo … --clobber`, then undrafts. Neither step
   deletes an existing release or tag.

`workflow_dispatch` (input: an existing `v*` tag) and a human `git push` of a
`v*` tag skip the release-plz jobs and enter the same publish DAG. Downstream
jobs use `if: ${{ !cancelled() && needs.*.result == 'success' }}` so a skipped
`release-plz-release` ancestor does not skip them (GitHub's default
`success()` gate would).

`prepare` sparse-checks out `scripts/release` from the workflow revision before
`Resolve tag`, then checks out the resolved tag for `verify` (build still uses
that tag’s SHA). `create-release` reads `CHANGELOG.md` from the release commit
but copies `changelog-notes.sh` from the workflow revision so
`workflow_dispatch` can republish tags cut before that script existed (for
example `v2.0.0`).

Notes:

- The release-plz action `version` input is the **release-plz CLI** crate
  version on crates.io (currently pinned to `0.5.0`). It is unrelated to the
  action’s own tag (for example `v0.5.149`); bump them independently.
- Release PRs opened with `GITHUB_TOKEN` do **not** get Actions CI automatically
  (GitHub rule). Review the diff and/or run `mise run check` locally before
  merge; you may also dispatch `ci` manually on the branch.
- Release PRs should count from the latest `v*` tag. Confirm the new changelog
  section looks right; edit the release PR if needed before merging.
- Archive name stays `cnblogs-<version>-<target>.zip` for the five targets
  (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`,
  `x86_64-unknown-linux-musl`, `x86_64-pc-windows-msvc`). Release jobs do not
  use rust-cache.
- Do not push `v*` tags from agents except through the release-plz PR flow; a
  human `v*` push or `workflow_dispatch` still enters the publish path of
  `release.yml`.

## Versioning

See [CONTRIBUTING.md](../CONTRIBUTING.md#public-interface-and-semver) for the
public interface and SemVer bump rules.
