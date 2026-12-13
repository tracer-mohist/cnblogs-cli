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
| `user login <token>` | `UserInfo` object |
| `user login --metaweblog-token <T>` | `{"metaweblog_token_saved":true}` |
| `user login --metaweblog-username <U>` | `{"metaweblog_username_saved":true}` |
| `user login` with both MetaWeblog flags | `{"metaweblog_token_saved":true,"metaweblog_username_saved":true}` |
| `user status` | Auth status object (below) |
| `user token` | `{"token":"...","token_source":"env\|file"}` |
| `user logout` | `{"logged_out":true}` (file cleared; env vars unchanged) |
| `user follower` / `user following` | Page object (API has `total_count`) |

OpenAPI PAT resolution: `CNBLOGS_TOKEN` > `~/.cnblogs/token`. Missing OpenAPI
credentials for commands that need them → Auth (exit `3`) naming
`CNBLOGS_TOKEN`. MetaWeblog token: `CNBLOGS_METAWEBLOG_TOKEN` > file field
`metaweblog_token`. MetaWeblog XML-RPC username (not a secret): non-empty
`CNBLOGS_METAWEBLOG_USERNAME`, else non-empty file field `metaweblog_username`,
else `blog_app`. The endpoint path stays `{metaweblog_base}/{blog_app}`.
Blog app: cache `blog_app` > `CNBLOGS_BLOG_APP`. Login flags that are omitted
do not clear the stored token or username. `user status` adds
`metaweblog_username` only when that name is configured.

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

When a MetaWeblog username is configured, the same object also includes
`"metaweblog_username":"login-name"`. Other fields are unchanged.

`user status` when not authenticated (exit `0`):

```json
{
  "authenticated": false,
  "token_source": "none"
}
```

Unauthenticated status also includes `metaweblog_username` when that name is
configured, and omits it otherwise.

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
| `post list` | Array of OpenAPI posts |
| `post list --include-drafts` | Array of MetaWeblog recent posts (`id`,`title`,`published`,`categories`,`tags?`,`date_created?`,`url?`) |
| `post show <id>` | `{"id":…,"markdown":"…"}` |
| `post show <id> --full` | Full MetaWeblog post (`id`,`title`,`published`,`categories`,`tags?`,`date_created?`,`url?`,`markdown`) |
| `post show <id> --comments` | Same as `post comment list` (comment array) |
| `post create <file.md\|-> …` | `{"id":…,"published":bool}` (`-` = stdin) |
| `post update <id> <file.md\|-> …` | `{"id":…,"published":bool}` (`-` = stdin) |
| `post delete <id> --yes` | `{"id":…,"deleted":true}` |
| `post delete <id> --dry-run` | `{"dry_run":true,"method":"blogger.deletePost","target","body"}` (`--yes` not required; `body.username` is the resolved XML-RPC username; `body.password` is `***`) |
| `post comment list <id> …` | Array of comments (API has no `total_count`) |
| `post comment create <id> <body> …` | `{"id":…}` when API returns an id; else `{"created":true}` |
| `post comment create --dry-run` | `{"dry_run":true,"method":"POST","target","body"}` |
| `post replay …` | Deprecated alias of `comment create` (same JSON); removed next minor |
| write `--dry-run` | `{"dry_run":true,"method","target","body"}` (secrets → `***`) |

Create/update use MetaWeblog. **Create** defaults to draft (`published: false`)
unless `--publish` (or front matter `draft: false`). **Update** keeps the
existing publish status when unspecified (resolved via `getPost`); dry-run
shows `body.publish` as `"unchanged"` in that case. Delete without `--yes`
and without `--dry-run` → Usage exit `2`. `--dry-run` is checked first, so
`post delete --dry-run` succeeds without `--yes` and performs no request.
Front matter is a YAML subset: `title`, `categories`, `tags`,
`draft` only (see architecture docs). File path `-` reads Markdown from stdin.

`post list` defaults to OpenAPI (published posts). `--include-drafts` switches
to `metaWeblog.getRecentPosts` (`--page-size` → `numberOfPosts`) so drafts
created via MetaWeblog are visible. `post show --full` uses `metaWeblog.getPost`
(works for drafts; HTML bodies are converted to Markdown unless `[Markdown]`).
`post show --comments` lists comments via OpenAPI (same shape as
`post comment list`). Default `post show` reads `GET /api/blogposts/{id}/body`.
HTTP 200 with an empty body or JSON `null` is a missing post: exit `4`,
stdout empty, stderr `{"error":{"code":"not_found","message":"post {id} not found"}}`.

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
[
  {
    "id": 42,
    "title": "Draft note",
    "published": false,
    "categories": ["Rust"],
    "tags": ["cli"],
    "date_created": "2026-01-02T03:04:05+08:00",
    "url": "https://www.cnblogs.com/ada/p/42"
  }
]
```

```json
{
  "id": 42,
  "title": "Draft note",
  "published": false,
  "categories": ["Rust"],
  "tags": ["cli"],
  "date_created": "2026-01-02T03:04:05+08:00",
  "url": "https://www.cnblogs.com/ada/p/42",
  "markdown": "# Draft note\n\nBody…"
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
| `category list` | Array of `{"title":…,"id"?,"description"?}` |
| `category create <name> …` | `{"id":…,"title":…}` |
| create `--dry-run` | `{"dry_run":true,"method","target","body"}` (secrets → `***`) |

Uses MetaWeblog. List drops system markers such as `[Markdown]` and
`[发布至博客园首页]` (they are post flags, not user categories).

```json
[
  {
    "title": "[随笔分类]Rust",
    "id": 42,
    "description": "Rust notes"
  }
]
```

```json
{
  "id": 1536823,
  "title": "Rust"
}
```

## `image`

| Command | Success shape |
|---------|----------------|
| `image upload <path>` | `{"url":"…"}` |
| upload `--dry-run` | `{"dry_run":true,"method","target","body"}` (secrets → `***`; `body.file.bits` is `"<N bytes>"`, not base64) |

Uses `metaWeblog.newMediaObject`. Allowed extensions: `png` / `jpg` /
`jpeg` / `gif` / `webp` / `svg`. Files over **10 MiB** → Usage exit `2`
(client guard matching the commonly reported Cnblogs single-image limit).

```json
{
  "url": "https://img2024.cnblogs.com/blog/…/x.png"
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
