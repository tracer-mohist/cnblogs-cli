//! Integration: `--json` error contract (empty stdout, JSON stderr, exit codes).

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration test crate root is the test module"
)]

use std::process::Command;

#[test]
fn json_status_unauthenticated_is_authenticated_false() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = std::env::temp_dir().join(format!(
        "cnblogs-status-home-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    drop(std::fs::remove_dir_all(&home));
    std::fs::create_dir_all(&home).expect("temp home");

    let output = Command::new(bin)
        .args(["--json", "user", "status"])
        .env("HOME", &home)
        .env_remove("CNBLOGS_TOKEN")
        .env_remove("CNBLOGS_METAWEBLOG_TOKEN")
        .env_remove("CNBLOGS_METAWEBLOG_USERNAME")
        .env_remove("CNBLOGS_BLOG_APP")
        .output()
        .expect("spawn cnblogs");

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout must be JSON");
    assert_eq!(value["authenticated"], false);
    assert_eq!(value["token_source"], "none");
    drop(std::fs::remove_dir_all(&home));
}

#[test]
fn post_delete_without_yes_is_usage_exit_2() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = std::env::temp_dir().join(format!(
        "cnblogs-delete-home-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    drop(std::fs::remove_dir_all(&home));
    std::fs::create_dir_all(&home).expect("temp home");

    let output = Command::new(bin)
        .args(["--json", "post", "delete", "1"])
        .env("HOME", &home)
        .env_remove("CNBLOGS_TOKEN")
        .env_remove("CNBLOGS_METAWEBLOG_TOKEN")
        .env_remove("CNBLOGS_METAWEBLOG_USERNAME")
        .env_remove("CNBLOGS_BLOG_APP")
        .output()
        .expect("spawn cnblogs");

    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"");
    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr must be JSON");
    assert_eq!(value["error"]["code"], "usage");
    drop(std::fs::remove_dir_all(&home));
}

#[test]
fn ing_delete_without_yes_is_usage_exit_2() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = std::env::temp_dir().join(format!(
        "cnblogs-ing-delete-home-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    drop(std::fs::remove_dir_all(&home));
    std::fs::create_dir_all(&home).expect("temp home");

    let output = Command::new(bin)
        .args(["--json", "ing", "delete", "1"])
        .env("HOME", &home)
        .env_remove("CNBLOGS_TOKEN")
        .env_remove("CNBLOGS_METAWEBLOG_TOKEN")
        .env_remove("CNBLOGS_METAWEBLOG_USERNAME")
        .env_remove("CNBLOGS_BLOG_APP")
        .output()
        .expect("spawn cnblogs");

    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"");
    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr must be JSON");
    assert_eq!(value["error"]["code"], "usage");
    drop(std::fs::remove_dir_all(&home));
}

#[test]
fn json_usage_error_has_empty_stdout_and_json_stderr() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let output = Command::new(bin)
        .args(["--json", "ing", "create"])
        .env("HOME", std::env::temp_dir())
        .output()
        .expect("spawn cnblogs");

    assert!(
        output.stdout.is_empty(),
        "stdout must be empty on error, got {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(output.status.code(), Some(2));

    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr must be JSON");
    assert_eq!(value["error"]["code"], "usage");
    assert!(
        value["error"]["message"]
            .as_str()
            .is_some_and(|m| !m.is_empty())
    );
    assert!(value["error"].get("status").is_none() || value["error"]["status"].is_null());
}

#[test]
fn json_clap_missing_required_arg_is_usage_json() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    // `ing delete` requires a non-zero id; omit it so clap fails before handlers.
    let output = Command::new(bin)
        .args(["--json", "ing", "delete"])
        .env("HOME", std::env::temp_dir())
        .output()
        .expect("spawn cnblogs");

    assert!(
        output.stdout.is_empty(),
        "stdout must be empty on clap error, got {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(output.status.code(), Some(2));

    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr must be JSON");
    assert_eq!(value["error"]["code"], "usage");
    assert!(
        value["error"]["message"]
            .as_str()
            .is_some_and(|m| !m.is_empty())
    );
}
