//! Tests for `wait_for_process.rs`.

use super::*;

#[test]
#[allow(clippy::disallowed_types)] // the gateway is the only place a process starts
fn a_child_in_the_callers_group_is_still_stopped_at_the_limit() {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();

    let status = wait_or_stop(&mut child, Duration::from_millis(100), false).unwrap();

    assert!(status.is_none());
    assert!(child.try_wait().unwrap().is_some());
}
