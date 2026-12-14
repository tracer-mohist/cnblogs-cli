//! Serde helpers for Cnblogs timestamps that may be RFC 3339 (with offset)
//! or a timezone-less civil datetime in fixed UTC+8.
//!
//! CLI JSON always serializes as RFC 3339 with a numeric `+08:00` offset.

use jiff::{Timestamp, ZonedDateTime, civil::DateTime, fmt::strtime};
use serde::{Deserialize, Deserializer, Serializer, de};

use crate::shared::timer::{civil_to_cnblogs_timestamp, cnblogs_time_zone};

pub(crate) fn serialize<S>(ts: &Timestamp, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let zdt = ZonedDateTime::new(*ts, cnblogs_time_zone());
    let formatted = format_zoned_rfc3339(&zdt).map_err(serde::ser::Error::custom)?;
    serializer.serialize_str(&formatted)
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

    Err(format!("invalid datetime format: {s}"))
}

fn format_zoned_rfc3339(zdt: &ZonedDateTime) -> Result<String, String> {
    strtime::format("%Y-%m-%dT%H:%M:%S%.f%:z", zdt)
        .or_else(|_| strtime::format("%Y-%m-%dT%H:%M:%S%:z", zdt))
        .map_err(|err| err.to_string())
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

    #[test]
    fn serializes_with_plus_eight_offset() {
        let ts = parse_rfc3339_or_cnblogs_naive("2026-01-22T18:35:49").unwrap();
        let mut buf = Vec::new();
        let mut ser = serde_json::Serializer::new(&mut buf);
        serialize(&ts, &mut ser).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert!(s.contains("+08:00"), "{s}");
        assert!(s.contains("2026-01-22T18:35:49"), "{s}");
    }
}
