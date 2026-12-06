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

Verify a tag after checking it out (used by `release.yml`):

```sh
bash scripts/release/verify.sh v0.3.0
# or: mise run release:verify -- v0.3.0
```

## Continuous integration

Workflow [`.github/workflows/ci.yml`](../.github/workflows/ci.yml):

- Runs on push and pull request to `main`, and on manual dispatch
- The only required project check on PRs and branch pushes is the `check` job
  (`mise run check`)
- `mise-action` and `Swatinem/rust-cache` restore on every run; they **save only
  on `main`**
- Third-party Actions are pinned to full commit SHAs

Workflow [`.github/workflows/cache-cleanup.yml`](../.github/workflows/cache-cleanup.yml)
runs when a pull request is closed and deletes caches scoped to
`refs/pull/<n>/merge` only (never `main`).

Workflow [`.github/workflows/pr-title.yml`](../.github/workflows/pr-title.yml)
checks that PR titles follow Conventional Commits (squash merge uses the title).

## Release

Versioning is driven by [release-plz](https://release-plz.dev) on pushes to
`main` (workflow [`.github/workflows/release-plz.yml`](../.github/workflows/release-plz.yml)):

1. Feature PRs squash into `main`; the squash commit message is the PR title.
2. `release-plz` opens or updates a release PR that bumps `Cargo.toml` /
   `Cargo.lock` and prepends a Keep a Changelog section (git-cliff defaults).
3. Maintainers review that diff (version, changelog grouping, date) and merge.
4. On that merge, the `release` job creates and pushes a `v*` tag (`git_only`,
   no crates.io publish, no GitHub Release from release-plz).
5. The same workflow then `workflow_call`s
   [`.github/workflows/release.yml`](../.github/workflows/release.yml) with that
   tag: five targets build first, then the GitHub Release is created and assets
   are uploaded.

Manual `git push` of an existing `v*` tag still triggers `release.yml` via
`push: tags: v*` (same publish path). There is no `workflow_dispatch` or PR
dry-run for releases.

Notes:

- In `release-plz.yml`, the action `version` input is the **release-plz CLI**
  crate version on crates.io (currently pinned to `0.5.0`). It is unrelated to
  the action’s own tag (for example `v0.5.149`); bump them independently.
- Release PRs opened with `GITHUB_TOKEN` do **not** get Actions CI automatically
  (GitHub rule). Review the diff and/or run `mise run check` locally before
  merge; you may also dispatch `ci` manually on the branch.
- First release PR after enabling release-plz: confirm it counts from `v0.3.0`
  (inherited tags exist) and that the new changelog section looks right; edit
  the release PR if needed before merging.
- Archive name stays `cnblogs-<version>-<target>.zip`. Release jobs do not use
  rust-cache.

## Versioning

See [CONTRIBUTING.md](../CONTRIBUTING.md#public-interface-and-semver) for the
public interface and `0.y.z` bump rules.
