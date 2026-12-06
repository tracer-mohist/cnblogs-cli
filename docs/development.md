# Development

This repository uses [mise](https://mise.jdx.dev) as the only tool and task entry. Rust’s version comes from `rust-toolchain.toml`. Other tools are pinned in `mise.toml` and locked in `mise.lock`.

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

## Tasks

List tasks:

```sh
mise tasks
```

Run the full project gate (same entry as continuous integration):

```sh
mise run check
```

Leaf checks:

- `check:fmt` — Fail if rustfmt is needed
- `check:clippy` — Fail on clippy errors
- `check:test` — Fail if tests fail
- `check:build` — Fail if the development binary does not build
- `check:task-run-once` — Fail if a task `run` is multi-step
- `check:scripts` — Fail if shellcheck fails
- `check:workflows` — Fail if actionlint fails

Release tasks (scripts under `scripts/release/`):

- `release:verify` — Fail if the version tag does not match `Cargo.toml`
- `release:assert-tag-commit` — Fail if the release tag and checked-out commit do not align
- `release:dry-run` — Host-only build and zip; no tag; no publish

Pass arguments after `--`:

```sh
mise run release:verify -- v0.3.0
```

Scripts also run without mise when required tools are on `PATH`:

```sh
bash scripts/release/verify-tag.sh v0.3.0
bash scripts/check/scripts.sh
```

## Continuous integration

Workflow [`.github/workflows/ci.yml`](../.github/workflows/ci.yml):

- Runs on push and pull request to `main`, and on manual dispatch
- Pull requests also run commit message lint
- The `check` job runs `mise run check`

## Release and dry-run

Workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml):

- Publishes on `v*` tags, or on manual dispatch without `dry_run`
- Manual inputs: `tag`, `create_tag`, `dry_run`
- Pull requests that touch the release workflow, release scripts, `Cargo.toml`, or `rust-toolchain.toml` run a forced dry-run of the same matrix (artifacts only; no tag; no GitHub Release)
- Dry-run jobs (`prepare`, matrix build) use `contents: read` only. `contents: write` is limited to `create-release` and the publish matrix that uploads Release assets
- Dry-run concurrency cancels older in-progress dry-runs on the same group; publish runs do not cancel each other
- Cross builds, packaging, and GitHub Release asset upload use [`taiki-e/upload-rust-binary-action`](https://github.com/taiki-e/upload-rust-binary-action) with [`taiki-e/setup-cross-toolchain-action`](https://github.com/taiki-e/setup-cross-toolchain-action) on Linux runners
- The repository keeps only project-specific gates (tag shape, `Cargo.toml` match, tag/commit alignment) under `scripts/release/`
- When publishing, a GitHub Release is created first; matrix jobs then upload zip assets named `cnb-<version>-<target>.zip`

### Manual dispatch: which commit is built

- **Existing tag, not dry-run:** select any branch, set `tag` to that tag, leave `create_tag` off. The workflow checks out the tag commit. Do not use a branch tip to build a tag that points elsewhere.
- **Create tag on publish:** select the branch whose tip you want released, set `tag` and `create_tag` true. The workflow builds that branch tip and creates the tag when publishing.
- **Dry-run:** select the branch to build, set `tag` to the version under test (must match `Cargo.toml` on that commit), set `dry_run` true. Archives are uploaded as workflow artifacts. No tag is created. No GitHub Release is published.

Bump the version in `Cargo.toml` before tagging. Continuous integration does not rewrite the package version.

Local dry-run for the host platform (no cross-compile, no publish):

```sh
mise run release:dry-run
```

Archive name stays `cnb-<version>-<target>.zip`.

Release jobs do not restore tool or Cargo caches.

### Matrix dry-run proof

No-publish matrix dry-run on pull request [#2](https://github.com/tracer-mohist/cnblogs-cli/pull/2):

- First proof (pre permission split): commit `99675da`, [actions/runs/47660673337](https://github.com/tracer-mohist/cnblogs-cli/actions/runs/47660673337)
- Read-only token proof: commit `6c3e721`, [actions/runs/47661648552](https://github.com/tracer-mohist/cnblogs-cli/actions/runs/47661648552)
  - `prepare` and matrix jobs logged `Contents: read`
  - `create-release` and the publish matrix were skipped
  - Artifacts retained for every matrix target:
    - `cnb-0.3.0-aarch64-apple-darwin`
    - `cnb-0.3.0-x86_64-apple-darwin`
    - `cnb-0.3.0-x86_64-unknown-linux-gnu`
    - `cnb-0.3.0-x86_64-unknown-linux-musl`
    - `cnb-0.3.0-x86_64-pc-windows-msvc`
