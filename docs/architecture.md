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

## Source tree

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
├── category/                   # write API category CRUD
├── tag/                        # write API tag list (read-only; posts own tags)
├── image/                      # write API multipart image upload
├── ing/
├── post/
├── news/
├── fav/
└── skill/                      # read-only agent guide (`cnblogs skill`); no network
```

## Credentials

One secret. Blog writes and public OpenAPI calls use the same PAT.

| Kind | Env (wins) | File field in `~/.cnblogs/token` |
|------|------------|-----------------------------------|
| OpenAPI PAT | `CNBLOGS_TOKEN` | `token` |
| Blog app | `CNBLOGS_BLOG_APP` (fallback) | `blog_app` (preferred when non-empty) |
| OpenAPI base URL | `CNBLOGS_OPENAPI_BASE_URL` (optional; default `https://api.cnblogs.com/api`) | — |
| Write API base URL | `CNBLOGS_WRITE_API_BASE_URL` (optional; default `https://write.cnblogs.com/api`) | — |

Optional base URL overrides strip a trailing `/` and are intended for
deterministic loopback integration tests. Set them only on the child process.
Dry-run `target` values use the same resolved bases. When either override is
`http://…`, the HTTP client allows cleartext so fixtures can bind
`127.0.0.1:0` without TLS.

- File/dir modes on Unix: `0600` / `0700` when creating or rewriting.
- `user status` refreshes profile fields and must not clear `token`.
- `user login` takes the PAT from `CNBLOGS_TOKEN` or stdin (never argv) and
  writes it. `--dry-run` prints a redacted report with zero network and no
  credential write. Unknown keys already in the file are ignored on load
  (no `deny_unknown_fields`).
- `user logout` clears the file only; env vars are untouched. `--dry-run`
  prints the clear plan without writing.
- `user token` prints the effective secret only with `--reveal` (prefer
  `user status`).
- Missing `CNBLOGS_TOKEN` for a required operation → `Error::Auth` (exit `3`).
- Write API requests send `Authorization: Bearer <CNBLOGS_TOKEN>` and
  `Authorization-Type: pat`. Dry-run redacts token material as `***` and does
  not send a request.

Do **not** add empty domain directories until those commands exist. Comments
stay as subcommands under `ing` / `post` until a real top-level `comment`
command appears. `tag list` lives under `tag/`. `skill` is a read-only
agent guide (stdout / `--json` only); it must not call the network, read
credentials, or write files, and it is not a publish facade.

`strings` helpers used only by ings live under `ing/`, not `shared/`.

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

- Bases: OpenAPI `https://api.cnblogs.com/api` and write API
  `https://write.cnblogs.com/api`. Domain modules call through `ApiClient` only.
- Auth headers when a token is present: `Authorization: Bearer …` and
  `Authorization-Type: pat`.
- Default **connect** timeout: 10s; default **total request** timeout: 30s.
- Per-request timeout override via `ApiRequestBuilder::timeout`.
- Non-2xx mapping: `401`/`403` → `Error::Auth` (exit 3), `404` →
  `Error::NotFound` (exit 4), other `4xx`/`5xx` → `Error::Api` (exit 5).
  Message prefers JSON `message` / `Message`; otherwise the status reason
  phrase. Transport/timeout failures → `Error::Io` (exit 6). JSON parse
  failures → `Error::Decode` (exit 7).
- **GET transport retries**: idempotent GET requests that fail with a
  transient transport/timeout error are retried automatically up to 3
  attempts with exponential backoff (100ms, then 200ms). When retries are
  exhausted, the command still exits 6 and the message includes
  `transport error after N attempts`. HTTP status errors (auth, not-found,
  other 4xx/5xx) are not retried. POST/PUT/DELETE are never retried
  automatically (writes are not idempotent).
- Write helpers (`shared/write_guard.rs`): `--dry-run` emits
  `{"dry_run":true,"method","target","body"}` (secrets → `***`); update
  dry-runs that skip a fetch may also include `unchanged_fields` (string
  names kept from the current resource) instead of placeholder values in
  typed `body` slots. Destructive ops require `--yes` or `Error::Usage`
  (exit 2). No write on dry-run; most dry-runs also skip the network.
  `category delete --dry-run` is the exception: it issues read-only GETs for
  the post preview and never sends `DELETE`. Deletes check `--dry-run`
  before `--yes`.
- `post create` / `update` / `delete` use `POST /posts` and `DELETE /posts/{id}`
  on the write API. Create sends `id: -1`, `isMarkdown: true`, `postType: 1`,
  `isDraft: !publish`. Markdown files may start with a **YAML subset** front
  matter (`---` … `---`): only `title`, `categories`, `tags`, `description`,
  `draft`. CLI `--title` / `--category` / `--category-id` / `--tag` /
  `--description` / `--draft`|`--publish` override front matter.
  `--description` / front matter `description` map to write-API
  `description` (explicit post summary). Public `post list` `description`
  is that value when non-empty; otherwise the server auto summary
  (`autoDesc`). **Create** defaults to draft unless `--publish` (or
  `draft: false` in front matter); omitted summary is sent as `""`.
  `--in-site-candidate` sets write-API `inSiteCandidate: true` (homepage
  candidate submission). `--site-category-id` sets `siteCategoryId`. Candidate
  submission requires a published post. Create without those flags still
  sends `inSiteCandidate: false`. Update without those flags keeps the
  current `GET /posts/{id}` values. A published post whose
  `myConfig.canInSiteCandidate` is false fails with `noSiteCandidateMsg`
  (API exit 5) and does not report success. After a submission write the
  CLI re-reads `GET /posts/{id}` and fails if `inSiteCandidate` is still
  false. `--dry-run` prints the request and does not write. Live homepage
  candidate submission remains **UNVERIFIED** offline.
  **Update** `GET /posts/{id}` first so omitted fields stay (body when only
  metadata changes; publish status when neither flag nor front matter sets
  it; summary when `--description` / front matter `description` is absent),
  then `POST /posts` with that id. Category names resolve via
  `GET /v2/blog-category-types/1/categories`. Dry-run skips that lookup and
  shows names in `categoryNames`; omitted update fields (including
  `description`) appear in `unchanged_fields`. Path `-` reads stdin.
  `post list <blog>` stays on OpenAPI. `post list` with no blog name, or
  `--include-drafts` / `--category-id` / `--search` / `--with-taxonomies`,
  uses `GET /posts/list?t=1&p=&s=&search=&cid=`. That write endpoint wraps
  past the last page to page 1; the CLI maps an out-of-range (or mismatched)
  request to an empty `items` page at the requested `--page-index`.
  `--with-taxonomies` adds `category_ids` and `tags` on each write-list item
  (from the list payload when present, else the same `GET /posts/{id}` fetch
  and not-found mapping as `post show --full`, one request per item).
  `post show --full` uses `GET /posts/{id}` (`blogPost` raw Markdown,
  explicit `description`, read-only `autoDesc` as `auto_description`,
  `site_category_id`, `in_site_candidate`, plus `myConfig`). Default `post show` and `--comments` stay on OpenAPI. Post
  ids are `1..=2147483647` (`i32::MAX`);
  larger values are usage (exit 2) before any network call. Missing posts:
  HTTP 404, HTTP 400 for the id, and HTTP 200 with an empty body or JSON
  `null` map to `Error::NotFound` (`post {id} not found`, exit 4) on both
  show modes. HTTP 500 or a non-JSON body maps to not found only when the
  other show endpoint confirms absence (write `GET /posts/{id}` after
  public show, or OpenAPI body after `--full`); otherwise the original
  `api` (with `status: 500`) or `decode` error is kept.
- `category list` is `GET /v2/blog-category-types/1/categories` (`--site` is
  `GET /category/site`). Blog list JSON always includes `parent_id` (`null`
  for top-level; nested `children` from the API are flattened). Human list
  indents the hierarchy. `category create` is `POST /category/blog/1`
  (`--parent-id` optional). `category update` fetches the current category and
  `PUT /category/blog/{id}` so the id is preserved; `--parent-id` adds
  `parentId` (`0` clears to top-level). Parent choices are validated against
  the blog list before write (unknown / self / descendant → usage). Live
  server acceptance of `parentId` remains **UNVERIFIED** offline. `category
  delete` is `DELETE /category/blog/1/{id}` (blog category type `1`, same as
  create; not `DELETE /category/blog/{id}`, which the live write API rejects
  with HTTP 405).
  Before delete (including `--dry-run`), the CLI loads the category and
  `GET /posts/list?cid=` for `item_count` / `post_ids`. A non-empty category
  (`item_count` > 0) is refused unless `--force` is passed with `--yes`.
  What the write API does to member posts when a non-empty category is
  deleted is **UNVERIFIED** offline (no live write in this repository);
  the CLI therefore requires an explicit `--force` rather than documenting
  detach-or-reject as fact.
- `tag list` is `GET /tags/list` (id, name, use counts). There is no write-API
  command to rename, merge, or delete a tag across the blog; the supported
  write surface (same as `cnblogs/vscode-cnb`) only lists tags. Change tags by
  updating each post: `post create` / `post update` send a `tags` string array.
  On update, any `--tag` replaces the **full** tag set (repeat `--tag` for each
  kept name); omit `--tag` to leave tags unchanged. Prefer `--dry-run` first.
  After those posts are updated, `tag list` and `post show --full` reflect the
  new names. To find posts that use a tag today, list posts then inspect each
  with `post show <id> --full` (write-API list items do not include tags).
- `image upload` is `POST /posts/body/images` multipart field `image`,
  per-request timeout **120s**, client-side max **10 MiB**, MIME from
  extension (`png`/`jpg`/`jpeg`/`gif`/`webp`/`svg`). Dry-run reports file name,
  MIME, and size, not the bytes.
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
| I/O (token file, home dir, transport/timeout, …) | 6 |
| Decode (JSON / HTML / time) | 7 |
| Panic (unwind; see `Cargo.toml`) | 101 |

## `--json` contract

Per-command examples: [json.md](json.md).

- Global `-j` / `--json` only.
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
  otherwise emit a bare array. Write-API `post list` keeps the requested
  `page_index` and returns `items: []` when the page is past the end.
- Write successes: create/update → resource or minimal `{"id":...}`;
  delete → `{"id":...,"deleted":true}`. No `ok` field anywhere in the
  contract.

## Human output

Human `post show` prints plain Markdown text from `html_to_markdown` (no
`termimad`). `--json` returns a structured object (at least `id` and
`markdown`). List coloring may keep `owo-colors`.
