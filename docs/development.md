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

Release tasks (scripts under `scripts/release/`):

- `release:verify` — Fail if the version tag does not match `Cargo.toml`
- `release:prepare` — Install a Rust target (and musl tools when needed)
- `release:build` — Release-build one target
- `release:package` — Zip the binary with current naming
- `release:dry-run` — Host verify through package; no tag; no publish

Pass arguments after `--`:

```sh
mise run release:verify -- v0.3.0
mise run release:prepare -- x86_64-unknown-linux-gnu
mise run release:build -- x86_64-unknown-linux-gnu
mise run release:package -- x86_64-unknown-linux-gnu 0.3.0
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

- Publishes on `v*` tags, or on manual dispatch
- Manual inputs: `tag`, `create_tag`, `dry_run`

### Manual dispatch: which commit is built

- **Existing tag, not dry-run:** select any branch, set `tag` to that tag, leave `create_tag` off. The workflow checks out the tag commit. Do not use a branch tip to build a tag that points elsewhere.
- **Create tag on publish:** select the branch whose tip you want released, set `tag` and `create_tag` true. The workflow builds that branch tip and creates the tag when publishing.
- **Dry-run:** select the branch to build, set `tag` to the version under test (must match `Cargo.toml` on that commit), set `dry_run` true. Archives are uploaded as artifacts. No tag is created. No GitHub Release is published.

Local dry-run for the host platform:

```sh
mise run release:dry-run
```

Archive name stays `cnb-<version>-<target>.zip`.

Release jobs do not restore tool or Cargo caches.
