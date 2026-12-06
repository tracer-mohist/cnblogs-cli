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
`cnblogs user login --metaweblog-token …`). See `cnblogs user --help` and
[docs/architecture.md](docs/architecture.md).

### Publish a Markdown post (MetaWeblog)

Posts default to **draft**. Add `--publish` to publish. Front matter is a
small YAML subset (`title`, `categories`, `tags`, `draft` only); CLI flags
win over front matter. See [docs/architecture.md](docs/architecture.md).

```sh
export CNBLOGS_METAWEBLOG_TOKEN=…
export CNBLOGS_BLOG_APP=your-blog   # if not already cached via login/status

cnblogs post create ./post.md --dry-run
cnblogs post create ./post.md                  # draft
cnblogs post create ./post.md --publish
cnblogs post update 123 ./post.md --title 'New'
cnblogs post delete 123 --yes
```

## Docs

- [Development](docs/development.md) — mise environment, checks, release
- [Contributing](CONTRIBUTING.md) — fork policy, GitHub Flow, issues and PRs
- [Changelog](CHANGELOG.md)
- [Security](SECURITY.md)

## License

[MIT](LICENSE) © tracer-mohist. Upstream [cnblogs/cli](https://github.com/cnblogs/cli) remains MIT; its original license text is kept unchanged under [`LICENSES/cnblogs/cli/LICENSE`](LICENSES/cnblogs/cli/LICENSE).
