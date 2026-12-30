# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.2.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v4.1.0...v4.2.0) - 2026-12-30

### Added

- submit published posts to homepage candidates ([#83](https://github.com/tracer-mohist/cnblogs-cli/pull/83)) ([#84](https://github.com/tracer-mohist/cnblogs-cli/pull/84))

## [4.1.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v4.0.0...v4.1.0) - 2026-12-14

### Added

- set category parent via --parent-id on create/update ([#65](https://github.com/tracer-mohist/cnblogs-cli/pull/65)) ([#77](https://github.com/tracer-mohist/cnblogs-cli/pull/77))

### Fixed

- category delete uses DELETE /category/blog/1/{id} ([#78](https://github.com/tracer-mohist/cnblogs-cli/pull/78)) ([#80](https://github.com/tracer-mohist/cnblogs-cli/pull/80))

## [4.0.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v3.0.0...v4.0.0) - 2026-12-14

### Added

- [**breaking**] preview category delete posts and require --force ([#64](https://github.com/tracer-mohist/cnblogs-cli/pull/64)) ([#75](https://github.com/tracer-mohist/cnblogs-cli/pull/75))
- always emit category parent_id and show hierarchy ([#65](https://github.com/tracer-mohist/cnblogs-cli/pull/65)) ([#74](https://github.com/tracer-mohist/cnblogs-cli/pull/74))
- post list --with-taxonomies for category ids and tags ([#59](https://github.com/tracer-mohist/cnblogs-cli/pull/59)) ([#72](https://github.com/tracer-mohist/cnblogs-cli/pull/72))
- read and write post summary (description) ([#60](https://github.com/tracer-mohist/cnblogs-cli/pull/60)) ([#73](https://github.com/tracer-mohist/cnblogs-cli/pull/73))

### Fixed

- map missing `post show` errors to not_found ([#62](https://github.com/tracer-mohist/cnblogs-cli/pull/62)) ([#67](https://github.com/tracer-mohist/cnblogs-cli/pull/67))
- [**breaking**] list omitted update dry-run fields separately ([#63](https://github.com/tracer-mohist/cnblogs-cli/pull/63)) ([#70](https://github.com/tracer-mohist/cnblogs-cli/pull/70))
- empty write-API post list past last page ([#58](https://github.com/tracer-mohist/cnblogs-cli/pull/58)) ([#68](https://github.com/tracer-mohist/cnblogs-cli/pull/68))
- retry idempotent GET on transient transport errors ([#66](https://github.com/tracer-mohist/cnblogs-cli/pull/66))

### Other

- state tags are managed only through posts ([#61](https://github.com/tracer-mohist/cnblogs-cli/pull/61)) ([#71](https://github.com/tracer-mohist/cnblogs-cli/pull/71))

## [3.0.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v2.0.0...v3.0.0) - 2026-12-14

### Added

- add read-only skill agent self-discovery guide ([#39](https://github.com/tracer-mohist/cnblogs-cli/pull/39))

### Fixed

- [**breaking**] safer token handling for login and token display ([#56](https://github.com/tracer-mohist/cnblogs-cli/pull/56))
- non-empty English clap help for every command ([#43](https://github.com/tracer-mohist/cnblogs-cli/pull/43)) ([#54](https://github.com/tracer-mohist/cnblogs-cli/pull/54))
- remove crate-wide allow(dead_code) and dead URL constants ([#51](https://github.com/tracer-mohist/cnblogs-cli/pull/51))

### Other

- English/ASCII runtime strings, comments, and metadata ([#53](https://github.com/tracer-mohist/cnblogs-cli/pull/53))

### Changed

- [**breaking**] `user login` no longer accepts a token on argv. Provide the
  OpenAPI PAT via `CNBLOGS_TOKEN` or stdin. `user token` requires `--reveal`.
- `user login` / `user logout` support `--dry-run` (zero network / no
  credential write; secrets redacted as `***`).

## [2.0.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v1.2.0...v2.0.0) - 2026-12-13

### Added

- [**breaking**] migrate to write.cnblogs.com API and remove MetaWeblog ([#37](https://github.com/tracer-mohist/cnblogs-cli/pull/37))

### Changed

- Blog writes, category CRUD, tag list, draft-aware post list/show, and image
  upload use `https://write.cnblogs.com/api` with the single `CNBLOGS_TOKEN`
  (`Authorization: Bearer` and `Authorization-Type: pat`).
- `category update` renames or edits a category in place (same id).
- `post update` can change metadata only and keeps the existing body and
  publish status when those flags are omitted.
- `post list <blog>` stays on the public OpenAPI. `post list` without a blog
  name, and `--include-drafts` / `--category-id` / `--search`, use the write API.
- Transport failures (timeouts, connect errors) exit `6` (`io`).

### Removed

- XML-RPC write client, `quick-xml`, `CNBLOGS_METAWEBLOG_TOKEN`,
  `CNBLOGS_METAWEBLOG_USERNAME`, `CNBLOGS_METAWEBLOG_BASE_URL`, cache fields
  `metaweblog_token` / `metaweblog_username`, and `user login` flags
  `--metaweblog-token` / `--metaweblog-username`.
- Existing `~/.cnblogs/token` files still load; unknown legacy keys are ignored.

## [1.2.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v1.1.0...v1.2.0) - 2026-12-13

### Added

- support separate MetaWeblog username and fix post delete/show edge cases ([#33](https://github.com/tracer-mohist/cnblogs-cli/pull/33))

### Added

- Optional MetaWeblog XML-RPC login name, separate from `blog_app` and the
  OpenAPI display name. Username resolution is non-empty
  `CNBLOGS_METAWEBLOG_USERNAME`, then file field `metaweblog_username`, then
  `blog_app`. Set the file field with
  `cnblogs user login --metaweblog-username <USERNAME>` (alone or together
  with `--metaweblog-token` / the OpenAPI PAT). Omitted login flags are kept.
  The endpoint stays `{metaweblog_base}/{blog_app}`. `user status` includes
  `metaweblog_username` when that name is configured. Dry-run prints the
  resolved username and still redacts the password as `***`.

### Fixed

- `post delete --dry-run` no longer requires `--yes` (same check order as
  `ing delete`).
- `post show` treats HTTP 200 with an empty body or JSON `null` from
  `GET /api/blogposts/{id}/body` as not found (exit 4) instead of a decode
  error (exit 7).

## [1.1.0](https://github.com/tracer-mohist/cnblogs-cli/compare/v1.0.0...v1.1.0) - 2026-12-13

### Added

- support draft and metadata reads in post list and show ([#30](https://github.com/tracer-mohist/cnblogs-cli/pull/30))

### Fixed

- wire ing --is-private, add write guards, and clean up CLI help ([#31](https://github.com/tracer-mohist/cnblogs-cli/pull/31))

### Other

- add deterministic loopback HTTP and XML-RPC integration tests ([#32](https://github.com/tracer-mohist/cnblogs-cli/pull/32))

### Added

- `post list --include-drafts` via MetaWeblog `getRecentPosts` so drafts created
  with `post create` are visible (`--page-size` → `numberOfPosts`).
- `post show --full` via MetaWeblog `getPost` (drafts + title / categories /
  tags / published / dates / url + Markdown body).
- `post create` / `post update` accept `-` as the Markdown path to read from
  stdin (front matter still supported).
- `ing create` / `ing replay` / `ing delete` support `--dry-run` (no network;
  secrets redacted). `ing delete` requires `--yes` unless dry-run.
- Deterministic loopback HTTP/XML-RPC integration tests for the `cnblogs`
  binary; `CNBLOGS_OPENAPI_BASE_URL` / `CNBLOGS_METAWEBLOG_BASE_URL` override
  API bases (trailing slash stripped) for fixtures without live network.

### Fixed

- `post show --comments` now lists comments via OpenAPI (was an unused
  placeholder flag).
- `ing create --is-private` now sends `isPrivate: true` (was hard-coded
  `false`).
- CLI id validators and leftover Chinese/mixed help text in `cli` / `user` /
  `ing` / `news` / `fav` command surfaces are English/ASCII.

## [1.0.0] - 2026-12-06

### Fixed

- `user status` no longer clears OpenAPI / MetaWeblog secrets when refreshing
  the profile into `~/.cnblogs/token`.

### Deprecated

- `post replay` is a hidden alias of `post comment create` and prints a
  stderr warning; it will be removed in the next minor release.

### Added

- `post comment list` / `post comment create` via OpenAPI (array JSON for
  list; create returns `{"id":…}` or `{"created":true}`; `--dry-run` on
  create).
- `image upload` via MetaWeblog `newMediaObject` (MIME from extension,
  10 MiB client cap, 120s per-request timeout, `--dry-run` without base64).
- `category list` / `category create` via MetaWeblog (`getCategories` /
  `wp.newCategory`). List omits system markers such as `[Markdown]`; create
  supports `--dry-run`.
- `post create` / `post update` / `post delete` from local Markdown via
  MetaWeblog. YAML-subset front matter (`title` / `categories` / `tags` /
  `draft`); CLI flags override. **Create** defaults to draft unless
  `--publish`; **update** keeps the existing publish status (via `getPost`)
  unless `--draft` / `--publish` / FM `draft` is set. Writes support
  `--dry-run`; delete requires `--yes`.
- Shared MetaWeblog XML-RPC client (`shared/metaweblog.rs`) over `ApiClient`,
  with `quick-xml` response parsing and dry-run / `--yes` write guards
  (`shared/write_guard.rs`).
- OpenAPI PAT from env `CNBLOGS_TOKEN` (preferred over the credential file).
- Optional MetaWeblog token: env `CNBLOGS_METAWEBLOG_TOKEN` or file field
  `metaweblog_token`; set via `cnblogs user login --metaweblog-token <T>`.
  Blog app fallback env `CNBLOGS_BLOG_APP` when cache `blog_app` is empty.
- Unix credential dir/file modes `0700` / `0600` on create and rewrite.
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

- **Breaking:** `user status --json` is an auth status object with
  `authenticated` and `token_source` (`env` \| `file` \| `none`); when
  authenticated it still flattens `UserInfo` fields (no token secret).
  Unauthenticated status exits `0` with `authenticated: false`.
- **Breaking:** `user token --json` includes `token_source`; the `token`
  value is the effective OpenAPI PAT (`CNBLOGS_TOKEN` over file).
- `user login` accepts an optional OpenAPI PAT and/or `--metaweblog-token`.
- `user logout` clears only `~/.cnblogs/token`; env vars are unchanged.
- Removed the `anyhow` dependency; the CLI uses only `shared::error::Result`.
- **Breaking:** `post show` human mode prints plain Markdown on stdout;
  `termimad` dependency removed.
- **Breaking:** unified `--json` (`-j`) contract for all commands. Success
  prints one JSON value on stdout (snake_case fields, RFC 3339 `+08:00`
  timestamps, no `ok` envelope). Failures leave stdout empty and print
  `{"error":{"code","message","status?"}}` on stderr (including clap
  argument errors when `--json` is set). Removed `-s`/`--style`.
  See [docs/json.md](docs/json.md).
- HTTP goes through a single `ApiClient` in `shared/http.rs` (Bearer +
  `authorization-type: pat`, `https_only`, connect timeout 10s). Default
  **total request timeout is now 30s** (previously unset / no overall limit);
  individual requests can override. Non-2xx map to Auth / NotFound / Api;
  transport errors are Api without status.
- Typed CLI errors (`thiserror` in `shared/error.rs`) with stable process exit
  codes: usage `2`, auth `3`, not found `4`, other API/business `5`, I/O `6`,
  decode `7`, panic `101` (see [docs/architecture.md](docs/architecture.md)).
  Failures print to stderr (human text or JSON with `--json`).
- Source layout moved to fractal domains (`auth`, `ing`, `post`, `news`,
  `fav`) plus `shared/`; see [docs/architecture.md](docs/architecture.md).
  CLI names and behavior unchanged in that step.
- Package and binary renamed to `cnblogs` (was lib `cnblogs_lib` + bin `cnb`);
  crate is binary-only (`src/main.rs`). Release archives are
  `cnblogs-<version>-<target>.zip`.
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

- `ing` create/delete/replay and `post replay` return a typed error (non-zero
  exit; message on stderr) on HTTP failure instead of printing `[Err]` to
  stdout and exiting 0.
- Clippy/`-D warnings` gate cleared for the current tree; lint exceptions use
  `#[expect(..., reason = "...")]` only.
- Ing pretty-format parsing failures propagate as `Result` instead of falling
  back with `unwrap_or`.


## [0.3.0] - 2026-02-05

### Notes

- Tag `v0.3.0` and earlier history inherit from upstream
  [cnblogs/cli](https://github.com/cnblogs/cli). This changelog tracks changes
  after the hard fork; it does not backfill upstream release notes.

[Unreleased]: https://github.com/tracer-mohist/cnblogs-cli/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/tracer-mohist/cnblogs-cli/releases/tag/v1.0.0
[0.3.0]: https://github.com/tracer-mohist/cnblogs-cli/releases/tag/v0.3.0
