//! Canonical agent guide content and catalogs used by drift tests.

use serde::Serialize;

use crate::shared::config::{ENV_BLOG_APP, ENV_OPENAPI_TOKEN};
use crate::shared::urls::{
    DEFAULT_OPENAPI, DEFAULT_WRITE_API, ENV_OPENAPI_BASE_URL, ENV_WRITE_API_BASE_URL,
};

/// Soft ceiling for the human guide (bytes). Drift/growth beyond this fails CI.
#[cfg(test)]
pub(crate) const MAX_HUMAN_GUIDE_BYTES: usize = 8 * 1024;
/// Soft ceiling for compact `--json` output (bytes).
#[cfg(test)]
pub(crate) const MAX_JSON_GUIDE_BYTES: usize = 12 * 1024;

/// Documented environment variables (names must match shared constants).
pub(crate) const ENV_VARS: &[EnvVarDoc] = &[
    EnvVarDoc {
        name: ENV_OPENAPI_TOKEN,
        role: "credential",
        purpose: "OpenAPI personal access token (preferred over ~/.cnblogs/token)",
    },
    EnvVarDoc {
        name: ENV_BLOG_APP,
        role: "blog_name",
        purpose: "Blog app / blog name when cache blog_app is empty (not a secret)",
    },
    EnvVarDoc {
        name: ENV_OPENAPI_BASE_URL,
        role: "test_override",
        purpose: "Override OpenAPI base URL (tests / child processes only)",
    },
    EnvVarDoc {
        name: ENV_WRITE_API_BASE_URL,
        role: "test_override",
        purpose: "Override write API base URL (tests / child processes only)",
    },
];

/// Process exit codes in the agent contract (panic 101 is unwind, not Error).
pub(crate) const EXIT_CODES: &[ExitCodeDoc] = &[
    ExitCodeDoc {
        code: 0,
        slug: None,
        meaning: "success",
    },
    ExitCodeDoc {
        code: 2,
        slug: Some("usage"),
        meaning: "usage / validation / clap parse failure",
    },
    ExitCodeDoc {
        code: 3,
        slug: Some("auth"),
        meaning: "missing/invalid credentials or HTTP 401/403",
    },
    ExitCodeDoc {
        code: 4,
        slug: Some("not_found"),
        meaning: "resource missing (HTTP 404)",
    },
    ExitCodeDoc {
        code: 5,
        slug: Some("api"),
        meaning: "other HTTP / business API failure",
    },
    ExitCodeDoc {
        code: 6,
        slug: Some("io"),
        meaning: "local I/O, transport, or timeout",
    },
    ExitCodeDoc {
        code: 7,
        slug: Some("decode"),
        meaning: "JSON / HTML / time decode failure",
    },
    ExitCodeDoc {
        code: 101,
        slug: None,
        meaning: "panic (unwind)",
    },
];

/// Visible top-level command names (excluding `help`), kept in clap order.
#[cfg(test)]
pub(crate) const TOP_LEVEL_COMMANDS: &[&str] = &[
    "user", "ing", "post", "category", "tag", "image", "news", "fav", "skill",
];

/// Visible command paths (space-joined) and one-line agent summaries.
///
/// Keep in sync with clap; `skill` drift tests fail when this list diverges.
pub(crate) const COMMAND_ENTRIES: &[CommandEntry] = &[
    CommandEntry {
        path: "user follower",
        summary: "List followers (OpenAPI)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "user following",
        summary: "List following (OpenAPI)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "user login",
        summary: "Write OpenAPI PAT from env/stdin into ~/.cnblogs/token; supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "user logout",
        summary: "Clear ~/.cnblogs/token (env vars untouched); supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "user status",
        summary: "Show auth status; refresh profile when authenticated",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "user token",
        summary: "Print effective OpenAPI token (requires --reveal; prefer user status)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "ing create",
        summary: "Create a status; supports --dry-run and --is-private",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "ing delete",
        summary: "Delete a status or --cid comment; --yes unless --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: true,
    },
    CommandEntry {
        path: "ing list",
        summary: "List statuses (OpenAPI)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "ing replay",
        summary: "Reply to a status; supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "ing show",
        summary: "Show one status; optional --comments",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "post create",
        summary: "Create Markdown post on write API (default draft; --publish; --in-site-candidate)",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "post update",
        summary: "Update post on write API; keeps omitted fields; --in-site-candidate submits",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "post delete",
        summary: "Delete post; --dry-run before --yes",
        mutating: true,
        dry_run: true,
        needs_yes: true,
    },
    CommandEntry {
        path: "post list",
        summary: "List posts (public OpenAPI by blog name, or write API filters; --with-taxonomies)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "post comment list",
        summary: "List post comments (OpenAPI)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "post comment create",
        summary: "Create a post comment; supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "post show",
        summary: "Show post body, --full write metadata, or --comments",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "category list",
        summary: "List blog categories; --site for site presets",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "category create",
        summary: "Create a blog category; optional --parent-id; supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "category update",
        summary: "Update a blog category; optional --parent-id (0 clears); supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "category delete",
        summary: "Delete a category; --dry-run previews posts; --force when non-empty; --yes",
        mutating: true,
        dry_run: true,
        needs_yes: true,
    },
    CommandEntry {
        path: "tag list",
        summary: "List tags (read-only; change tags via post update --tag)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "image upload",
        summary: "Upload a local image on the write API; supports --dry-run",
        mutating: true,
        dry_run: true,
        needs_yes: false,
    },
    CommandEntry {
        path: "news list",
        summary: "List news items (OpenAPI)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "fav list",
        summary: "List favorites (OpenAPI)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
    CommandEntry {
        path: "skill",
        summary: "Print this agent guide (no network, no files, no credentials)",
        mutating: false,
        dry_run: false,
        needs_yes: false,
    },
];

const AGENT_RULES: &[&str] = &[
    "Prefer global --json / -j for machine parsing; success is exit 0 with one JSON value on stdout; failures leave stdout empty and write one JSON error object on stderr.",
    "Authenticate with CNBLOGS_TOKEN (env preferred) or pipe a PAT into cnblogs user login (never on argv). Never print CNBLOGS_TOKEN; user token requires --reveal.",
    "Blog writes use https://write.cnblogs.com/api with Authorization: Bearer <token> and Authorization-Type: pat.",
    "Public reads of another user's blog stay on https://api.cnblogs.com/api where the command says so.",
    "Use --dry-run on mutating write commands before sending; dry-run does no write and redacts secrets as ***. Most dry-runs also skip the network; category delete --dry-run and category create/update --parent-id validation issue read-only GETs and never mutate.",
    "Deletes require --yes unless --dry-run; evaluate --dry-run before --yes. Non-empty category delete also requires --force (server effect on member posts is unverified offline).",
    "post create defaults to draft; pass --publish to publish. post update keeps omitted fields and publish status unless flagged. --description / front matter description sets the post summary (write-API description). --in-site-candidate submits a published post to the homepage candidate area; --site-category-id sets siteCategoryId. post show --full reports in_site_candidate.",
    "This skill command is a read-only prompt only; it is not a publish facade and does not call the network.",
];

const DECISIONS: &[DecisionEntry] = &[
    DecisionEntry {
        goal: "discover CLI surface",
        use_command: "skill",
        notes: "Start here; then use --help on a specific command if needed",
    },
    DecisionEntry {
        goal: "authenticate",
        use_command: "user login / CNBLOGS_TOKEN",
        notes: "user status checks without printing the secret; user token needs --reveal",
    },
    DecisionEntry {
        goal: "create or update a Markdown post",
        use_command: "post create | post update",
        notes: "write API; default create is draft; --description for summary; --in-site-candidate to submit a published post; --dry-run first",
    },
    DecisionEntry {
        goal: "list drafts or search own posts",
        use_command: "post list --include-drafts | --search | --category-id",
        notes: "no blog name uses write API list",
    },
    DecisionEntry {
        goal: "inventory category ids and tags for own posts",
        use_command: "post list --with-taxonomies --include-drafts",
        notes: "adds category_ids/tags per item; one GET /posts/{id} per list row when the list omits them",
    },
    DecisionEntry {
        goal: "read full post Markdown including drafts",
        use_command: "post show <id> --full",
        notes: "write API GET /posts/{id}; JSON includes description, auto_description, in_site_candidate, my_config",
    },
    DecisionEntry {
        goal: "manage categories",
        use_command: "category list | create | update | delete",
        notes: "write API; deletes need --yes",
    },
    DecisionEntry {
        goal: "list or rename tags",
        use_command: "tag list | post update <id> --tag ...",
        notes: "no blog-wide tag CRUD; any --tag replaces the full set; --dry-run first",
    },
    DecisionEntry {
        goal: "upload an image",
        use_command: "image upload <path>",
        notes: "write API multipart; --dry-run supported",
    },
    DecisionEntry {
        goal: "post a short status (ing)",
        use_command: "ing create | ing replay | ing delete",
        notes: "OpenAPI statuses; deletes need --yes",
    },
];

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct EnvVarDoc {
    pub(crate) name: &'static str,
    pub(crate) role: &'static str,
    pub(crate) purpose: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct ExitCodeDoc {
    pub(crate) code: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slug: Option<&'static str>,
    pub(crate) meaning: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct CommandEntry {
    pub(crate) path: &'static str,
    pub(crate) summary: &'static str,
    pub(crate) mutating: bool,
    pub(crate) dry_run: bool,
    pub(crate) needs_yes: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct DecisionEntry {
    pub(crate) goal: &'static str,
    #[serde(rename = "use")]
    pub(crate) use_command: &'static str,
    pub(crate) notes: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct SkillDocument {
    pub(crate) name: &'static str,
    pub(crate) summary: &'static str,
    pub(crate) side_effects: SideEffects,
    pub(crate) globals: &'static [GlobalFlag],
    pub(crate) auth: AuthDoc,
    pub(crate) env_vars: &'static [EnvVarDoc],
    pub(crate) exit_codes: &'static [ExitCodeDoc],
    pub(crate) commands: &'static [CommandEntry],
    pub(crate) agent_rules: &'static [&'static str],
    pub(crate) decision_guide: &'static [DecisionEntry],
}

#[derive(Debug, Serialize)]
pub(crate) struct SideEffects {
    pub(crate) writes_files: bool,
    pub(crate) network: bool,
    pub(crate) reads_credentials: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct GlobalFlag {
    pub(crate) flag: &'static str,
    pub(crate) purpose: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct AuthDoc {
    pub(crate) token_env: &'static str,
    pub(crate) token_file: &'static str,
    pub(crate) blog_app_env: &'static str,
    pub(crate) write_api: &'static str,
    pub(crate) openapi: &'static str,
    pub(crate) write_headers: &'static [&'static str],
}

const GLOBALS: &[GlobalFlag] = &[
    GlobalFlag {
        flag: "--json / -j",
        purpose: "Machine-readable JSON on stdout; errors as JSON on stderr",
    },
    GlobalFlag {
        flag: "--verbose / -v",
        purpose: "Verbose logging on stderr",
    },
];

/// Stable JSON document for `cnblogs skill --json`.
pub(crate) fn document() -> SkillDocument {
    SkillDocument {
        name: "cnblogs",
        summary: "Headless, agent-first CLI for Cnblogs. skill prints this guide only.",
        side_effects: SideEffects {
            writes_files: false,
            network: false,
            reads_credentials: false,
        },
        globals: GLOBALS,
        auth: AuthDoc {
            token_env: ENV_OPENAPI_TOKEN,
            token_file: "~/.cnblogs/token",
            blog_app_env: ENV_BLOG_APP,
            write_api: DEFAULT_WRITE_API,
            openapi: DEFAULT_OPENAPI,
            write_headers: &[
                "Authorization: Bearer <CNBLOGS_TOKEN>",
                "Authorization-Type: pat",
            ],
        },
        env_vars: ENV_VARS,
        exit_codes: EXIT_CODES,
        commands: COMMAND_ENTRIES,
        agent_rules: AGENT_RULES,
        decision_guide: DECISIONS,
    }
}

/// Concise human-readable guide for stdout.
pub(crate) fn render_text() -> String {
    use std::fmt::Write as _;

    // Writing into `String` cannot fail; avoid expect/unwrap for clippy.
    fn push(out: &mut String, args: std::fmt::Arguments<'_>) {
        out.write_fmt(args).unwrap_or(());
    }

    let mut out = String::new();
    out.push_str("cnblogs skill - agent self-discovery guide\n");
    out.push_str("(read-only: no network, no files, no credentials)\n\n");

    out.push_str("## Contract\n");
    out.push_str("- Global --json / -j: success = exit 0 + one JSON value on stdout;\n");
    out.push_str("  failure = empty stdout + one JSON error on stderr.\n");
    out.push_str(
        "- Exit codes: 0 ok; 2 usage; 3 auth; 4 not_found; 5 api; 6 io; 7 decode; 101 panic.\n",
    );
    out.push_str(
        "- Credential: CNBLOGS_TOKEN (env > ~/.cnblogs/token). Blog name: CNBLOGS_BLOG_APP.\n",
    );
    push(
        &mut out,
        format_args!("- Write API: {DEFAULT_WRITE_API} with Bearer + Authorization-Type: pat.\n"),
    );
    push(
        &mut out,
        format_args!("- Public OpenAPI: {DEFAULT_OPENAPI}.\n"),
    );
    out.push_str("- Mutating writes: prefer --dry-run first. Deletes: --yes (after --dry-run).\n");
    out.push_str("- Never print CNBLOGS_TOKEN. skill is not a publish facade.\n\n");

    out.push_str("## Decision guide\n");
    for decision in DECISIONS {
        push(
            &mut out,
            format_args!(
                "- {goal}: `{cmd}` - {notes}\n",
                goal = decision.goal,
                cmd = decision.use_command,
                notes = decision.notes
            ),
        );
    }
    out.push('\n');

    out.push_str("## Commands\n");
    for entry in COMMAND_ENTRIES {
        let mut flags = Vec::new();
        if entry.dry_run {
            flags.push("--dry-run");
        }
        if entry.needs_yes {
            flags.push("--yes");
        }
        if entry.mutating && flags.is_empty() {
            flags.push("mutating");
        }
        if flags.is_empty() {
            push(
                &mut out,
                format_args!("- {} - {}\n", entry.path, entry.summary),
            );
        } else {
            push(
                &mut out,
                format_args!(
                    "- {} - {} [{}]\n",
                    entry.path,
                    entry.summary,
                    flags.join(", ")
                ),
            );
        }
    }
    out.push('\n');

    out.push_str("## Agent rules\n");
    for rule in AGENT_RULES {
        push(&mut out, format_args!("- {rule}\n"));
    }
    out.push('\n');

    out.push_str("## Env vars\n");
    for env in ENV_VARS {
        push(
            &mut out,
            format_args!("- {} ({}) - {}\n", env.name, env.role, env.purpose),
        );
    }
    out.push('\n');

    out.push_str(
        "Use `cnblogs <command> --help` for flags. Prefer `cnblogs skill --json` when parsing.\n",
    );
    out
}
