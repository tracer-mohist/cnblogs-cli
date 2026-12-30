# `--json` command reference

Global flag: `-j` / `--json`. Success: **stdout** is exactly one JSON value
(no envelope, no `ok`). Failure: **stdout empty**, **stderr** one object:

```json
{"error":{"code":"usage","message":"..."}}
```

Optional `status` appears only for HTTP `api` errors. Exit codes follow
[architecture.md](architecture.md). Field names are `snake_case`. Timestamps
are RFC 3339 with `+08:00`.

Clap argument/parse failures (missing required args, unknown flags, …) also
use this JSON shape when `-j` / `--json` is present on the command line:
`code` is `usage`, exit code `2`, stdout empty. Help and `--version` still
use clap’s normal human output (not JSON).

## `user`

| Command | Success shape |
|---------|----------------|
| `user login` | `UserInfo` object (token from `CNBLOGS_TOKEN` or stdin; never argv) |
| `user login --dry-run` | `{"dry_run":true,"method":"PUT","target":"~/.cnblogs/token","body"}` (`body.token` → `***`; no network / no write) |
| `user status` | Auth status object (below) |
| `user token --reveal` | `{"token":"...","token_source":"env\|file"}` (refuses without `--reveal`) |
| `user logout` | `{"logged_out":true}` (file cleared; env vars unchanged) |
| `user logout --dry-run` | `{"dry_run":true,"method":"DELETE","target":"~/.cnblogs/token","body":{}}` (no write) |
| `user follower` / `user following` | Page object (API has `total_count`) |

OpenAPI PAT resolution: `CNBLOGS_TOKEN` > `~/.cnblogs/token` field `token`.
The same token authorizes the write API. Missing credentials → Auth (exit `3`)
naming `CNBLOGS_TOKEN`. Blog app: cache `blog_app` > `CNBLOGS_BLOG_APP`.
Unknown keys in an existing credential file are ignored. Login intake prefers
`CNBLOGS_TOKEN`, else a non-empty stdin pipe.

`user status` when authenticated (includes `UserInfo` fields, no secret):

```json
{
  "authenticated": true,
  "token_source": "env",
  "user_id": "...",
  "space_user_id": 1,
  "account_id": 2,
  "blog_id": 3,
  "display_name": "Ada",
  "face": "",
  "avatar": "",
  "seniority": "",
  "blog_app": "ada",
  "following_count": 4,
  "follower_count": 5,
  "is_vip": false,
  "joined": "2020-01-01"
}
```

`user status` when not authenticated (exit `0`):

```json
{
  "authenticated": false,
  "token_source": "none"
}
```

`UserInfo` (login success):

```json
{
  "user_id": "...",
  "space_user_id": 1,
  "account_id": 2,
  "blog_id": 3,
  "display_name": "Ada",
  "face": "",
  "avatar": "",
  "seniority": "",
  "blog_app": "ada",
  "following_count": 4,
  "follower_count": 5,
  "is_vip": false,
  "joined": "2020-01-01"
}
```

```json
{
  "items": [{"alias":"a","space_user_id":1,"display_name":"Ada","blog_app":"ada"}],
  "page_index": 1,
  "page_size": 20,
  "total_count": 1
}
```

## `ing`

| Command | Success shape |
|---------|----------------|
| `ing list` | Array of statuses (or details with comments) |
| `ing show <id>` | One status, or status+`comments` when `--comments` |
| `ing create …` | Created status object, or `{"id":null}` if API body empty |
| `ing create --dry-run` | `{"dry_run":true,"method":"POST","target","body"}` (`body.isPrivate` mirrors `--is-private`) |
| `ing replay …` | `{"id":<status_id>}` |
| `ing replay --dry-run` | `{"dry_run":true,"method":"POST","target","body"}` |
| `ing delete <id> --yes` | `{"id":…,"deleted":true}` |
| `ing delete <id> --cid <cid> --yes` | `{"id":…,"comment_id":…,"deleted":true}` |
| `ing delete --dry-run` | `{"dry_run":true,"method":"DELETE","target","body"}` (status or comment URL; `--yes` not required) |

Delete without `--yes` (and without `--dry-run`) → Usage exit `2`.

```json
[
  {
    "id": 1,
    "content": "hi",
    "is_private": false,
    "is_lucky": false,
    "comment_count": 0,
    "date_added": "2026-01-22T18:35:49+08:00",
    "user_alias": "a",
    "user_display_name": "Ada",
    "user_icon_url": "",
    "user_id": 2,
    "user_guid": "g",
    "send_from": 1,
    "icons": ""
  }
]
```

## `post`

| Command | Success shape |
|---------|----------------|
| `post list <blog>` | Array of OpenAPI posts (another user's public blog) |
| `post list` / `--include-drafts` / `--category-id` / `--search` | Write-API page: `items`, `page_index`, `page_size`, `total_count` |
| `post list --with-taxonomies` | Same page; each item also has `category_ids` and `tags` (same values as `post show --full`) |
| `post show <id>` | `{"id":…,"markdown":"…"}` |
| `post show <id> --full` | Write-API post (`id`,`title`,`url`,`description`,`auto_description`,`post_body`,`category_ids`,`tags`,`site_category_id?`,`in_site_candidate`,`is_markdown`,`is_draft`,`access_permission`,`my_config?`) |
| `post show <id> --comments` | Same as `post comment list` (comment array) |
| `post create <file.md\|-> …` | `{"id":…,"published":bool}` (`-` = stdin) |
| `post update <id> [file.md\|-] …` | `{"id":…,"published":bool}` (file optional; metadata-only keeps the body) |
| `post delete <id> --yes` | `{"id":…,"deleted":true}` |
| `post delete <id> --dry-run` | `{"dry_run":true,"method":"DELETE","target","body"}` (`--yes` not required) |
| `post comment list <id> …` | Array of comments (API has no `total_count`) |
| `post comment create <id> <body> …` | `{"id":…}` when API returns an id; else `{"created":true}` |
| `post comment create --dry-run` | `{"dry_run":true,"method":"POST","target","body"}` |
| `post replay …` | Deprecated alias of `comment create` (same JSON); removed next minor |
| write `--dry-run` | `{"dry_run":true,"method","target","body"}` (secrets → `***`) |
| `post update … --dry-run` | Same dry-run object; `body` has only supplied fields (correct JSON types) plus `id` / `postType` (and `isMarkdown` when body is set); omitted patch fields are listed in `unchanged_fields` (kept from the current post). No network. |

Create/update use `https://write.cnblogs.com/api` `POST /posts`. **Create**
defaults to draft (`published: false`, `isDraft: true`, `id: -1`) unless
`--publish` (or front matter `draft: false`). **Update** loads `GET /posts/{id}`
first. Omitted body and publish status stay as returned. Dry-run does not call
the network; it cannot resolve current values, so omitted fields appear only in
`unchanged_fields` (never as the string `"unchanged"` inside typed `body`
slots). Unresolved category names appear as `categoryNames`. Delete without
`--yes` and without `--dry-run` → Usage exit `2`. `--dry-run` is checked first.
Front matter is a YAML subset: `title`, `categories`, `tags`,
`description`, `draft` only (see architecture docs). `--description` /
front matter `description` sets the explicit post summary (write-API
`description`). On update, omit it to leave the current summary unchanged.
`post show --full` also returns read-only `auto_description` (write-API
`autoDesc`) and `in_site_candidate` (write-API `inSiteCandidate`). Public
`post list <blog>` `description` is the explicit summary
when set; when that field is empty the list shows the server auto summary.
`--in-site-candidate` on create/update sets write-API `inSiteCandidate`.
`--site-category-id` sets `siteCategoryId`. Create/update without those
flags leave a new post unsubmitted and keep an existing post's candidate
state. `--dry-run` shows `inSiteCandidate` / `siteCategoryId` when those
flags are set and does not write.
File path `-` reads Markdown from stdin.

`post list <blog>` is the public OpenAPI list. With no blog name, or with
`--include-drafts`, `--category-id`, `--search`, or `--with-taxonomies`, the
list is `GET /posts/list` (`t=1`, `p`, `s`, optional `search` and `cid`).
When `--page-index` is past the last page (or the write API reports a
different `pageIndex` than requested, which happens when that endpoint wraps
to page 1), the CLI returns an empty `items` array with the requested
`page_index`, and keeps `page_size` / `total_count` from the response.
Default write-API list items omit `category_ids` and `tags` (the list
endpoint does not include them). `--with-taxonomies` adds those fields on
each item: it uses them from the list payload when present, otherwise the
same write `GET /posts/{id}` fetch / parse / not-found mapping as
`post show --full` (one request per item on the page). Existing list
consumers keep the default shape.
`post show --full` is `GET /posts/{id}` and returns raw Markdown in `post_body`,
plus `description` and read-only `auto_description` (`autoDesc`).
`post show --comments` lists comments via OpenAPI (same shape as
`post comment list`). Default `post show` reads `GET /api/blogposts/{id}/body`.

Post ids must be `1..=2147483647` (`i32::MAX`). Larger values (for example
`99999999999`) are usage exit `2` with no network call:
`{"error":{"code":"usage","message":"post id … exceeds the maximum supported value (2147483647)"}}`.

Missing / inaccessible posts (exit `4`, stdout empty, stderr
`{"error":{"code":"not_found","message":"post {id} not found"}}`):

- HTTP 404, or HTTP 400 for the post id
- HTTP 200 with an empty body or JSON `null`

Ambiguous failures stay honest unless the other show endpoint confirms absence:

- HTTP 500 → `api` with `status: 500`, unless the peer endpoint reports the
  post missing (then `not_found`)
- Non-JSON body on `--full` → `decode`, unless the OpenAPI body path confirms
  absence (then `not_found`)

`post comment *` uses OpenAPI. List returns a **JSON array** (not a `Page`
object) because the comments endpoint has no `total_count`. Create may return
an empty body; then success is `{"created":true}`.

```json
{
  "id": 19276632,
  "published": false
}
```

```json
{
  "id": 19276632,
  "markdown": "# Title\n\nBody…"
}
```

```json
{
  "items": [
    {
      "id": 42,
      "title": "Draft note",
      "url": "https://www.cnblogs.com/ada/p/42",
      "is_draft": true,
      "is_published": false,
      "is_markdown": true,
      "access_permission": 0,
      "view_count": 1,
      "date_published": "2026-01-02T03:04:05"
    }
  ],
  "page_index": 1,
  "page_size": 10,
  "total_count": 1
}
```

```json
{
  "items": [
    {
      "id": 42,
      "title": "Draft note",
      "url": "https://www.cnblogs.com/ada/p/42",
      "is_draft": true,
      "is_published": false,
      "is_markdown": true,
      "access_permission": 0,
      "view_count": 1,
      "date_published": "2026-01-02T03:04:05",
      "category_ids": [3],
      "tags": ["cli"]
    }
  ],
  "page_index": 1,
  "page_size": 10,
  "total_count": 1
}
```

```json
{
  "id": 42,
  "title": "Draft note",
  "url": "https://www.cnblogs.com/ada/p/42",
  "description": "Short summary for the public list",
  "auto_description": "Server-generated excerpt when description is empty",
  "post_body": "# Draft note\n\nBody…",
  "category_ids": [3],
  "tags": ["cli"],
  "site_category_id": 12,
  "in_site_candidate": false,
  "is_markdown": true,
  "is_draft": true,
  "access_permission": 0
}
```

```json
[
  {
    "id": 9,
    "body": "nice post",
    "author": "Ada",
    "author_url": "https://www.cnblogs.com/ada",
    "face_url": "https://pic.cnblogs.com/face.png",
    "floor": 1,
    "date_added": "2026-01-02T03:04:05+08:00"
  }
]
```

```json
{ "created": true }
```

## `category`

| Command | Success shape |
|---------|----------------|
| `category list` | Array of `{category_id,title,description,item_count,visible,order,parent_id}` (`parent_id` is always present: parent id or `null` for top-level; nested API `children` are flattened into this list) |
| `category list --site` | Array of `{id,title,parent_id?,children?}` |
| `category create <title> …` | `{category_id?,title,visible,description,parent_id}` (`parent_id` null when top-level) |
| `category update <id> …` | Updated category object (same `category_id`, always includes `parent_id`) |
| `category delete <id> --yes` | `{"id":…,"deleted":true}` (empty categories only; non-empty needs `--force`) |
| `category delete <id> --yes --force` | Same delete success shape when `item_count` > 0 |
| create/update `--dry-run` | `{"dry_run":true,"method","target","body"}` (secrets → `***`) |
| `category update … --dry-run` | Same dry-run object; `body` has `categoryId` plus only supplied fields (correct JSON types); omitted fields, `parentId` when unset, and `itemCount` are listed in `unchanged_fields`. No network unless `--parent-id` > 0 needs validation. |
| `category delete … --dry-run` | `{"dry_run":true,"method":"DELETE","target","body"}` where `body` is `{id,title,item_count,post_ids,non_empty,requires_force}`; read-only GETs only (no `DELETE`) |

`category list` is `GET /v2/blog-category-types/1/categories`. Create is
`POST /category/blog/1` (`title`, `visible`, `description`; `--hidden` sets
`visible` false; optional `--parent-id` adds `parentId`, with `0` meaning
top-level / omit). Update fetches the current row and `PUT /category/blog/{id}`
with `categoryId`, `title`, `description`, `itemCount`, `order`, `visible`, and
`parentId` only when `--parent-id` was set (`0` sends JSON `null` to clear).
`--parent-id` is validated against the blog list before any write: unknown id,
self-parent, and descendant parents are usage errors (exit 2). Update dry-run
prints supplied fields only and lists the rest in `unchanged_fields` (no
`"unchanged"` placeholders); with `--parent-id` > 0 it issues a read-only list
GET to validate. Delete is `DELETE /category/blog/1/{id}` (type `1` for blog
categories, matching create). The older `DELETE /category/blog/{id}` path
returns HTTP 405 on the live write API. Delete dry-run (and the real delete
guard) fetches the category plus `GET /posts/list?cid=` so `body` reports
`item_count` and `post_ids`; it never sends `DELETE`. Non-empty categories
require `--force` with `--yes`. Server-side fate of member posts on a
non-empty delete is **UNVERIFIED** offline. `--dry-run` is checked before
`--yes`.

Whether the live write API accepts `parentId` on create/update is
**UNVERIFIED** offline (no live write probe; vscode-cnb DTOs omit it). The CLI
still sends `parentId` when `--parent-id` is set so a post-release live check
can confirm. Human `category list` indents children under their parent.

```json
[
  {
    "category_id": 42,
    "title": "Rust",
    "description": "Rust notes",
    "item_count": 3,
    "visible": true,
    "order": 1,
    "parent_id": null
  },
  {
    "category_id": 43,
    "title": "CLI",
    "description": "",
    "item_count": 0,
    "visible": true,
    "order": 1,
    "parent_id": 42
  }
]
```

```json
{
  "category_id": 1536823,
  "title": "Rust",
  "visible": true,
  "description": "",
  "parent_id": null
}
```

## `tag`

`tag` is read-only (`list` only). Rename, merge, or drop a tag by updating each
post's `tags` array with `post update <id> --tag ...` (any `--tag` replaces the
full set). See [architecture.md](architecture.md).

| Command | Success shape |
|---------|----------------|
| `tag list` | Array of `{id,name,use_count,private_use_count,create_time?,is_preset,order?}` |

```json
[
  {
    "id": 1,
    "name": "cli",
    "use_count": 5,
    "private_use_count": 1,
    "create_time": "2026-01-02T03:04:05",
    "is_preset": false,
    "order": 2
  }
]
```

## `image`

| Command | Success shape |
|---------|----------------|
| `image upload <path>` | `{"url":"…"}` |
| upload `--dry-run` | `{"dry_run":true,"method":"POST","target","body"}` (`file_name`, `mime`, `size`; no file bytes) |

Uses `POST /posts/body/images` (multipart field `image`, 120s timeout).
Allowed extensions: `png` / `jpg` / `jpeg` / `gif` / `webp` / `svg`.
Files over **10 MiB** → Usage exit `2`.

```json
{
  "url": "https://img2024.cnblogs.com/blog/…/x.png"
}
```

## `skill`

| Command | Success shape |
|---------|----------------|
| `skill` | Agent guide object (below) |

Read-only self-discovery prompt. No network, no credential reads, no
filesystem writes. Not a publish facade.

```json
{
  "name": "cnblogs",
  "summary": "…",
  "side_effects": {
    "writes_files": false,
    "network": false,
    "reads_credentials": false
  },
  "globals": [{"flag": "--json / -j", "purpose": "…"}],
  "auth": {
    "token_env": "CNBLOGS_TOKEN",
    "token_file": "~/.cnblogs/token",
    "blog_app_env": "CNBLOGS_BLOG_APP",
    "write_api": "https://write.cnblogs.com/api",
    "openapi": "https://api.cnblogs.com/api",
    "write_headers": [
      "Authorization: Bearer <CNBLOGS_TOKEN>",
      "Authorization-Type: pat"
    ]
  },
  "env_vars": [{"name": "CNBLOGS_TOKEN", "role": "credential", "purpose": "…"}],
  "exit_codes": [{"code": 0, "meaning": "success"}],
  "commands": [
    {
      "path": "post create",
      "summary": "…",
      "mutating": true,
      "dry_run": true,
      "needs_yes": false
    }
  ],
  "agent_rules": ["…"],
  "decision_guide": [{"goal": "…", "use": "…", "notes": "…"}]
}
```

## `news` / `fav`

| Command | Success shape |
|---------|----------------|
| `news list` | Array of news items |
| `fav list` | Array of bookmarks |

```json
[
  {
    "id": 813264,
    "title": "…",
    "summary": "…",
    "topic_id": 570,
    "topic_icon": null,
    "view_count": 37,
    "comment_count": 0,
    "digg_count": 2,
    "date_added": "2026-01-20T15:40:00+08:00"
  }
]
```
