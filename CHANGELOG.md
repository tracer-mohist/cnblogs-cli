# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.1](https://github.com/tracer-mohist/cnblogs-cli/compare/v0.3.0...v0.3.1) - 2026-12-06

### Other

- redesign scripts and adopt release-plz ([#8](https://github.com/tracer-mohist/cnblogs-cli/pull/8))
- tag-only releases and main-only caches ([#7](https://github.com/tracer-mohist/cnblogs-cli/pull/7))
- replace GPL and unmaintained deps, rewrite Cargo.toml ([#6](https://github.com/tracer-mohist/cnblogs-cli/pull/6))
- reorganize third-party licenses ([#5](https://github.com/tracer-mohist/cnblogs-cli/pull/5))
- harden Actions, strict lint, and cargo-deny ([#4](https://github.com/tracer-mohist/cnblogs-cli/pull/4))
- add community facade and dual MIT layout ([#3](https://github.com/tracer-mohist/cnblogs-cli/pull/3))
- release via taiki-e upload action ([#2](https://github.com/tracer-mohist/cnblogs-cli/pull/2))
- unify local and Actions gates with mise ([#1](https://github.com/tracer-mohist/cnblogs-cli/pull/1))
- release only on v* tags or manual dispatch

### Added

- Repository community health files: Code of Conduct, Contributing, Changelog,
  and dual MIT license layout (project `LICENSE` plus unchanged upstream text
  under `LICENSES/`).
- Strict rustc/Clippy lint tables in `Cargo.toml`, test relaxations in
  `clippy.toml`, and `cargo deny` (`check:deny`) for licenses, advisories, and
  duplicate crates.
- Dependabot (monthly) for Cargo and GitHub Actions; zizmor in workflow checks.
- `LICENSES/AGENTS.md` describing how third-party license texts are stored.
- Dependabot `rust-toolchain` ecosystem and `check:rust-version` so
  `Cargo.toml` `rust-version` stays aligned with `rust-toolchain.toml`.
- release-plz on `main`: Conventional Commits drive the next SemVer and
  changelog section; merging the release PR tags `v*`, then the same workflow
  calls `release.yml` to build and publish GitHub Release assets.

### Changed

- Upstream cnblogs/cli MIT text moved to `LICENSES/cnblogs/cli/LICENSE`
  (byte-identical rename into the `<owner>/<repo>/LICENSE` layout).
- Tool and task entry unified on [mise](https://mise.jdx.dev); local and CI
  checks share `mise run check` (PR #1).
- Release builds use community Actions
  (`taiki-e/upload-rust-binary-action` and `setup-cross-toolchain-action`)
  instead of in-repo cross-compile and packaging scripts (PR #2).
- CI: `release.yml` runs only on `v*` tags (and `workflow_call` with an
  existing tag); PRs no longer run the five-platform matrix. rust-cache and
  mise caches save only on `main`; closed PRs delete their
  `refs/pull/<n>/merge` caches.
- `scripts/` rewritten to two focused scripts (`check/rust-version.sh`,
  `release/verify.sh`); obsolete release helpers and `scripts/lib` removed.
  Mise tasks call tools directly (`check:shellcheck`, `check:shfmt`,
  `check:actionlint`, `check:zizmor`, …).
- Formatting follows rustfmt defaults; unused `rust-fmt.toml` removed.
- GitHub Release notes come from the matching CHANGELOG section via
  `taiki-e/create-gh-release-action`; version verify also requires that section.
- Third-party Actions pinned to full commit SHAs; checkout without credentials;
  workflow expressions passed through environment variables.
- Removed the Node-based commitlint CI job and the Python runtime used only to
  parse `mise.toml`. Mise tasks stay single-call by convention.
- Replaced `lazy_static` with std `LazyLock` for the fixed regex helpers.
- Refreshed `Cargo.lock` (~180 crates), including clap 4.5→4.6, tokio, reqwest,
  and rand 0.10 (earlier lock refresh round).
- Replaced GPL `html2md` with Apache-2.0 `htmd` for HTML→Markdown (`post show`
  and related). Markdown formatting details can differ (list markers, fences).
- Replaced unmaintained `chrono` with `jiff`. Cnblogs timezone-less datetimes
  are interpreted as fixed `+08:00` (no IANA tzdb at runtime); relative
  “N分钟前” display kept.
- Removed `home` in favor of `std::env::home_dir`.
- Raised direct `anstream` to 1.0 (no duplicate with clap). Trimmed tokio /
  reqwest / regex features; rewritten `Cargo.toml` metadata and release
  profile (`lto = "fat"`, `strip = "symbols"`). `deny.toml` no longer needs a
  GPL exception or chrono advisory ignore.

### Fixed

- Clippy/`-D warnings` gate cleared for the current tree; lint exceptions use
  `#[expect(..., reason = "...")]` only.
- Ing pretty-format parsing failures propagate as `Result` instead of falling
  back with `unwrap_or`.


## [0.3.0] - 2026-02-05

### Notes

- Tag `v0.3.0` and earlier history inherit from upstream
  [cnblogs/cli](https://github.com/cnblogs/cli). This changelog tracks changes
  after the hard fork; it does not backfill upstream release notes.

[Unreleased]: https://github.com/tracer-mohist/cnblogs-cli/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/tracer-mohist/cnblogs-cli/releases/tag/v0.3.0
