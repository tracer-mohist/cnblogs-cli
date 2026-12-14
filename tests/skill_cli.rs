//! Integration: `cnblogs skill` is side-effect free and JSON-stable.

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration test crate root is the test module"
)]

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_home(label: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "cnblogs-skill-{label}-{}-{}",
        std::process::id(),
        nanos
    ));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("temp HOME");
    dir
}

#[test]
fn skill_prints_guide_without_touching_home() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = unique_home("text");

    let output = Command::new(bin)
        .args(["skill"])
        .env("HOME", &home)
        .env_remove("CNBLOGS_TOKEN")
        .env_remove("CNBLOGS_BLOG_APP")
        .env_remove("CNBLOGS_OPENAPI_BASE_URL")
        .env_remove("CNBLOGS_WRITE_API_BASE_URL")
        .output()
        .expect("spawn cnblogs skill");

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cnblogs skill"));
    assert!(stdout.contains("CNBLOGS_TOKEN"));
    assert!(stdout.contains("post create"));
    assert!(!stdout.contains(".cursor/"));
    assert!(!stdout.contains(".claude/"));

    let mut entries = fs::read_dir(&home)
        .expect("read HOME")
        .collect::<Result<Vec<_>, _>>()
        .expect("list HOME");
    entries.sort_by_key(fs::DirEntry::file_name);
    assert!(
        entries.is_empty(),
        "skill must not create files under HOME; found {entries:?}"
    );
    drop(fs::remove_dir_all(&home));
}

#[test]
fn skill_json_is_stable_object() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = unique_home("json");

    let output = Command::new(bin)
        .args(["--json", "skill"])
        .env("HOME", &home)
        .env_remove("CNBLOGS_TOKEN")
        .env_remove("CNBLOGS_BLOG_APP")
        .env_remove("CNBLOGS_OPENAPI_BASE_URL")
        .env_remove("CNBLOGS_WRITE_API_BASE_URL")
        .output()
        .expect("spawn cnblogs skill --json");

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty() || !output.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout must be JSON");
    assert_eq!(value["name"], "cnblogs");
    assert_eq!(value["side_effects"]["writes_files"], false);
    assert_eq!(value["side_effects"]["network"], false);
    assert_eq!(value["side_effects"]["reads_credentials"], false);
    assert!(value["commands"].as_array().is_some_and(|a| !a.is_empty()));
    assert!(value["env_vars"].as_array().is_some_and(|a| !a.is_empty()));
    assert!(
        value["exit_codes"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert!(
        value["commands"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cmd| cmd["path"] == "skill")
    );
    drop(fs::remove_dir_all(&home));
}
