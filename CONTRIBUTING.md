# Contributing

Thanks for helping improve **cnblogs-cli** (`tracer-mohist/cnblogs-cli`).

By participating, you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Humans and agents follow the same collaboration model.

## Hard fork and upstream

This repository is a hard fork of [cnblogs/cli](https://github.com/cnblogs/cli) and keeps that GitHub fork relationship.

- Take upstream changes **only** with `git cherry-pick -x <upstream-sha>` so the upstream commit SHA is recorded.
- Do **not** fully sync or merge upstream as a whole.
- Keep developing independently here unless upstream becomes complete enough for headless agent blog operations (readable code, the needed write paths, and related quality). Only then freeze this fork.

Project MIT text is in [LICENSE](LICENSE). Upstream’s original MIT text is unchanged in [`LICENSES/cnblogs/cli/LICENSE`](LICENSES/cnblogs/cli/LICENSE). See [LICENSES/AGENTS.md](LICENSES/AGENTS.md) for how third-party licenses are kept.

## Public interface and SemVer

From `1.0.0`, this project follows SemVer: breaking changes bump the major version, compatible features bump minor, and fixes bump patch.

The public interface for SemVer is:

- CLI commands and their flags/arguments
- `--json` output shape
- Process exit codes
- Credential path (`~/.cnblogs/token`) and env overrides (`CNBLOGS_TOKEN`,
  `CNBLOGS_BLOG_APP`, `CNBLOGS_OPENAPI_BASE_URL`, `CNBLOGS_WRITE_API_BASE_URL`)

SemVer bumps and changelog sections are prepared by release-plz on a release PR
(from Conventional Commit titles). See [docs/development.md](docs/development.md).

## Collaboration model

Three levels of responsibility stay distinct. Do not conflate them.

| Level | Responsibility |
|-------|----------------|
| **Issue** | Engineering **proposition**: problem or condition, expected state, verifiable acceptance criteria. Problem space only; do not lock the implementation. |
| **Pull Request** | Independently reviewable **change unit**: objective, scope, plan, actual modifications, verification evidence. May contain multiple commits. Need not resolve an entire Issue. |
| **Commit** | Atomic **logical step** inside a change unit. Prefer Conventional Commits for commit subjects (below). |

Operational rules:

- One Issue does **not** require exactly one PR; one PR does **not** require exactly one commit.
- Link Issues from PRs for context.
- Issue type (**Feature** / **Bug** / **Maintenance**) classifies the proposition. It is **not** a SemVer signal.

## Contribution norms

Humans and agents follow these norms:

- Use [mise](https://mise.jdx.dev), not `make`. `mise run check` is the single local and CI verification entry.
- Do not use `git commit --no-verify` or otherwise skip hooks or weaken the check gate.
- Agents must not merge their own pull requests.
- Use `Closes` / `Fixes` only when the pull request meets every acceptance criterion of the linked Issue.
- Repository docs describe the current state only.

## Development setup

Tooling is documented in [docs/development.md](docs/development.md).

```sh
mise install --locked
mise run check
```

Fix source or tests instead of skipping the gate.

## Issues

Use the templates under `.github/ISSUE_TEMPLATE/`:

- **Feature** — new capability or behavior proposition
- **Bug** — incorrect behavior relative to an expected state
- **Maintenance** — upkeep, chore, or non-functional condition

Blank issues are disabled; pick a template. Security vulnerabilities: see [SECURITY.md](SECURITY.md) (private report only).

## Pull requests and GitHub Flow

Only `main` and short-lived topic branches. Prefer **squash merge** onto `main`.
The squash commit message is the **PR title**, so PR titles must use Conventional
Commits. CI checks the title on open/edit/synchronize; that title is what
release-plz reads. Put breaking changes in the title with `!` (for example
`feat!: …`).

1. Branch from up-to-date `main`.
2. Keep a coherent, independently reviewable scope; large work may be several PRs.
3. Run `mise run check` before opening the PR.
4. Fill out [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md).
5. Link related Issues (see Contribution norms for when to use `Closes` / `Fixes`).

## Commit messages (Conventional Commits)

Prefer [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) `1.0.0` for commit subjects (and for PR titles, which become the squash message):

```text
<type>[optional scope]: <description>

[optional body]

[optional footer(s)]
```

Common types: `feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `ci`, `build`, `perf`, `style`.

Breaking changes: add `!` after the type/scope and/or a `BREAKING CHANGE:` footer. Past history is not rewritten.

## Changelog and versioning

- [CHANGELOG.md](CHANGELOG.md) follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
- Day to day you usually do not hand-edit Unreleased; the release PR generates a
  new version section from Conventional Commits. Fix inaccurate wording in that
  release PR before merge. Existing history (including `0.3.0`) stays as-is.
- GitHub Release notes come from the matching CHANGELOG section at publish time.

## License

Contributions are licensed under the [MIT License](LICENSE).
