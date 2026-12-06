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

### Package rename and `git_only`

With `git_only = true`, release-plz finds the latest tag matching
`git_tag_name` (`v{{ version }}`), checks out that commit in a temporary
worktree, and loads the package by the **current** `[package].name` (see
[config: `git_only`](https://release-plz.dev/docs/config) and
[`process_git_only_package`](https://github.com/release-plz/release-plz/blob/release-plz-v0.5.0/crates/release_plz_core/src/next_ver.rs)).
There is **no** documented package-level field for an old-name mapping;
`git_only_release_tag_name` was proposed in
[release-plz#2512](https://github.com/release-plz/release-plz/pull/2512) and
explicitly folded into `git_tag_name` instead of becoming a separate override.

After [#11](https://github.com/tracer-mohist/cnblogs-cli/pull/11) renamed
`cnblogs_lib` → `cnblogs`, tag `v0.3.0` still pointed at a tree whose
`Cargo.toml` name was `cnblogs_lib`. Every later `release-plz-pr` run failed
with `cannot find package "cnblogs" in workspace "/tmp/release-plz-cnblogs-*/worktree"`
(lookup in
[`cargo_utils::workspace_package`](https://github.com/release-plz/release-plz/blob/release-plz-v0.5.0/crates/cargo_utils/src/cargo.rs)),
so the release PR stayed stuck at `v0.3.1` and never picked up post-rename
breaking changes.

**Maintainer recovery (manual baseline tag — do not run from CI/agents):**

1. Use a commit where `[package].name` is already `cnblogs` and
   `version = "0.3.0"` matches the tag you will move. The rename squash is
   `8bd6612` (`refactor!: rename crate and binary to cnblogs`).
2. Force-move the existing baseline tag onto that commit (creates no new SemVer;
   avoids inventing `v0.3.1` while `Cargo.toml` is still `0.3.0`):

   ```bash
   git fetch origin
   git tag -f v0.3.0 8bd6612
   git push -f origin refs/tags/v0.3.0
   ```

3. **Consequence:** `push: tags: v*` starts `release.yml` again for `v0.3.0`.
   Cancel that workflow run if you do not want to rebuild/republish `0.3.0`
   assets. Do **not** create `v0.4.0` (or any newer `v*`) by hand — that would
   publish a release outside the release-plz PR flow.
4. After this docs/`release-plz.toml` fix is on `main` (or after a no-op push),
   `release-plz-pr` should update the open release PR from `0.3.1` to
   **`0.4.0`**: under `0.y.z` rules, commits after the rename include
   `feat!` / `refactor!` (and further `feat:` work), so the next bump is minor
   `0.3.0 → 0.4.0`. Leave the release PR for human review; do not close it from
   automation.

If you ever rename the Cargo package again, retag (or add) a `v*` baseline on a
commit that already uses the **new** name before expecting `release-plz` to
resume.

## Versioning

See [CONTRIBUTING.md](../CONTRIBUTING.md#public-interface-and-semver) for the
public interface and `0.y.z` bump rules.
