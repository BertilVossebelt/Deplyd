//! Fitting text to the terminal's width, and cleaning what does not belong in it.

/// Used when the width is unknown, which is what piping into a file looks like.
pub const ASSUMED_WIDTH: usize = 100;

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

pub fn is_direction_mark(c: char) -> bool {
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
