//! Serde helpers for Cnblogs timestamps that may be RFC 3339 (with offset)
//! or a timezone-less civil datetime in fixed UTC+8.

use jiff::{Timestamp, civil::DateTime};
use serde::{Deserialize, Deserializer, Serializer, de};

use crate::shared::timer::civil_to_cnblogs_timestamp;

pub(crate) fn serialize<S>(ts: &Timestamp, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&ts.to_string())
}

pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Timestamp, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    parse_rfc3339_or_cnblogs_naive(&s).map_err(de::Error::custom)
}

/// Parse an RFC 3339 instant, or a Cnblogs civil datetime in fixed UTC+8.
pub(crate) fn parse_rfc3339_or_cnblogs_naive(s: &str) -> Result<Timestamp, String> {
    if let Ok(ts) = s.parse::<Timestamp>() {
        return Ok(ts);
    }

    // 2026-01-22T18:35:49.593 or 2026-01-22T18:35:49 — Cnblogs local (+08:00).
    if let Ok(civil) = s.parse::<DateTime>() {
        return civil_to_cnblogs_timestamp(civil).map_err(|err| err.to_string());
    }

    Err(format!("无效的时间格式: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc3339_with_offset() {
        let ts = parse_rfc3339_or_cnblogs_naive("2026-01-20T15:40:00+08:00").unwrap();
        assert_eq!(ts.to_string(), "2026-01-20T07:40:00Z");
    }

    #[test]
    fn parses_naive_as_fixed_plus_eight() {
        let with_millis = parse_rfc3339_or_cnblogs_naive("2026-01-22T18:35:49.593").unwrap();
        assert_eq!(with_millis.to_string(), "2026-01-22T10:35:49.593Z");

        let whole_seconds = parse_rfc3339_or_cnblogs_naive("2025-11-27T11:32:00").unwrap();
        assert_eq!(whole_seconds.to_string(), "2025-11-27T03:32:00Z");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_rfc3339_or_cnblogs_naive("not-a-time").is_err());
    }
}
