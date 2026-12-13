# Architecture

Conventions for the `cnblogs` binary crate. Follow this when changing
layout, HTTP, errors, or `--json` output. Tooling and release flow stay in
[development.md](development.md); SemVer surface stays in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## Goals

- Fractal (by domain) layout: each domain owns its CLI, API calls, and models.
- Shared cross-cutting code only under `shared/` (HTTP, config/token, output,
  errors, time, HTML→Markdown).
- Stable agent contract: global `--json`, exit codes, credential file
  `~/.cnblogs/token` (plus env overrides below).
- Small, independently mergeable PRs; prefer boring over clever.

## Target tree

```text
src/
├── main.rs
├── cli.rs                      # root clap: global flags + subcommand enum
├── shared/
│   ├── mod.rs
│   ├── context.rs              # runtime handle (client, cache, terminal)
│   ├── config.rs               # ~/.cnblogs/token + credential resolution
│   ├── output.rs               # stdout / stderr helpers
│   ├── http.rs                 # ApiClient + response helpers
│   ├── metaweblog.rs           # MetaWeblog XML-RPC over ApiClient
│   ├── write_guard.rs          # --dry-run printer + --yes check
│   ├── urls.rs                 # API base URL constants
│   ├── error.rs                # typed Error + exit codes
│   ├── timer.rs
│   ├── rfc3339_or_naive.rs
│   └── html_md.rs
├── auth/                       # directory name; CLI command remains `user`
│   ├── mod.rs                  # command dispatch / handlers
│   ├── command.rs
│   ├── api.rs
│   └── model.rs
├── category/                   # MetaWeblog getCategories / wp.newCategory
├── image/                      # MetaWeblog newMediaObject
├── ing/
├── post/
├── news/
└── fav/
```

## Credentials

Two independent secrets (do not interchange the tokens):

| Kind | Env (wins) | File field in `~/.cnblogs/token` |
|------|------------|-----------------------------------|
| OpenAPI PAT | `CNBLOGS_TOKEN` | `token` |
| MetaWeblog token | `CNBLOGS_METAWEBLOG_TOKEN` | `metaweblog_token` (optional) |
| MetaWeblog username | `CNBLOGS_METAWEBLOG_USERNAME` | `metaweblog_username` (optional, not a secret) |
| Blog app | `CNBLOGS_BLOG_APP` (fallback) | `blog_app` (preferred when non-empty) |
| OpenAPI base URL | `CNBLOGS_OPENAPI_BASE_URL` (optional; default `https://api.cnblogs.com/api`) | — |
| MetaWeblog base URL | `CNBLOGS_METAWEBLOG_BASE_URL` (optional; default `https://rpc.cnblogs.com/metaweblog`) | — |

Optional base URL overrides strip a trailing `/` and are intended for
deterministic loopback integration tests. Dry-run `target` values use the same
resolved bases. When either override is `http://…`, the HTTP client allows
cleartext so fixtures can bind `127.0.0.1:0` without TLS.

- File/dir modes on Unix: `0600` / `0700` when creating or rewriting.
- `user status` refreshes profile fields and **must not** clear stored secrets
  or `metaweblog_username`. `user login` preserves `metaweblog_token` and
  `metaweblog_username` when those flags are omitted. `--metaweblog-username`
  may be set alone or with `--metaweblog-token` / the OpenAPI PAT.
- The MetaWeblog XML-RPC **username** parameter is the login name, which is
  often different from `blog_app` and from the OpenAPI display name. Resolution
  for that parameter only: non-empty `CNBLOGS_METAWEBLOG_USERNAME`, else
  non-empty cached `metaweblog_username`, else `blog_app`. The endpoint stays
  `{metaweblog_base}/{blog_app}` (that path segment is the blog id). Dry-run
  prints the resolved username and still redacts `password` as `***`.
- `user status` (human and `--json`) includes `metaweblog_username` when that
  name is configured. The field is omitted when it is not. Existing status
  fields stay the same.
- `user logout` clears the file only; env vars are untouched.
- Missing credentials for a required operation → `Error::Auth` (exit `3`) and
  name the env var / login flag to set.

Do **not** add empty domain directories (`tag/`, `comment/`, …) until those
commands exist. Comments stay as subcommands under `ing` / `post` until a
real top-level `comment` command appears.

`strings` helpers used only by闪存 live under `ing/`, not `shared/`.

## Layering and dependencies

| Layer | May depend on |
|-------|----------------|
| `shared/*` | External crates only |
| Domain (`auth`, `ing`, …) | `shared` + external crates |
| `cli.rs` / `main.rs` | Domains + `shared` |

Rules:

- Domains must not import each other.
- Inside a domain: handlers use `command` / `api` / `model` (and optional
  `format`); `api` talks HTTP + models only.
- No separate horizontal `logic/` crate area: dispatch lives in the domain
  `mod.rs`.

CLI **subcommand names** are independent of directory names. Example: code
lives in `auth/`, users still run `cnblogs user …`.

## HTTP (`shared/http.rs`)

`ApiClient` wraps `reqwest::Client` (the **only** place that builds one):

- Bases: OpenAPI `https://api.cnblogs.com/api` (and blog-backend constants if
  still needed). Domain `api` modules call through `ApiClient` only.
- Auth headers when a token is present: `Authorization: Bearer …` and
  `authorization-type: pat` (unchanged).
- Default **connect** timeout: 10s; default **total request** timeout: 30s.
- Per-request timeout override via `ApiRequestBuilder::timeout`.
- Non-2xx mapping: `401`/`403` → `Error::Auth`, `404` → `Error::NotFound`,
  else `Error::Api { status, message }`. Message prefers JSON `message` /
  `Message`; otherwise the status reason phrase. Transport/timeout failures →
  `Error::Api { status: None }`; body decode failures → `Error::Decode`.
- **No automatic retries** (CLI is single-shot; writes are not idempotent).
- MetaWeblog XML-RPC (`shared/metaweblog.rs`) reuses the same `reqwest::Client`
  inside `ApiClient` (hand-serialized requests, `quick-xml` response parse).
  Faults map auth-like codes/messages → `Error::Auth`, else `Error::Api`.
- Write helpers (`shared/write_guard.rs`): `--dry-run` emits
  `{"dry_run":true,"method","target","body"}` (secrets → `***`); destructive
  ops require `--yes` or `Error::Usage` (exit 2). No network on dry-run.
  `post delete` checks `--dry-run` before `--yes`, matching `ing delete`.
- `post create` / `update` / `delete` use MetaWeblog. Markdown files may start
  with a **YAML subset** front matter (`---` … `---`): only `title`,
  `categories`, `tags`, `draft` (strings / string lists / bool). No nested
  maps, numbers-as-numbers, or full YAML. CLI `--title` / `--category` /
  `--tag` / `--draft`|`--publish` override front matter. **Create** defaults
  to draft (`publish=false`) unless `--publish` (or `draft: false` in FM).
  **Update** keeps the server publish status when unspecified: it calls
  `metaWeblog.getPost` and reads `post_status` / `publish`-like fields; if
  those are missing, Usage exit `2` asks for `--draft` or `--publish`. Dry-run
  never calls `getPost`; unspecified publish is emitted as `"unchanged"`.
  Bodies are sent with category `[Markdown]`. Path `-` reads Markdown from
  stdin. `post list --include-drafts` uses `metaWeblog.getRecentPosts`;
  `post show --full` uses `metaWeblog.getPost` (draft-capable reads with
  metadata). Default `post list` / `post show` stay on OpenAPI.
  `GET /api/blogposts/{id}/body` may return HTTP 200 with an empty body or
  JSON `null` for a missing id; `post show` maps that to `Error::NotFound`
  (`post {id} not found`, exit 4), not `Error::Decode`.
  `post show --comments` lists OpenAPI comments (same as `post comment list`).
- `category list` / `create` use MetaWeblog (`getCategories` / `wp.newCategory`).
  List **omits system markers** such as `[Markdown]` and `[发布至博客园首页]`
  (post flags, not user categories). Create accepts `--dry-run`.
- `image upload` uses `metaWeblog.newMediaObject` with per-request timeout
  **120s**, client-side max **10 MiB** (community-reported Cnblogs cap), and
  MIME from extension only (`png`/`jpg`/`jpeg`/`gif`/`webp`/`svg`). Dry-run
  does not embed base64; `bits` is `"<N bytes>"`.
- `post comment list` / `create` use OpenAPI
  (`GET`/`POST /api/blogs/{blogApp}/posts/{postId}/comments`). `--name`
  selects `blog_app` (else cache / `CNBLOGS_BLOG_APP`). Create supports
  `--dry-run`. Hidden `post replay` remains as a deprecated alias of create
  (stderr warning; removed in the next minor). No comment delete.
- `ing create` / `replay` / `delete` use OpenAPI statuses. Create honors
  `--is-private` (`isPrivate` in the JSON body). All three support `--dry-run`;
  `ing delete` requires `--yes` unless dry-run (status or `--cid` comment).

## Errors and exit codes

- Typed errors via `thiserror` in `shared/error.rs` (`shared::error::Result`).
- `main` maps `Error` → process exit code; human-mode messages go to **stderr**
  only. JSON error bodies use the `--json` contract in [json.md](json.md).
- Exit codes (SemVer surface; clap usage failures also exit `2`):

| Kind | Code |
|------|------|
| Success | 0 |
| Usage / validation | 2 |
| Auth | 3 |
| Not found | 4 |
| Other API / business | 5 |
| I/O (token file, home dir, …) | 6 |
| Decode (JSON / HTML / time) | 7 |
| Panic (unwind; see `Cargo.toml`) | 101 |

## `--json` contract

Per-command examples: [json.md](json.md).

- Global `-j` / `--json` only (`-s` / `--style` removed).
- **Success:** exit 0; **stdout** is exactly one JSON value (object or array);
  no `ok` field. stderr may hold diagnostics / verbose logs.
- **Failure:** non-zero exit; **stdout empty**; **stderr** one JSON object
  (gh-style), for example:

```json
{"error":{"code":"api","message":"...","status":400}}
```

  `status` is optional (HTTP only). `code` is a stable lowercase slug
  (`usage`, `auth`, `not_found`, `api`, `io`, `decode`).
- Field names in CLI JSON: `snake_case` (serde renames at the API boundary).
- Timestamps: RFC 3339 with numeric offset; Cnblogs timezone-less datetimes
  stay fixed `+08:00` on ingest.
- Pagination: keep `--page-index` / `--page-size`. When the API returns a
  total, wrap as
  `{"items":[...],"page_index":1,"page_size":20,"total_count":123}`;
  otherwise emit a bare array.
- Write successes: create/update → resource or minimal `{"id":...}`;
  delete → `{"id":...,"deleted":true}`. No `ok` field anywhere in the
  contract.

## Human output

Human `post show` prints plain Markdown text from `html_to_markdown` (no
`termimad`). `--json` returns a structured object (at least `id` and
`markdown`). List coloring may keep `owo-colors`.

## Series of PRs

| # | Title | Behavior |
|---|--------|----------|
| 1 | `refactor: introduce shared and fractal domain layout` | **No** CLI/output changes (this document lands here) |
| 2 | `refactor: add typed errors and exit codes` | Stable exit codes (this document’s table; scripts may see fewer generic `1`s) |
| 3 | `refactor: centralize HTTP client` | Shared `ApiClient`; default 30s request timeout; no retries |
| 4 | `feat!: unify --json output for all commands` | Breaking JSON shape; remove `--style`; see [json.md](json.md) |
| 5 | `refactor!: drop termimad from post show` | Human show is plain Markdown; clap `--json` usage errors |
| 6 | `chore: drop anyhow` | Dependency cleanup only |

Auth / feature series (after the layout series above): credential resolution
landed first; next is MetaWeblog client + dry-run/`--yes` guards, then post
CRUD and related commands.

Do not merge or edit the open release-plz release PR as part of this series.
