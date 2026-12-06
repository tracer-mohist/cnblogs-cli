//! Shared guards for mutating CLI operations: `--dry-run` and `--yes`.

use serde::Serialize;
use serde_json::Value;

use crate::shared::error::{Error, Result};
use crate::shared::output::Terminal;

const REDACTED: &str = "***";

/// Refuse destructive actions unless `--yes` was passed.
pub(crate) fn require_yes(yes: bool) -> Result<()> {
    if yes {
        Ok(())
    } else {
        Err(Error::Usage(
            "refusing to proceed without --yes (destructive operation)".into(),
        ))
    }
}

/// JSON dry-run report shape (`docs` / agent contract).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct DryRunReport {
    pub(crate) dry_run: bool,
    pub(crate) method: String,
    pub(crate) target: String,
    pub(crate) body: Value,
}

impl DryRunReport {
    pub(crate) fn new(
        method: impl Into<String>,
        target: impl Into<String>,
        mut body: Value,
        secret_values: &[&str],
    ) -> Self {
        redact_json(&mut body, secret_values);
        Self {
            dry_run: true,
            method: method.into(),
            target: target.into(),
            body,
        }
    }
}

/// Print a dry-run report. Never sends a network request.
pub(crate) fn emit_dry_run(
    terminal: &mut Terminal,
    json: bool,
    method: &str,
    target: &str,
    body: Value,
    secret_values: &[&str],
) -> Result<()> {
    let report = DryRunReport::new(method, target, body, secret_values);
    if json {
        terminal.write_json(&report)
    } else {
        terminal.writeln(format!(
            "dry-run: {method} {target}\n{}",
            pretty_body(&report.body)
        ))
    }
}

/// Redact secret object keys and exact secret string values in place.
pub(crate) fn redact_json(value: &mut Value, secret_values: &[&str]) {
    match value {
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            for key in keys {
                if is_secret_key(&key) {
                    map.insert(key, Value::String(REDACTED.into()));
                } else if let Some(child) = map.get_mut(&key) {
                    redact_json(child, secret_values);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                redact_json(item, secret_values);
            }
        }
        Value::String(s)
            if secret_values
                .iter()
                .any(|secret| !secret.is_empty() && *secret == s.as_str()) =>
        {
            *s = REDACTED.into();
        }
        _ => {}
    }
}

fn is_secret_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "token"
            | "password"
            | "passwd"
            | "secret"
            | "authorization"
            | "metaweblog_token"
            | "pat"
            | "bits"
            | "api_key"
            | "apikey"
    )
}

fn pretty_body(body: &Value) -> String {
    serde_json::to_string_pretty(body).unwrap_or_else(|_| body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::error::Error;

    #[test]
    fn require_yes_errors_without_flag() {
        let err = require_yes(false).unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
        assert_eq!(err.exit_code(), 2);
        assert!(require_yes(true).is_ok());
    }

    #[test]
    fn dry_run_report_redacts_keys_and_values() {
        let body = serde_json::json!({
            "username": "ada",
            "password": "s3cret",
            "token": "pat-value",
            "nested": { "metaweblog_token": "mw", "title": "hi" },
            "params": ["ada", "s3cret", "visible"]
        });
        let report = DryRunReport::new("POST", "https://example.test", body, &["s3cret"]);
        assert!(report.dry_run);
        assert_eq!(report.method, "POST");
        assert_eq!(report.body["password"], REDACTED);
        assert_eq!(report.body["token"], REDACTED);
        assert_eq!(report.body["nested"]["metaweblog_token"], REDACTED);
        assert_eq!(report.body["nested"]["title"], "hi");
        assert_eq!(report.body["params"][0], "ada");
        assert_eq!(report.body["params"][1], REDACTED);
        assert_eq!(report.body["params"][2], "visible");
        // Ensure original secret strings are gone from serialized form.
        let encoded = serde_json::to_string(&report).unwrap();
        assert!(!encoded.contains("s3cret"));
        assert!(!encoded.contains("pat-value"));
        assert!(!encoded.contains("\"mw\""));
        assert!(encoded.contains(REDACTED));
    }

    #[test]
    fn dry_run_does_not_perform_io_beyond_formatting() {
        // Constructing a report never touches the network; this guards the contract
        // that dry-run paths stop at emit_dry_run / DryRunReport::new.
        let report = DryRunReport::new(
            "metaWeblog.newPost",
            "https://rpc.cnblogs.com/metaweblog/ada",
            serde_json::json!({"password": "x", "title": "t"}),
            &[],
        );
        assert_eq!(report.body["password"], REDACTED);
        assert_eq!(report.body["title"], "t");
    }
}
