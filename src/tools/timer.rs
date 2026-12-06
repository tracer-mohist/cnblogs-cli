//! Relative time display for Cnblogs timestamps.
//!
//! Cnblogs API civil datetimes (no offset) are China Standard Time (UTC+8).
//! Named zone `Asia/Shanghai` makes that assumption explicit; China has no DST,
//! so civil→zoned conversion does not hit ambiguity.

use jiff::{Timestamp, ZonedDateTime, civil::DateTime, fmt::strtime, tz::TimeZone};

/// IANA zone for Cnblogs local civil times (East Asia, UTC+8).
pub fn cnblogs_time_zone() -> TimeZone {
    #[expect(
        clippy::expect_used,
        reason = "Asia/Shanghai is bundled in the tzdb used by jiff"
    )]
    TimeZone::get("Asia/Shanghai").expect("Asia/Shanghai must exist in the time zone database")
}

pub trait DateFormatExt {
    fn as_time_age(&self) -> String;
}

impl DateFormatExt for DateTime {
    fn as_time_age(&self) -> String {
        #[expect(
            clippy::expect_used,
            reason = "Asia/Shanghai has no DST; civil times are unambiguous"
        )]
        let then = self
            .to_zoned_datetime(cnblogs_time_zone())
            .expect("Cnblogs civil datetime is unambiguous in Asia/Shanghai");
        format_time_age(
            &then,
            &ZonedDateTime::now().with_time_zone(cnblogs_time_zone()),
        )
    }
}

impl DateFormatExt for Timestamp {
    fn as_time_age(&self) -> String {
        let then = self.to_zoned_datetime(cnblogs_time_zone());
        format_time_age(
            &then,
            &ZonedDateTime::now().with_time_zone(cnblogs_time_zone()),
        )
    }
}

/// Format `then` relative to `now` (both interpreted in the same zone).
pub fn format_time_age(then: &ZonedDateTime, now: &ZonedDateTime) -> String {
    let year = now.year() - then.year();
    if year >= 1 {
        return format_calendar(then);
    }

    let seconds = now.timestamp().as_second() - then.timestamp().as_second();
    match seconds {
        secs if secs < 60 => format!("[{secs}秒前]"),
        secs if secs < 3600 => format!("[{}分钟前]", secs / 60),
        secs if secs < 86_400 => format!("[{}小时前]", secs / 3600),
        secs if secs < 604_800 => format!("[{}天前]", secs / 86_400),
        _ => format_calendar(then),
    }
}

fn format_calendar(zdt: &ZonedDateTime) -> String {
    #[expect(
        clippy::expect_used,
        reason = "fixed strftime pattern with ASCII/Chinese literals"
    )]
    strtime::format("[%y年%m月%d日 %H:%M]", zdt).expect("strftime pattern for calendar age")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn shanghai(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> ZonedDateTime {
        date(year, month, day)
            .at(hour, minute, second, 0)
            .to_zoned_datetime(cnblogs_time_zone())
            .unwrap()
    }

    #[test]
    fn relative_minutes_and_hours() {
        let now = shanghai(2026, 3, 15, 12, 0, 0);
        assert_eq!(
            format_time_age(&shanghai(2026, 3, 15, 11, 57, 0), &now),
            "[3分钟前]"
        );
        assert_eq!(
            format_time_age(&shanghai(2026, 3, 15, 10, 0, 0), &now),
            "[2小时前]"
        );
        assert_eq!(
            format_time_age(&shanghai(2026, 3, 13, 12, 0, 0), &now),
            "[2天前]"
        );
    }

    #[test]
    fn calendar_when_older_than_a_week_or_cross_year() {
        let now = shanghai(2026, 3, 15, 12, 0, 0);
        assert_eq!(
            format_time_age(&shanghai(2026, 3, 1, 8, 30, 0), &now),
            "[26年03月01日 08:30]"
        );
        assert_eq!(
            format_time_age(&shanghai(2025, 12, 31, 23, 59, 0), &now),
            "[25年12月31日 23:59]"
        );
    }

    #[test]
    fn civil_datetime_interpreted_as_asia_shanghai() {
        let civil: DateTime = "2026-01-22T18:35:49".parse().unwrap();
        let zdt = civil.to_zoned_datetime(cnblogs_time_zone()).unwrap();
        assert_eq!(zdt.offset().seconds(), 8 * 60 * 60);
        assert_eq!(zdt.timestamp().to_string(), "2026-01-22T10:35:49Z");
    }
}
