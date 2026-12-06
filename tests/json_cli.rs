//! Integration: `--json` error contract (empty stdout, JSON stderr, exit codes).

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration test crate root is the test module"
)]

use std::process::Command;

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
