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
cnblogs skill          # agent self-discovery guide (no network)
cnblogs skill --json
cnblogs --help
```

Authenticate with an OpenAPI personal access token (from
[account tokens](https://account.cnblogs.com/settings/tokens)):

```sh
export CNBLOGS_TOKEN=…          # preferred
# or copy env/stdin into ~/.cnblogs/token (never pass the secret on argv):
cnblogs user login
printf '%s' "$CNBLOGS_TOKEN" | cnblogs user login
cnblogs user login --dry-run    # no network / no write; token redacted
```

Credentials are stored in `~/.cnblogs/token` (Unix mode `0600`). The same
`CNBLOGS_TOKEN` authorizes `https://write.cnblogs.com/api` (`Authorization:
Bearer` and `Authorization-Type: pat`). Unknown keys already in that file are
ignored. See `cnblogs user --help` and
[docs/architecture.md](docs/architecture.md).

### Publish a Markdown post

**Create** defaults to **draft**; add `--publish` to publish. **Update** keeps
omitted fields, including the body when you pass only metadata flags, and keeps
publish status unless you pass `--draft`, `--publish`, or set front matter
`draft`. Front matter is a small YAML subset (`title`, `categories`, `tags`,
`draft` only); CLI flags win over front matter. Category names are resolved to
ids. `--dry-run` prints the request and does not call the network.
See [docs/architecture.md](docs/architecture.md).

```sh
export CNBLOGS_BLOG_APP=your-blog   # public OpenAPI reads, if not cached

cnblogs post create ./post.md --dry-run
cnblogs post create ./post.md                  # draft
cnblogs post create ./post.md --publish --category-id 3 --tag cli
printf '%s\n' '---' 'title: from stdin' '---' '' 'body' | cnblogs post create - --dry-run
cnblogs post update 123 --title 'New'             # keeps body and publish status
cnblogs post update 123 --description 'Summary'   # set/clear post summary
cnblogs post update 123 --in-site-candidate       # submit published post to homepage candidates
cnblogs post update 123 --in-site-candidate --site-category-id 12 --dry-run
cnblogs post update 123 ./post.md --draft
cnblogs post delete 123 --dry-run                 # no --yes required
cnblogs post delete 123 --yes

cnblogs post list --include-drafts --page-size 20
cnblogs post list --with-taxonomies --page-size 100   # id + category_ids + tags
cnblogs post list --search rust --category-id 3
cnblogs post list your-blog                       # another user's public posts
cnblogs post show 123 --full                      # raw Markdown + metadata + description
cnblogs post show 123 --comments --page-size 20

cnblogs category list
cnblogs category list --site
cnblogs category create 'Rust' --description 'notes' --dry-run
cnblogs category update 3 --title 'New name'
cnblogs category delete 3 --dry-run               # preview item_count + post_ids (GETs only)
cnblogs category delete 3 --yes                   # empty categories
cnblogs category delete 3 --yes --force           # required when item_count > 0

cnblogs tag list
# Tags are managed only through posts (no blog-wide rename/merge/delete).
# Any --tag replaces the full tag set; omit --tag to leave tags unchanged.
cnblogs --json post show 123 --full                 # read current tags
cnblogs post update 123 --tag newname --tag other --dry-run
cnblogs post update 123 --tag newname --tag other   # rename/merge on that post

cnblogs image upload ./shot.png --dry-run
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
