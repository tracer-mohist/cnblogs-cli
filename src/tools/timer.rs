use chrono::{DateTime, Datelike, Local, NaiveDateTime, Utc};

#[path = "rfc3339_or_naive.rs"]
pub mod rfc3339_or_naive;

pub trait DateFormatExt {
    fn as_time_age(&self) -> String;
}

impl DateFormatExt for NaiveDateTime {
    fn as_time_age(&self) -> String {
        let now = Local::now().naive_local();
        let year = now.year() - self.year();
        if year.ge(&1) {
            return self.format("[%y年%m月%d日%H:%M]").to_string();
        }

        let seconds = (now - *self).num_seconds();
        match seconds {
            secs if secs < 60 => format!("[{secs}秒前]"),
            secs if secs < 3600 => format!("[{}分钟前]", secs / 60),
            secs if secs < 86_400 => format!("[{}小时前]", secs / 3600),
            secs if secs < 604_800 => format!("[{}天前]", secs / 86_400),
            _ => self.format("[%y年%m月%d日 %H:%M]").to_string(),
        }
    }
}

impl DateFormatExt for DateTime<Utc> {
    fn as_time_age(&self) -> String {
        // 将UTC时间转换为本地时间
        let local_time = self.with_timezone(&Local);
        let now = Local::now();

        // 计算年份差
        let year = now.year() - local_time.year();
        if year >= 1 {
            return local_time.format("[%y年%m月%d日 %H:%M]").to_string();
        }

        // 计算秒数差
        let seconds = (now - local_time).num_seconds();
        match seconds {
            secs if secs < 60 => format!("[{secs}秒前]"),
            secs if secs < 3600 => format!("[{}分钟前]", secs / 60),
            secs if secs < 86_400 => format!("[{}小时前]", secs / 3600),
            secs if secs < 604_800 => format!("[{}天前]", secs / 86_400),
            _ => local_time.format("[%y年%m月%d日 %H:%M]").to_string(),
        }
    }
}
