//! HTML → Markdown via `htmd` (Apache-2.0), replacing GPL `html2md`.

use crate::shared::error::{Error, Result};

/// Convert Cnblogs HTML body fragments to Markdown.
pub(crate) fn html_to_markdown(html: &str) -> Result<String> {
    htmd::convert(html)
        .map_err(|err| Error::Decode(format!("failed to convert HTML to Markdown: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Representative Cnblogs-style post HTML (headings, links, code, lists).
    /// CJK allow-list (#41): fixture mirrors server body content, not CLI labels.
    const CNBLOGS_SAMPLE: &str = r#"
<h1>Android 模拟器 root 权限</h1>
<p>前置： <code>adb</code>，Android Studio Emulator。</p>
<p>参考 <a href="https://www.cnblogs.com/linga/p/19276632">原文</a>。</p>
<pre class="brush: csharp;"><code>Console.WriteLine("hi");
</code></pre>
<ul>
<li>启动 AVD</li>
<li>执行 adb root</li>
</ul>
"#;

    #[test]
    fn converts_representative_cnblogs_html() {
        let md = html_to_markdown(CNBLOGS_SAMPLE).unwrap();
        assert!(md.contains("# Android 模拟器 root 权限"), "{md}");
        assert!(md.contains("`adb`"), "{md}");
        assert!(
            md.contains("[原文](https://www.cnblogs.com/linga/p/19276632)"),
            "{md}"
        );
        assert!(md.contains("Console.WriteLine"), "{md}");
        assert!(md.contains("启动 AVD"), "{md}");
        assert!(md.contains("执行 adb root"), "{md}");
        assert!(
            md.lines().any(
                |line| line.trim_start().starts_with('*') || line.trim_start().starts_with('-')
            ),
            "expected a markdown list: {md}"
        );
    }

    #[test]
    fn converts_fenced_code_from_pre() {
        let html = r#"<pre><code class="language-rust">fn main() {}
</code></pre>"#;
        let md = html_to_markdown(html).unwrap();
        assert!(md.contains("fn main()"), "{md}");
        // htmd emits a fenced block; language tag may or may not appear.
        assert!(md.contains("```"), "{md}");
    }
}
