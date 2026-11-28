//! Terminal shape: how wide it is, and whether it can take a link.

use anstyle::{Color, RgbColor, Style};

/// The palette. One tonal family, muted rather than washed: a verdict should
/// read as a verdict, not as an alarm.
///
/// Tuned for a dark terminal, which cannot also suit a light one: teal, sage and
/// amber are high-luminance hues and sit near 2:1 against white whatever their
/// chroma. Against #1e1e1e these run 4.7 to 8.7.
///
/// 24-bit, since the 256-colour cube could only offer these or a step paler, and
/// every theme remaps the basic sixteen. anstream degrades it for a legacy
/// Windows console and drops it for a pipe or NO_COLOR.
///
/// Named for the job, not the hue. The hue is the part that changes.
const fn ink(r: u8, g: u8, b: u8) -> Style {
    Style::new().fg_color(Some(Color::Rgb(RgbColor(r, g, b))))
}

/// Headings, and the environment a report is about. Dusty teal.
pub const ACCENT: Style = ink(0x5c, 0xcc, 0xcc);
/// Deployd, and anything else that went the way it should. Sage.
pub const OK: Style = ink(0x59, 0xc5, 0x59);
/// Uncertain, not merged, not covered: true but needs reading. Tan.
pub const WARN: Style = ink(0xf3, 0xab, 0x3f);
/// Not deployd, reverted, and the line a run stops on. Soft red.
///
/// Lighter and it reads as pink whatever its chroma, so this is the one colour
/// that had to come down as well as along: 4.7 against #1e1e1e, just past AA.
pub const BAD: Style = ink(0xea, 0x53, 0x53);
/// Detail beside the thing it belongs to. Neutral grey, not the theme's.
pub const DIM: Style = ink(0x9a, 0x9a, 0x9a);
pub const BOLD: Style = Style::new().bold();

/// The column values line up in, so a verdict and the fields under it share an edge.
pub const FIELD: usize = 10;

/// Marks beside a verdict. Tied to colour support, which asks the same thing:
/// a pipe or NO_COLOR gets plain ASCII.
pub struct Glyphs {
    pub ok: &'static str,
    pub warn: &'static str,
    pub bad: &'static str,
    pub dot: &'static str,
}

pub fn glyphs() -> Glyphs {
    if links_supported() {
        Glyphs {
            ok: "\u{2713}",
            warn: "!",
            bad: "\u{2717}",
            dot: "\u{b7}",
        }
    } else {
        Glyphs {
            ok: "+",
            warn: "!",
            bad: "x",
            dot: "-",
        }
    }
}

/// Used when the width is unknown, which is what piping into a file looks like.
const ASSUMED_WIDTH: usize = 100;

/// How wide the terminal is, or nothing when output is not going to one. Nothing
/// is truncated in that case: a redirected report has no width to exceed.
pub fn width() -> Option<usize> {
    // COLUMNS wins, so a narrow report can be asked for and tested.
    if let Some(columns) = std::env::var_os("COLUMNS")
        && let Some(parsed) = columns.to_str().and_then(|text| text.trim().parse().ok())
        && parsed > 0
    {
        return Some(parsed);
    }
    terminal_size::terminal_size().map(|(terminal_size::Width(w), _)| w as usize)
}

/// Text from outside deplyd, such as a commit subject or a hook's complaint,
/// without the control characters that would let it move the cursor or rewrite
/// the terminal, or the direction marks that would make it read as other text.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .filter(|c| !is_direction_mark(*c))
        .collect()
}

fn is_direction_mark(c: char) -> bool {
    matches!(
        c,
        '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Cuts text to fit, marking where it was cut.
pub fn truncate(text: &str, room: usize) -> String {
    if room == 0 {
        return String::new();
    }
    let text = clean(text);
    let characters: Vec<char> = text.chars().collect();
    if characters.len() <= room {
        return text;
    }
    if room == 1 {
        return "…".to_string();
    }
    let kept: String = characters[..room - 1].iter().collect();
    format!("{}…", kept.trim_end())
}

/// Truncates to whatever room is left on the line after `used` columns.
pub fn fit(text: &str, used: usize) -> String {
    match width() {
        Some(total) => fit_to(text, used, total),
        // Not a terminal, so nothing wraps.
        None => clean(text),
    }
}

pub fn fit_to(text: &str, used: usize, total: usize) -> String {
    let room = total.saturating_sub(used);
    if room == 0 {
        // A blank column is worse than a wrapped one.
        return truncate(text, ASSUMED_WIDTH.saturating_sub(used).max(8));
    }
    truncate(text, room)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation_marks_where_it_cut() {
        assert_eq!(truncate("short", 20), "short");
        assert_eq!(truncate("exactly-ten", 11), "exactly-ten");
        assert_eq!(truncate("a longer subject line", 10), "a longer…");
    }

    #[test]
    fn truncation_handles_the_awkward_widths() {
        assert_eq!(truncate("anything", 0), "");
        assert_eq!(truncate("anything", 1), "…");
        assert_eq!(truncate("", 10), "");
    }

    #[test]
    fn truncation_counts_characters_not_bytes() {
        // A subject with accents must not be cut mid-character.
        let text = "café-naïve-über-lang";
        let cut = truncate(text, 8);
        assert!(cut.chars().count() <= 8, "got {cut:?}");
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn fitting_leaves_room_for_what_comes_before_it() {
        // 80 wide, 20 already used, so 60 characters of room.
        let text = "x".repeat(100);
        let fitted = fit_to(&text, 20, 80);
        assert_eq!(fitted.chars().count(), 60);
        assert!(fitted.ends_with('…'));
    }

    #[test]
    fn a_line_that_already_fits_is_untouched() {
        assert_eq!(fit_to("short", 20, 80), "short");
    }

    #[test]
    fn an_overfull_prefix_still_shows_something() {
        // The columns before the title can exceed the terminal on their own.
        let fitted = fit_to("a subject", 200, 80);
        assert!(!fitted.is_empty());
    }

    #[test]
    fn text_from_outside_cannot_drive_the_terminal() {
        let title = "fix: \u{1b}]0;owned\u{7} it\u{9b}2J\tdone\n";
        assert_eq!(clean(title), "fix: ]0;owned it2J\tdone");
        assert!(!truncate(title, 80).contains('\u{1b}'));
        assert!(!fit_to(title, 0, 80).contains('\u{7}'));
    }

    #[test]
    fn direction_marks_cannot_reorder_what_is_shown() {
        let title = "fix \u{202e}cod.exe\u{202c} \u{2066}a\u{2069}\u{200f}\u{061c}b";
        assert_eq!(clean(title), "fix cod.exe ab");
        assert_eq!(clean("caf\u{e9} \u{5d0}"), "caf\u{e9} \u{5d0}");
    }

    #[test]
    fn a_link_cannot_carry_escapes() {
        assert_eq!(link("PR #1\u{1b}[2J", ""), "PR #1[2J");
    }

    #[test]
    fn a_link_falls_back_to_plain_text_without_a_url() {
        assert_eq!(link("PR #1", ""), "PR #1");
    }

    #[test]
    fn web_urls_are_built_from_the_remote() {
        let base = WebBase("https://github.com/acme/widgets".into());
        assert_eq!(
            base.pull_request(412),
            "https://github.com/acme/widgets/pull/412"
        );
        assert_eq!(
            base.commit("abc123"),
            "https://github.com/acme/widgets/commit/abc123"
        );
        assert!(WebBase::default().pull_request(1).is_empty());
    }
}
