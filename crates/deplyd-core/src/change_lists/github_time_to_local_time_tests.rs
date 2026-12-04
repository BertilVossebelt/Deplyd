//! Tests for `github_time_to_local_time.rs`.

use super::*;

#[test]
fn a_utc_stamp_becomes_a_local_one() {
    // Whatever this machine's zone is, the same instant written two ways has
    // to come out the same - which is the whole point of converting.
    let utc = local_minute("2026-09-28T19:52:40Z").expect("parses");
    let offset = local_minute("2026-09-28T21:52:40+02:00").expect("parses");
    assert_eq!(utc, offset);
    assert_eq!(utc.len(), 16, "YYYY-MM-DD HH:MM, got {utc:?}");
}

#[test]
fn anything_unparseable_is_nothing_rather_than_a_guess() {
    assert_eq!(local_minute(""), None);
    assert_eq!(local_minute("yesterday"), None);
    assert_eq!(local_minute("2026-09-28"), None);
}
