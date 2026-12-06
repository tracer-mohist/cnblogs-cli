use std::time::Duration;

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Deserializer, Serializer, de};

pub fn serialize<S>(dt: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&dt.to_rfc3339())
}

pub fn deserialize<'de, D>(deserializer: D) -> Result<DateTime<Utc>, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;

    // 首先尝试解析RFC3339格式（带时区）
    if let Ok(dt) = DateTime::parse_from_rfc3339(&s) {
        return Ok(dt.with_timezone(&Utc));
    }

    // 2026-01-22T18:35:49.593
    if let Ok(parsed) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%dT%H:%M:%S%.3f") {
        let adjusted = parsed - Duration::from_hours(8);
        return Ok(Utc.from_utc_datetime(&adjusted));
    }

    // 2026-01-22T18:35:49
    if let Ok(parsed) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%dT%H:%M:%S") {
        let adjusted = parsed - Duration::from_hours(8);
        return Utc
            .from_local_datetime(&adjusted)
            .single()
            .map(|dt| dt.with_timezone(&Utc))
            .ok_or_else(|| de::Error::custom(format!("无效的时间格式: {s}")));
    }

    Err(de::Error::custom(format!("无效的时间格式: {s}")))
}
