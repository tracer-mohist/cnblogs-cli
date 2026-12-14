//! Minimal YAML-subset front matter for Markdown posts.
//!
//! Supported between leading `---` fences only:
//! - keys: `title`, `categories`, `tags`, `description`, `draft` (unknown keys ignored)
//! - values: unquoted/quoted strings, `true`/`false` (for `draft`),
//!   inline lists `[a, b]`, and block lists of `- item`
//!
//! Not supported: nested maps, numbers (except as strings), anchors, multi-doc
//! YAML, flow maps, or a full YAML 1.x grammar. Prefer CLI flags for anything
//! outside this subset.

use crate::shared::error::{Error, Result};

/// Parsed front matter fields (all optional until merged with CLI flags).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FrontMatter {
    pub(crate) title: Option<String>,
    pub(crate) categories: Vec<String>,
    pub(crate) tags: Vec<String>,
    /// Post summary (`description` on the write API / public list).
    pub(crate) description: Option<String>,
    pub(crate) draft: Option<bool>,
}

/// Split optional `---` front matter from Markdown body.
pub(crate) fn split_front_matter(source: &str) -> Result<(FrontMatter, String)> {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    let Some(after_open) = text.strip_prefix("---") else {
        return Ok((FrontMatter::default(), text.to_owned()));
    };
    // Require --- as its own first line.
    let after_open_line = after_open
        .strip_prefix('\n')
        .or_else(|| after_open.strip_prefix("\r\n"));
    let Some(payload) = after_open_line else {
        // `---something` is not front matter.
        return Ok((FrontMatter::default(), text.to_owned()));
    };

    let Some((fm_block, after_close)) = payload.split_once("\n---") else {
        return Err(Error::Usage(
            "Markdown front matter opened with --- but never closed".into(),
        ));
    };
    let markdown_body = after_close
        .strip_prefix('\n')
        .or_else(|| after_close.strip_prefix("\r\n"))
        .unwrap_or(after_close);

    let fm = parse_front_matter_block(fm_block)?;
    Ok((fm, markdown_body.to_owned()))
}

fn parse_front_matter_block(block: &str) -> Result<FrontMatter> {
    let mut fm = FrontMatter::default();
    let lines: Vec<&str> = block.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let raw = lines.get(i).copied().unwrap_or("");
        i += 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let Some((key_raw, value_raw)) = line.split_once(':') else {
            return Err(Error::Usage(format!(
                "invalid front matter line (expected key: value): {raw}"
            )));
        };
        let key = key_raw.trim();
        let value = value_raw.trim();

        match key {
            "title" => {
                fm.title = Some(parse_string_value(value)?);
            }
            "description" => {
                // Empty is allowed so front matter can clear the summary.
                fm.description = Some(parse_string_value_allow_empty(value));
            }
            "draft" => {
                fm.draft = Some(parse_bool_value(value)?);
            }
            "categories" | "tags" => {
                let list = if value.is_empty() {
                    let (items, next) = parse_block_list(&lines, i)?;
                    i = next;
                    items
                } else {
                    parse_list_or_string(value)?
                };
                if key == "categories" {
                    fm.categories = list;
                } else {
                    fm.tags = list;
                }
            }
            _ => {
                // Ignore unknown keys for forward compatibility.
            }
        }
    }
    Ok(fm)
}

fn parse_block_list(lines: &[&str], mut i: usize) -> Result<(Vec<String>, usize)> {
    let mut items = Vec::new();
    while i < lines.len() {
        let raw = lines.get(i).copied().unwrap_or("");
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if !trimmed.starts_with('-') {
            break;
        }
        let item = trimmed.trim_start_matches('-').trim();
        if item.is_empty() {
            return Err(Error::Usage(
                "front matter list item after '-' must be a non-empty string".into(),
            ));
        }
        items.push(parse_string_value(item)?);
        i += 1;
    }
    if items.is_empty() {
        return Err(Error::Usage(
            "front matter list key has empty value and no '- item' lines".into(),
        ));
    }
    Ok((items, i))
}

fn parse_list_or_string(value: &str) -> Result<Vec<String>> {
    let trimmed = value.trim();
    if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if inner.trim().is_empty() {
            return Ok(Vec::new());
        }
        let mut items = Vec::new();
        for part in split_csv(inner) {
            items.push(parse_string_value(part.trim())?);
        }
        return Ok(items);
    }
    Ok(vec![parse_string_value(trimmed)?])
}

fn split_csv(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quote: Option<char> = None;
    for ch in input.chars() {
        match in_quote {
            Some(q) if ch == q => {
                current.push(ch);
                in_quote = None;
            }
            None if ch == '"' || ch == '\'' => {
                in_quote = Some(ch);
                current.push(ch);
            }
            None if ch == ',' => {
                parts.push(std::mem::take(&mut current));
            }
            Some(_) | None => current.push(ch),
        }
    }
    parts.push(current);
    parts
}

fn parse_string_value(value: &str) -> Result<String> {
    let parsed = parse_string_value_allow_empty(value);
    if parsed.is_empty() {
        return Err(Error::Usage(
            "front matter string value must not be empty".into(),
        ));
    }
    Ok(parsed)
}

fn parse_string_value_allow_empty(value: &str) -> String {
    let v = value.trim();
    if let Some(inner) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.to_owned();
    }
    if let Some(inner) = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return inner.to_owned();
    }
    v.to_owned()
}

fn parse_bool_value(value: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Ok(true),
        "false" | "no" | "off" => Ok(false),
        other => Err(Error::Usage(format!(
            "front matter draft must be true/false (got {other})"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_front_matter_returns_full_body() {
        let (fm, body) = split_front_matter("# Hi\n\nbody").unwrap();
        assert_eq!(fm, FrontMatter::default());
        assert_eq!(body, "# Hi\n\nbody");
    }

    #[test]
    fn parses_supported_fields() {
        let src = "---\ntitle: Hello\ncategories:\n  - rust\n  - cli\ntags: [a, b]\ndescription: A short summary\ndraft: true\nignored: nope\n---\n# Body\n\ncontent\n";
        let (fm, body) = split_front_matter(src).unwrap();
        assert_eq!(fm.title.as_deref(), Some("Hello"));
        assert_eq!(fm.categories, vec!["rust", "cli"]);
        assert_eq!(fm.tags, vec!["a", "b"]);
        assert_eq!(fm.description.as_deref(), Some("A short summary"));
        assert_eq!(fm.draft, Some(true));
        assert!(body.starts_with("# Body"));
        assert!(body.contains("content"));
    }

    #[test]
    fn description_may_be_empty() {
        let src = "---\ntitle: Hello\ndescription: \"\"\n---\nbody\n";
        let (fm, _) = split_front_matter(src).unwrap();
        assert_eq!(fm.description.as_deref(), Some(""));
    }

    #[test]
    fn quoted_title_and_inline_categories() {
        let src = "---\ntitle: \"A & B\"\ncategories: [Primary, 'Sec']\n---\nx\n";
        let (fm, body) = split_front_matter(src).unwrap();
        assert_eq!(fm.title.as_deref(), Some("A & B"));
        assert_eq!(fm.categories, vec!["Primary", "Sec"]);
        assert_eq!(body, "x\n");
    }

    #[test]
    fn unclosed_front_matter_is_usage() {
        let err = split_front_matter("---\ntitle: x\n").unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
    }
}
