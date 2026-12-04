//! Tests for `style.rs`.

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
