//! Drift tests: skill catalogs must match clap, env constants, and exit codes.

use std::collections::BTreeSet;

use clap::{Command, CommandFactory};

use crate::cli::Cli;
use crate::shared::config::{ENV_BLOG_APP, ENV_OPENAPI_TOKEN};
use crate::shared::error::Error;
use crate::shared::urls::{ENV_OPENAPI_BASE_URL, ENV_WRITE_API_BASE_URL};
use crate::skill::guide::{
    COMMAND_ENTRIES, ENV_VARS, EXIT_CODES, MAX_HUMAN_GUIDE_BYTES, MAX_JSON_GUIDE_BYTES,
    TOP_LEVEL_COMMANDS, document,
};

#[test]
fn top_level_commands_match_clap() {
    let clap_names: BTreeSet<String> = Cli::command()
        .get_subcommands()
        .filter(|cmd| !cmd.is_hide_set())
        .map(|cmd| cmd.get_name().to_owned())
        .collect();
    let catalog: BTreeSet<String> = TOP_LEVEL_COMMANDS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    assert_eq!(
        catalog, clap_names,
        "skill TOP_LEVEL_COMMANDS drifted from clap"
    );
}

#[test]
fn command_paths_match_visible_clap_leaves() {
    let mut clap_paths = BTreeSet::new();
    collect_leaf_paths(&Cli::command(), &mut Vec::new(), &mut clap_paths);
    let catalog: BTreeSet<String> = COMMAND_ENTRIES
        .iter()
        .map(|entry| entry.path.to_owned())
        .collect();
    assert_eq!(
        catalog, clap_paths,
        "skill COMMAND_ENTRIES drifted from visible clap leaf paths"
    );
}

#[test]
fn env_vars_match_shared_constants() {
    let names: BTreeSet<&str> = ENV_VARS.iter().map(|env| env.name).collect();
    let expected: BTreeSet<&str> = [
        ENV_OPENAPI_TOKEN,
        ENV_BLOG_APP,
        ENV_OPENAPI_BASE_URL,
        ENV_WRITE_API_BASE_URL,
    ]
    .into_iter()
    .collect();
    assert_eq!(names, expected);
}

#[test]
fn exit_codes_match_error_contract() {
    let by_code: BTreeSet<u8> = EXIT_CODES.iter().map(|row| row.code).collect();
    assert!(by_code.contains(&0));
    assert!(by_code.contains(&101));
    assert_eq!(
        EXIT_CODES
            .iter()
            .find(|row| row.code == 2)
            .and_then(|row| row.slug),
        Some("usage")
    );
    assert_eq!(Error::Usage("x".into()).exit_code(), 2);
    assert_eq!(Error::Auth("x".into()).exit_code(), 3);
    assert_eq!(Error::NotFound("x".into()).exit_code(), 4);
    assert_eq!(
        Error::Api {
            message: "x".into(),
            status: Some(400),
        }
        .exit_code(),
        5
    );
    assert_eq!(Error::Io("x".into()).exit_code(), 6);
    assert_eq!(Error::Decode("x".into()).exit_code(), 7);

    for row in EXIT_CODES {
        if let Some(slug) = row.slug {
            let code = match slug {
                "usage" => Error::Usage("x".into()).exit_code(),
                "auth" => Error::Auth("x".into()).exit_code(),
                "not_found" => Error::NotFound("x".into()).exit_code(),
                "api" => Error::Api {
                    message: "x".into(),
                    status: None,
                }
                .exit_code(),
                "io" => Error::Io("x".into()).exit_code(),
                "decode" => Error::Decode("x".into()).exit_code(),
                other => panic!("unexpected exit slug {other}"),
            };
            assert_eq!(code, row.code, "exit catalog slug {slug}");
        }
    }
}

#[test]
fn guide_is_vendor_neutral_and_ascii() {
    let text = crate::skill::render_text();
    let json = serde_json::to_string(&document()).expect("serialize skill json");
    for forbidden in [".cursor/", ".claude/", "SKILL.md", "cnblogs-skills"] {
        assert!(
            !text.contains(forbidden),
            "human skill output must not mention {forbidden}"
        );
        assert!(
            !json.contains(forbidden),
            "json skill output must not mention {forbidden}"
        );
    }
    assert!(text.is_ascii(), "human skill output must be ASCII");
    assert!(json.is_ascii(), "json skill output must be ASCII");
}

#[test]
fn guide_output_stays_bounded() {
    let text = crate::skill::render_text();
    let json = serde_json::to_string(&document()).expect("serialize skill json");
    assert!(
        text.len() <= MAX_HUMAN_GUIDE_BYTES,
        "human skill guide is {} bytes; max is {MAX_HUMAN_GUIDE_BYTES}",
        text.len()
    );
    assert!(
        json.len() <= MAX_JSON_GUIDE_BYTES,
        "json skill guide is {} bytes; max is {MAX_JSON_GUIDE_BYTES}",
        json.len()
    );
}

#[test]
fn skill_is_leaf_with_no_facade_verbs() {
    let root = Cli::command();
    let skill = root
        .find_subcommand("skill")
        .expect("skill subcommand exists");
    let nested: Vec<&str> = skill
        .get_subcommands()
        .filter(|child| !child.is_hide_set() && child.get_name() != "help")
        .map(Command::get_name)
        .collect();
    assert!(
        nested.is_empty(),
        "skill must be a leaf prompt, found nested: {nested:?}"
    );
    for forbidden in [
        "check",
        "list",
        "get",
        "publish",
        "update",
        "delete",
        "categories",
        "upload",
    ] {
        assert!(
            skill.find_subcommand(forbidden).is_none(),
            "rejected skill facade verb present: {forbidden}"
        );
    }
}

#[test]
fn json_document_side_effects_are_false() {
    let doc = document();
    assert!(!doc.side_effects.writes_files);
    assert!(!doc.side_effects.network);
    assert!(!doc.side_effects.reads_credentials);
}

fn collect_leaf_paths(cmd: &Command, prefix: &mut Vec<String>, out: &mut BTreeSet<String>) {
    let visible: Vec<&Command> = cmd
        .get_subcommands()
        .filter(|child| !child.is_hide_set())
        .collect();
    if visible.is_empty() {
        if !prefix.is_empty() {
            out.insert(prefix.join(" "));
        }
        return;
    }
    for child in visible {
        // clap's synthetic `help` subcommand is not part of the CLI surface catalog.
        if child.get_name() == "help" {
            continue;
        }
        prefix.push(child.get_name().to_owned());
        collect_leaf_paths(child, prefix, out);
        prefix.pop();
    }
}
