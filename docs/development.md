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
- `check:clippy` — Fail on clippy warnings (`-D warnings`)
- `check:test` — Fail if tests fail
- `check:build` — Fail if the development binary does not build
- `check:scripts` — Fail if shellcheck fails
- `check:workflows` — Fail if actionlint or zizmor fails
- `check:deny` — Fail if cargo-deny finds license, advisory, or ban issues
- `check:rust-version` — Fail if `rust-version` major.minor ≠ toolchain channel

Apply formatting:

```sh
mise run fmt
```

Release tasks (scripts under `scripts/release/`):

- `release:verify` — Fail if the version tag does not match `Cargo.toml` and CHANGELOG
- `release:assert-tag-commit` — Fail if the release tag and checked-out commit do not align
- `release:dry-run` — Host-only build and zip; no tag; no publish

Pass arguments after `--` when a script needs them locally:

```sh
mise run release:verify -- v0.3.0
```

Convention: each mise task `run` is a single command (no shell chaining). Compose work with `depends`, not multi-step `run` strings.

Scripts also run without mise when required tools are on `PATH`:

```sh
bash scripts/release/verify-tag.sh v0.3.0
bash scripts/check/scripts.sh
```

## Lint exceptions

Clippy and rustc lints live in `Cargo.toml` (`[lints.*]`). Test-only relaxations live in `clippy.toml` (`allow-*-in-tests`).

Do not use `#[allow(...)]`. The only exception channel is `#[expect(lint, reason = "...")]` with a concrete reason. When the lint stops firing, `unfulfilled_lint_expectations` fails the gate so stale exceptions are cleaned up.

## Continuous integration

Workflow [`.github/workflows/ci.yml`](../.github/workflows/ci.yml):

- Runs on push and pull request to `main`, and on manual dispatch
- The `check` job runs `mise run check`
- Third-party Actions are pinned to full commit SHAs

## Release and dry-run

Workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml):

- Publishes on `v*` tags, or on manual dispatch without `dry_run`
- Manual inputs: `tag`, `create_tag`, `dry_run`
- Pull requests that touch the release workflow, release scripts, `Cargo.toml`, `rust-toolchain.toml`, or `CHANGELOG.md` run a forced dry-run of the same matrix (artifacts only; no tag; no GitHub Release)
- Dry-run jobs (`prepare`, matrix build) use `contents: read` only. `contents: write` is limited to `create-release` and the publish matrix that uploads Release assets
- Dry-run concurrency cancels older in-progress dry-runs on the same group; publish runs do not cancel each other
- Cross builds and asset upload use [`taiki-e/upload-rust-binary-action`](https://github.com/taiki-e/upload-rust-binary-action) with [`taiki-e/setup-cross-toolchain-action`](https://github.com/taiki-e/setup-cross-toolchain-action) on Linux runners
- GitHub Release notes come from the matching section of [`CHANGELOG.md`](../CHANGELOG.md) via [`taiki-e/create-gh-release-action`](https://github.com/taiki-e/create-gh-release-action)
- Before the matrix starts, `release:verify` requires the tag to match `Cargo.toml` and a `## [version]` section in CHANGELOG
- Archive name stays `cnb-<version>-<target>.zip`

### Manual dispatch: which commit is built

- **Existing tag, not dry-run:** select any branch, set `tag` to that tag, leave `create_tag` off. The workflow checks out the tag commit. Do not use a branch tip to build a tag that points elsewhere.
- **Create tag on publish:** select the branch whose tip you want released, set `tag` and `create_tag` true. The workflow builds that branch tip and creates the tag when publishing.
- **Dry-run:** select the branch to build, set `tag` to the version under test (must match `Cargo.toml` and CHANGELOG on that commit), set `dry_run` true. Archives are uploaded as workflow artifacts. No tag is created. No GitHub Release is published.

Bump the version in `Cargo.toml` and add the CHANGELOG section before tagging. Continuous integration does not rewrite the package version.

Local dry-run for the host platform (no cross-compile, no publish):

```sh
mise run release:dry-run
```

Release jobs do not restore tool or Cargo caches.

## Versioning

See [CONTRIBUTING.md](../CONTRIBUTING.md#public-interface-and-semver) for the public interface and `0.y.z` bump rules.
