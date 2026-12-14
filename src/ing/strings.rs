use std::sync::LazyLock;

use owo_colors::OwoColorize;

use crate::shared::error::{Error, Result};

fn at_people_regex() -> &'static regex::Regex {
    static AT_PEOPLE_REGEX: LazyLock<regex::Regex> = LazyLock::new(|| {
        #[expect(clippy::expect_used, reason = "fixed regex pattern for @-mentions")]
        regex::Regex::new(r"<a\s+[^>]*>([^<]*)</a>").expect("invalid @-mention regex")
    });
    &AT_PEOPLE_REGEX
}

fn icon_alt_regex() -> &'static regex::Regex {
    static ICON_ALT_REGEX: LazyLock<regex::Regex> = LazyLock::new(|| {
        #[expect(clippy::expect_used, reason = "fixed regex pattern for icon alt text")]
        regex::Regex::new(r#"<img[^>]*alt\s*=\s*["']([^"']*)["'][^>]*>"#)
            .expect("invalid icon alt regex")
    });
    &ICON_ALT_REGEX
}

/// Replace remaining `<a>` tags with their link text (mainly `@user` mentions).
pub(crate) trait ExtractAtPeople {
    fn extract_name(self) -> Result<String>;
}

impl ExtractAtPeople for String {
    fn extract_name(self) -> Result<String> {
        let re = at_people_regex();

        if !re.is_match(&self) {
            return Ok(self);
        }

        let mut last_end = 0;
        let mut output = Self::with_capacity(self.len());

        for caps in re.captures_iter(&self) {
            let m = caps
                .get(0)
                .ok_or_else(|| Error::Decode("no regex match".into()))?;
            let link_text = caps
                .get(1)
                .ok_or_else(|| Error::Decode("missing link text".into()))?;

            if let Some(part) = self.get(last_end..m.start()) {
                output.push_str(part);
            }

            output.push_str(&link_text.as_str().blue().to_string());

            last_end = m.end();
        }

        if last_end < self.len()
            && let Some(part) = self.get(last_end..)
        {
            output.push_str(part);
        }

        Ok(output)
    }
}

pub(crate) trait ExtractIconAlt {
    fn extract_tag(self) -> Result<String>;
}

impl ExtractIconAlt for String {
    fn extract_tag(self) -> Result<String> {
        let re = icon_alt_regex();

        if let Some(caps) = re.captures(&self) {
            let alt_text = caps
                .get(1)
                .ok_or_else(|| Error::Decode("missing alt text".into()))?
                .as_str();

            if alt_text.contains("VIP") {
                Ok(format!("{}", alt_text.red()))
            } else {
                Ok(format!("{}", alt_text.bright_yellow()))
            }
        } else {
            Ok(Self::new())
        }
    }
}
