//! Relative time display for Cnblogs timestamps.
//!
//! Cnblogs API civil datetimes (no offset) are China Standard Time: fixed
//! UTC+8. China has not observed DST since 1991, so a fixed offset is the
//! correct semantic and does not depend on an IANA tzdb at runtime (important
//! for windows-msvc and linux-musl release targets).

use jiff::{Timestamp, ZonedDateTime, civil::DateTime, fmt::strtime, tz};

use crate::shared::error::{Error, Result};

/// Fixed +08:00 zone for Cnblogs local civil times (no tzdb lookup).
pub(crate) fn cnblogs_time_zone() -> tz::TimeZone {
    tz::TimeZone::fixed(tz::offset(8))
}

/// Convert a Cnblogs civil datetime to an absolute instant via fixed +08:00.
pub(crate) fn civil_to_cnblogs_timestamp(civil: DateTime) -> Result<Timestamp> {
    tz::offset(8)
        .to_timestamp(civil)
        .map_err(|err| Error::Decode(format!("invalid Cnblogs datetime {civil}: {err}")))
}

fn civil_to_cnblogs_zoned(civil: DateTime) -> Result<ZonedDateTime> {
    Ok(ZonedDateTime::new(
        civil_to_cnblogs_timestamp(civil)?,
        cnblogs_time_zone(),
    ))
}

pub(crate) trait DateFormatExt {
    fn as_time_age(&self) -> Result<String>;
}

impl DateFormatExt for DateTime {
    fn as_time_age(&self) -> Result<String> {
        let then = civil_to_cnblogs_zoned(*self)?;
        Ok(format_time_age(
            &then,
            &ZonedDateTime::now().with_time_zone(cnblogs_time_zone()),
        ))
    }
}

impl DateFormatExt for Timestamp {
    fn as_time_age(&self) -> Result<String> {
        let then = self.to_zoned_datetime(cnblogs_time_zone());
        Ok(format_time_age(
            &then,
            &ZonedDateTime::now().with_time_zone(cnblogs_time_zone()),
        ))
    }
}

/// Format `then` relative to `now` (both interpreted in the same zone).
pub(crate) fn format_time_age(then: &ZonedDateTime, now: &ZonedDateTime) -> String {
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
        reason = "strftime pattern is a compile-time constant ASCII/Chinese literal"
    )]
    strtime::format("[%y年%m月%d日 %H:%M]", zdt)
        .expect("constant strftime pattern for calendar age")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn plus_eight(
        year: i16,
        month: i8,
        day: i8,
        hour: i8,
        minute: i8,
        second: i8,
    ) -> ZonedDateTime {
        civil_to_cnblogs_zoned(date(year, month, day).at(hour, minute, second, 0)).unwrap()
    }

    #[test]
    fn relative_minutes_and_hours() {
        let now = plus_eight(2026, 3, 15, 12, 0, 0);
        assert_eq!(
            format_time_age(&plus_eight(2026, 3, 15, 11, 57, 0), &now),
            "[3分钟前]"
        );
        assert_eq!(
            format_time_age(&plus_eight(2026, 3, 15, 10, 0, 0), &now),
            "[2小时前]"
        );
        assert_eq!(
            format_time_age(&plus_eight(2026, 3, 13, 12, 0, 0), &now),
            "[2天前]"
        );
    }

    #[test]
    fn calendar_when_older_than_a_week_or_cross_year() {
        let now = plus_eight(2026, 3, 15, 12, 0, 0);
        assert_eq!(
            format_time_age(&plus_eight(2026, 3, 1, 8, 30, 0), &now),
            "[26年03月01日 08:30]"
        );
        assert_eq!(
            format_time_age(&plus_eight(2025, 12, 31, 23, 59, 0), &now),
            "[25年12月31日 23:59]"
        );
    }

    #[test]
    fn naive_cnblogs_time_uses_fixed_plus_eight_without_tzdb() {
        // Uses only TimeZone::fixed(+08:00); no IANA / system tzdb read.
        let tz = cnblogs_time_zone();
        assert_eq!(tz.to_fixed_offset().unwrap().seconds(), 8 * 60 * 60);

        let civil: DateTime = "2026-01-22T18:35:49".parse().unwrap();
        let ts = civil_to_cnblogs_timestamp(civil).unwrap();
        assert_eq!(ts.to_string(), "2026-01-22T10:35:49Z");

        let zdt = ZonedDateTime::new(ts, tz);
        assert_eq!(zdt.offset().seconds(), 8 * 60 * 60);
        assert_eq!(zdt.datetime(), civil);
    }
}
