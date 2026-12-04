//! Tests for `command_context.rs`.

use super::{names_an_alias, segments, unglue};

#[test]
fn an_alias_glued_to_a_deploy_word_still_matches() {
    assert_eq!(unglue("deployprod").as_deref(), Some("prod"));
    assert_eq!(unglue("deploytostaging").as_deref(), Some("staging"));
    assert_eq!(unglue("livereleases"), None);
    assert_eq!(unglue("prodrelease").as_deref(), Some("prod"));
    assert_eq!(unglue("deploy"), None);
    assert_eq!(unglue("delivery"), None);
}

#[test]
fn a_workflow_name_matches_an_alias_by_whole_words() {
    let words = segments("deploy-latest.yml Deploy latest");
    assert!(!names_an_alias(&words, &["test", "qa"]));

    let words = segments("deploy-test.yml Deploy test");
    assert!(names_an_alias(&words, &["test", "qa"]));

    // A name of several words matches as a run of them.
    let words = segments("deploy-eu-west.yml Deploy");
    assert!(names_an_alias(&words, &["eu-west"]));
    assert!(!names_an_alias(&words, &["west-eu"]));
}
