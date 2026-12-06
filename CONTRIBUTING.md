# Contributing

Thanks for helping improve **cnblogs-cli** (`tracer-mohist/cnblogs-cli`).

By participating, you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Humans and agents follow the same collaboration model.

## Hard fork and upstream

This repository is a hard fork of [cnblogs/cli](https://github.com/cnblogs/cli) and keeps that GitHub fork relationship.

- Take upstream changes **only** as selective cherry-picks. Preserve the upstream commit SHA in the cherry-pick metadata.
- Do **not** fully sync or merge upstream as a whole.
- Keep developing independently here unless upstream becomes complete enough for headless agent blog operations (readable code, the needed write paths, and related quality). Only then freeze this fork.

Project MIT text is in [LICENSE](LICENSE). Upstream’s original MIT text is unchanged in [`LICENSES/cnblogs-cli-MIT.txt`](LICENSES/cnblogs-cli-MIT.txt).

## Collaboration model

Three levels of responsibility stay distinct. Do not conflate them.

| Level | Responsibility |
|-------|----------------|
| **Issue** | Engineering **proposition**: problem or condition, expected state, verifiable acceptance criteria. Problem space only; do not lock the implementation. |
| **Pull Request** | Independently reviewable **change unit**: objective, scope, plan, actual modifications, verification evidence. May contain multiple commits. Need not resolve an entire Issue. |
| **Commit** | Atomic **logical step** inside a change unit. Message style is Conventional Commits (below). |

Operational rules:

- One Issue does **not** require exactly one PR; one PR does **not** require exactly one commit.
- Link Issues from PRs for context. Use `Closes` / `Fixes` only when that PR fully meets the Issue’s acceptance criteria.
- Issue type (**Feature** / **Bug** / **Maintenance**) classifies the proposition. It is **not** a SemVer signal.
- SemVer follows the compatibility impact of the delivered change when cutting a release. Bump `Cargo.toml` first, then tag a matching `vMAJOR.MINOR.PATCH`. See [docs/development.md](docs/development.md).

## Development setup

Tooling and the single check entry are documented in [docs/development.md](docs/development.md).

```sh
mise install --locked
mise run check
```

Do not skip the gate or weaken CI to go green. Fix source or tests instead.

## Issues

Use the templates under `.github/ISSUE_TEMPLATE/`:

- **Feature** — new capability or behavior proposition
- **Bug** — incorrect behavior relative to an expected state
- **Maintenance** — upkeep, chore, or non-functional condition

Blank issues are disabled; pick a template. Security vulnerabilities: see [SECURITY.md](SECURITY.md) (private report only).

## Pull requests and GitHub Flow

Only `main` and short-lived topic branches. Prefer **squash merge** onto `main`. PR titles use Conventional Commits (same shape as commit subjects below).

1. Branch from up-to-date `main`.
2. Keep a coherent, independently reviewable scope; large work may be several PRs.
3. Run `mise run check` before opening the PR.
4. Fill out [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md).
5. Link related Issues; close an Issue only when its acceptance criteria are met.

## Commit messages (Conventional Commits)

New commits **must** follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) `1.0.0`:

```text
<type>[optional scope]: <description>

[optional body]

[optional footer(s)]
```

Common types: `feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `ci`, `build`, `perf`, `style`.

Breaking changes: add `!` after the type/scope and/or a `BREAKING CHANGE:` footer. Past history is not rewritten; only new commits need this format.

Pull request titles on this repository are linted the same way.

## Changelog and versioning

- User-visible changes belong in [CHANGELOG.md](CHANGELOG.md) ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/)).
- Releases use [Semantic Versioning](https://semver.org/) tags `vMAJOR.MINOR.PATCH`. See [docs/development.md](docs/development.md).
- Do not invent release history. Record work under **Unreleased**, then move items into a dated section when cutting a tag.

## License

Contributions are licensed under the [MIT License](LICENSE).
