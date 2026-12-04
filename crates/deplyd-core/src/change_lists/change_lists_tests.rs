//! Tests for `change_lists/`.

use super::*;

#[test]
fn a_squash_merged_commit_shows_its_pull_request() {
    let (id, title, number) = format_entry("a1b2c3d", "feat: add export (#412)");
    assert_eq!(id, "PR #412");
    assert_eq!(title, "feat: add export");
    assert_eq!(number, Some(412));
}

#[test]
fn a_commit_with_no_pull_request_shows_its_sha() {
    let (id, title, number) = format_entry("a1b2c3d", "hotfix straight to main");
    assert_eq!(id, "a1b2c3d");
    assert_eq!(title, "hotfix straight to main");
    assert_eq!(
        number, None,
        "a plain commit has no pull request to link to"
    );
}

#[test]
fn a_trailing_parenthesis_that_is_not_a_number_is_left_alone() {
    let (id, _, _) = format_entry("a1b2c3d", "tidy up (see #412)");
    assert_eq!(id, "a1b2c3d");
}

#[test]
fn a_commit_in_two_targets_is_one_row_labelled_combined() {
    let records = vec![
        Record {
            sha: "aaa".into(),
            author: "Ada".into(),
            when: 200,
            date: "2026-01-02 10:00".into(),
            subject: "shared change".into(),
            label: "API".into(),
        },
        Record {
            sha: "aaa".into(),
            author: "Ada".into(),
            when: 200,
            date: "2026-01-02 10:00".into(),
            subject: "shared change".into(),
            label: "WEB".into(),
        },
        Record {
            sha: "bbb".into(),
            author: "Grace".into(),
            when: 100,
            date: "2026-01-01 09:00".into(),
            subject: "api only".into(),
            label: "API".into(),
        },
    ];

    let merged = merge_records(&records);
    assert_eq!(
        merged.len(),
        2,
        "the shared commit should collapse to one row"
    );
    assert_eq!(merged[0].label, "COMBINED");
    assert_eq!(merged[0].sha, "aaa");
    assert_eq!(merged[1].label, "API", "newest first");
}

#[test]
fn grouping_holds_up_when_the_same_commit_is_far_apart() {
    // Two records for one commit with a thousand between them.
    let mut records = Vec::new();
    records.push(record("same", 1_000, "API"));
    for index in 0..1_000 {
        records.push(record(&format!("c{index}"), 500 - index, "API"));
    }
    records.push(record("same", 1_000, "WEB"));

    let merged = merge_records(&records);
    assert_eq!(merged.len(), 1_001, "one row per commit");
    assert_eq!(merged[0].sha, "same", "newest first");
    assert_eq!(merged[0].label, "COMBINED", "both targets, one row");
}

fn record(sha: &str, when: i64, label: &str) -> Record {
    Record {
        sha: sha.into(),
        author: "Ada".into(),
        when,
        date: "2026-01-02 10:00".into(),
        subject: format!("change {sha}"),
        label: label.into(),
    }
}

#[test]
fn an_empty_list_has_no_oldest_moment() {
    assert_eq!(oldest(&[]), None);
}
