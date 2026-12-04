//! Tests for `verdict/`.

use super::*;

#[test]
fn exit_codes_match_what_the_docs_promise() {
    assert_eq!(exit_code(Status::Verified), 0);
    assert_eq!(exit_code(Status::Deplyd), 1);
    assert_eq!(exit_code(Status::NotDeplyd), 3);
    assert_eq!(exit_code(Status::NotCovered), 3);
    assert_eq!(exit_code(Status::Likely), 7);
    assert_eq!(exit_code(Status::Uncertain), 8);
    assert_eq!(exit_code(Status::Unlikely), 9);
    assert_eq!(exit_code(Status::Unknown), 10);
}

#[test]
fn the_scale_runs_from_live_to_not_live() {
    // A change takes the lowest verdict of its targets, so the order is the rule.
    let mut statuses = vec![
        Status::NotDeplyd,
        Status::Unknown,
        Status::Deplyd,
        Status::Unlikely,
        Status::Verified,
        Status::Uncertain,
        Status::Likely,
    ];
    statuses.sort();
    assert_eq!(
        statuses,
        vec![
            Status::Verified,
            Status::Deplyd,
            Status::Likely,
            Status::Uncertain,
            Status::Unknown,
            Status::Unlikely,
            Status::NotDeplyd,
        ]
    );
}
