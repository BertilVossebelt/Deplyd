//! Tests for `command_context.rs`.

use super::{resolve_alias, split_deployment_environment};

#[test]
fn a_vercel_environment_splits_into_its_kind_and_project() {
    let (kind, project) = split_deployment_environment("Production \u{2013} opg-shop");
    assert_eq!((kind, project), ("Production", "opg-shop"));
    assert_eq!(resolve_alias(kind), "production");

    // The project part may hold an alias word; only the kind decides.
    let (kind, _) = split_deployment_environment("Preview \u{2013} live-chat");
    assert_eq!(resolve_alias(kind), "preview");

    assert_eq!(
        split_deployment_environment("staging"),
        ("staging", "staging")
    );
}

#[test]
fn an_alias_inside_a_longer_word_is_not_that_environment() {
    assert_eq!(resolve_alias("delivery"), "delivery");
    assert_eq!(resolve_alias("latest"), "latest");
    assert_eq!(resolve_alias("evaluation"), "evaluation");
    assert_eq!(resolve_alias("devops-tools"), "devops-tools");
    assert_eq!(resolve_alias("product"), "product");
}

#[test]
fn an_alias_as_a_word_of_its_own_still_folds() {
    assert_eq!(resolve_alias("production-api"), "production");
    assert_eq!(resolve_alias("prod"), "production");
    assert_eq!(resolve_alias("eu_live"), "production");
    assert_eq!(resolve_alias("Test"), "test");
    assert_eq!(resolve_alias("uatWeb"), "acceptance");
    assert_eq!(resolve_alias("dev"), "development");
}
