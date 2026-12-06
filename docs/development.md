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
- The only required project check on PRs and branch pushes is the `check` job (`mise run check`)
- `mise-action` and `Swatinem/rust-cache` restore on every run; they **save only on `main`**
- Third-party Actions are pinned to full commit SHAs

Workflow [`.github/workflows/cache-cleanup.yml`](../.github/workflows/cache-cleanup.yml) runs when a pull request is closed and deletes caches scoped to `refs/pull/<n>/merge` only (never `main`).

## Release

Workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml) is **tag-driven only**:

- `push` of a `v*` tag, or `workflow_call` with an existing `tag` input (for a future release-plz caller after it has created the tag)
- No `pull_request`, branch `push`, or `workflow_dispatch` triggers; PRs never run the five-platform matrix
- All five targets build with the default `[profile.release]` first; a GitHub Release is created only after every target succeeds, then zip assets are uploaded
- Cross builds use [`taiki-e/upload-rust-binary-action`](https://github.com/taiki-e/upload-rust-binary-action) with [`taiki-e/setup-cross-toolchain-action`](https://github.com/taiki-e/setup-cross-toolchain-action) on Linux runners
- Release notes come from the matching section of [`CHANGELOG.md`](../CHANGELOG.md) via [`taiki-e/create-gh-release-action`](https://github.com/taiki-e/create-gh-release-action)
- `release:verify` requires the tag to match `Cargo.toml` and a `## [version]` section in CHANGELOG
- Archive name stays `cnb-<version>-<target>.zip`
- Release jobs do not use rust-cache

Bump the version in `Cargo.toml` and add the CHANGELOG section before tagging. Continuous integration does not rewrite the package version.

Local host-only packaging (no cross-compile, no publish):

```sh
mise run release:dry-run
```

## Versioning

See [CONTRIBUTING.md](../CONTRIBUTING.md#public-interface-and-semver) for the public interface and `0.y.z` bump rules.
