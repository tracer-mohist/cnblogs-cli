//! Integration: `--json` error contract (empty stdout, JSON stderr, exit codes).

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration test crate root is the test module"
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Unique per-child temp directory used as `HOME`.
fn temp_home(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let home = std::env::temp_dir().join(format!(
        "cnblogs-{prefix}-{}-{}-{}",
        std::process::id(),
        nanos,
        seq
    ));
    drop(std::fs::remove_dir_all(&home));
    std::fs::create_dir_all(&home).expect("temp home");
    home
}

fn remove_home(home: &Path) {
    drop(std::fs::remove_dir_all(home));
}

/// Spawn the CLI with a unique `HOME` and all `CNBLOGS_*` host vars cleared.
fn isolated_command(bin: &str, args: &[&str], home: &Path) -> Command {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .env("HOME", home)
        .env_remove("CNBLOGS_TOKEN")
        .env_remove("CNBLOGS_BLOG_APP")
        .env_remove("CNBLOGS_OPENAPI_BASE_URL")
        .env_remove("CNBLOGS_WRITE_API_BASE_URL");
    cmd
}

#[test]
fn json_status_unauthenticated_is_authenticated_false() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = temp_home("status-home");

    let output = isolated_command(bin, &["--json", "user", "status"], &home)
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
    remove_home(&home);
}

#[test]
fn post_delete_without_yes_is_usage_exit_2() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = temp_home("delete-home");

    let output = isolated_command(bin, &["--json", "post", "delete", "1"], &home)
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
    remove_home(&home);
}

#[test]
fn ing_delete_without_yes_is_usage_exit_2() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = temp_home("ing-delete-home");

    let output = isolated_command(bin, &["--json", "ing", "delete", "1"], &home)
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
    remove_home(&home);
}

#[test]
fn json_usage_error_has_empty_stdout_and_json_stderr() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = temp_home("usage-home");

    let output = isolated_command(bin, &["--json", "ing", "create"], &home)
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
    remove_home(&home);
}

#[test]
fn json_clap_missing_required_arg_is_usage_json() {
    let bin = env!("CARGO_BIN_EXE_cnblogs");
    let home = temp_home("clap-home");
    // `ing delete` requires a non-zero id; omit it so clap fails before handlers.
    let output = isolated_command(bin, &["--json", "ing", "delete"], &home)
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
    remove_home(&home);
}
