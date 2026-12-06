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

Put a personal access token in `~/.cnblogs/token` (see `cnblogs --help` for commands).

## Docs

- [Development](docs/development.md) — mise environment, checks, release
- [Contributing](CONTRIBUTING.md) — fork policy, GitHub Flow, issues and PRs
- [Changelog](CHANGELOG.md)
- [Security](SECURITY.md)

## License

[MIT](LICENSE) © tracer-mohist. Upstream [cnblogs/cli](https://github.com/cnblogs/cli) remains MIT; its original license text is kept unchanged under [`LICENSES/cnblogs/cli/LICENSE`](LICENSES/cnblogs/cli/LICENSE).
