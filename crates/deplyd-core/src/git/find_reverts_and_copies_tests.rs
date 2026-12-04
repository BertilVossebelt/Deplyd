//! Tests for `find_reverts_and_copies.rs`.

use super::{reverts_subject, strip_pr_suffix};

#[test]
fn only_the_revert_form_of_a_subject_reverts_it() {
    assert!(reverts_subject("Revert \"Update README\"", "Update README"));
    assert!(reverts_subject(
        "Revert \"feat: export (#412)\" (#450)",
        "feat: export"
    ));
    assert!(!reverts_subject(
        "Revert the logo and Update README",
        "Update README"
    ));
    assert!(!reverts_subject(
        "Revert \"Update README links\"",
        "Update README"
    ));
}

#[test]
fn a_squash_merge_subject_loses_its_pull_request_number() {
    assert_eq!(
        strip_pr_suffix("feat(billing): add invoice export (#412)"),
        "feat(billing): add invoice export"
    );
}

#[test]
fn a_subject_without_one_is_left_alone() {
    assert_eq!(strip_pr_suffix("plain subject"), "plain subject");
    assert_eq!(
        strip_pr_suffix("mentions (#notanumber)"),
        "mentions (#notanumber)"
    );
}
