//! Clickable links, where the terminal supports them.

use super::text_width::clean;

/// Whether links are worth emitting. Off when colour is off, which answers piping,
/// dumb terminals and NO_COLOR at once. Asked once per process.
pub fn links_supported() -> bool {
    static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        matches!(
            anstream::AutoStream::choice(&std::io::stdout()),
            anstream::ColorChoice::Always | anstream::ColorChoice::AlwaysAnsi
        )
    })
}

/// An OSC 8 hyperlink, or the text alone where that would be noise.
pub fn link(text: &str, url: &str) -> String {
    let text = clean(text);
    if url.is_empty() || !links_supported() {
        return text;
    }
    format!("\x1b]8;;{}\x1b\\{text}\x1b]8;;\x1b\\", clean(url))
}

/// A `file://` address for a local file, so a terminal link opens it.
pub fn file_url(path: &std::path::Path) -> String {
    let text = path
        .display()
        .to_string()
        .replace('\\', "/")
        .replace(' ', "%20");
    format!("file:///{}", text.trim_start_matches('/'))
}

/// Where a repository lives on the web, for building links into it.
#[derive(Debug, Clone, Default)]
pub struct WebBase(pub String);

impl WebBase {
    pub fn pull_request(&self, number: u32) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        format!("{}/pull/{number}", self.0)
    }

    pub fn commit(&self, sha: &str) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        format!("{}/commit/{sha}", self.0)
    }
}
