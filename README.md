# cnblogs-cli

A hard fork of [cnblogs/cli](https://github.com/cnblogs/cli) for agents: one binary (`cnblogs`), machine-readable output, headless blog operations on [Cnblogs](https://www.cnblogs.com).

This repository stays a GitHub fork. Upstream changes land only as selective cherry-picks (upstream commit SHAs preserved). There is no full upstream sync. The project keeps evolving here unless upstream itself becomes complete enough for agents — then this fork freezes.

## Install

Download a release for your platform from [Releases](https://github.com/tracer-mohist/cnblogs-cli/releases), or build from source:

```sh
git clone https://github.com/tracer-mohist/cnblogs-cli.git
cd cnblogs-cli
cargo build --release --bin cnblogs
# → target/release/cnblogs
```

## Use

```sh
cnblogs --help
```

Authenticate with an OpenAPI personal access token (from
[account tokens](https://account.cnblogs.com/settings/tokens)):

```sh
export CNBLOGS_TOKEN=…          # preferred
# or:
cnblogs user login YOUR_PAT
```

Credentials are stored in `~/.cnblogs/token` (Unix mode `0600`). MetaWeblog
writes use a separate token (`CNBLOGS_METAWEBLOG_TOKEN` or
`cnblogs user login --metaweblog-token …`). The XML-RPC username is often
different from the blog app: set `CNBLOGS_METAWEBLOG_USERNAME` or
`cnblogs user login --metaweblog-username <USERNAME>` (alone or with the
token / PAT). When that name is unset, the CLI falls back to `blog_app`.
The RPC URL still uses `blog_app`. See `cnblogs user --help` and
[docs/architecture.md](docs/architecture.md).

### Publish a Markdown post (MetaWeblog)

**Create** defaults to **draft**; add `--publish` to publish. **Update** keeps
the post's existing publish/draft status unless you pass `--draft`,
`--publish`, or set front matter `draft`. Front matter is a small YAML subset
(`title`, `categories`, `tags`, `draft` only); CLI flags win over front matter.
See [docs/architecture.md](docs/architecture.md).

```sh
export CNBLOGS_METAWEBLOG_TOKEN=…
export CNBLOGS_BLOG_APP=your-blog   # if not already cached via login/status
export CNBLOGS_METAWEBLOG_USERNAME=your-login  # when it differs from the blog app

cnblogs post create ./post.md --dry-run
cnblogs post create ./post.md                  # draft
cnblogs post create ./post.md --publish
printf '%s\n' '---' 'title: from stdin' '---' '' 'body' | cnblogs post create - --dry-run
cnblogs post update 123 ./post.md --title 'New'   # keeps publish status
cnblogs post update 123 ./post.md --draft         # unpublish to draft
cnblogs post delete 123 --dry-run          # no --yes required
cnblogs post delete 123 --yes

cnblogs post list --include-drafts --page-size 20   # MetaWeblog recent (incl. drafts)
cnblogs post show 123 --full                        # MetaWeblog metadata + Markdown
cnblogs post show 123 --comments --page-size 20

cnblogs category list                             # hides [Markdown] system markers
cnblogs category create 'Rust' --dry-run
cnblogs category create 'Rust'

cnblogs image upload ./shot.png --dry-run         # bits shown as "<N bytes>"
cnblogs image upload ./shot.png                   # prints URL

cnblogs post comment list 123 --page-size 20
cnblogs post comment create 123 'thanks!' --dry-run
cnblogs post comment create 123 'thanks!'

cnblogs ing create 'hello' --is-private --dry-run
cnblogs ing create 'hello' --is-private
cnblogs ing replay --id 42 'nice' --dry-run
cnblogs ing delete 42 --dry-run
cnblogs ing delete 42 --yes
cnblogs ing delete 42 --cid 7 --yes
```

## Docs

- [Development](docs/development.md) — mise environment, checks, release
- [Contributing](CONTRIBUTING.md) — fork policy, GitHub Flow, issues and PRs
- [Changelog](CHANGELOG.md)
- [Security](SECURITY.md)

## License

[MIT](LICENSE) © tracer-mohist. Upstream [cnblogs/cli](https://github.com/cnblogs/cli) remains MIT; its original license text is kept unchanged under [`LICENSES/cnblogs/cli/LICENSE`](LICENSES/cnblogs/cli/LICENSE).
