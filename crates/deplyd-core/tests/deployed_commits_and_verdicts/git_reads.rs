//! Reading git: a failed git call is told apart from a real no.

use deplyd_core::git::Repo;

use crate::support::{PLAIN_WORKFLOW, Sandbox};

use super::*;

#[test]
fn git_failing_to_answer_is_told_apart_from_no() {
    let world = World::new("ancestor-failed", PLAIN_WORKFLOW);
    let first = world.sandbox.head();
    let later = world.sandbox.commit("README.md", "one", "Update README");
    let unknown = "0".repeat(40);

    assert!(!world.repo.is_ancestor(&later, &first));
    assert!(!world.repo.missed_a_read(), "a real no");

    assert!(!world.repo.is_ancestor(&later, &unknown));
    assert!(world.repo.missed_a_read(), "git failing");

    assert_eq!(world.repo.commit_files(&unknown), None);
    assert!(
        world.repo.missed_a_read(),
        "no files read is not 'no files'"
    );

    let empty = world.sandbox.empty_commit("chore: nothing");
    assert_eq!(world.repo.commit_files(&empty), Some(Vec::new()));
    assert!(!world.repo.missed_a_read());
}

#[test]
fn the_remote_in_git_config_is_fetched_and_read() {
    let sandbox = Sandbox::new("other-remote");
    sandbox.commit("README.md", "one", "first");
    sandbox.add_local_remote("upstream");
    sandbox.set_config("deplyd.remote", "upstream");

    let repo = Repo::discover(&sandbox.path()).expect("a repository");
    assert_eq!(repo.remote(), "upstream");
    repo.fetch_once().expect("the fetch is allowed");
    let branch = repo.default_branch().unwrap_or_default();
    assert!(branch.starts_with("upstream/"), "got {branch}");
}

#[test]
fn a_revert_search_git_could_not_run_is_a_missed_read() {
    let world = World::new("revert-failed", PLAIN_WORKFLOW);
    let change = world.sandbox.commit("README.md", "one", "Update README");
    let unknown = "0".repeat(40);

    assert!(deplyd_core::git::find_revert(&world.repo, &change, &unknown).is_empty());
    assert!(world.repo.missed_a_read(), "git failing is not 'no revert'");

    let head = world.sandbox.head();
    assert!(deplyd_core::git::find_revert(&world.repo, &change, &head).is_empty());
    assert!(!world.repo.missed_a_read());
}

#[test]
fn an_empty_author_is_refused() {
    // git log --author='' matches everyone, reporting the team's work as one
    // person's. Asking for everyone is spelled None.
    let world = World::new("empty-author", PLAIN_WORKFLOW);
    let records = |author| {
        deplyd_core::change_lists::records(
            &world.repo,
            &["HEAD"],
            &[],
            "API",
            author,
            deplyd_core::change_lists::ChangeOrder::Commit,
        )
    };
    assert!(records(Some("   ")).is_err());
    assert!(records(None).is_ok());
}

#[test]
fn a_git_log_that_failed_is_a_missed_read_not_an_empty_history() {
    let world = World::new("log-failed", PLAIN_WORKFLOW);
    let unknown = "0".repeat(40);

    let found = deplyd_core::change_lists::records(
        &world.repo,
        &[&unknown],
        &[],
        "API",
        None,
        deplyd_core::change_lists::ChangeOrder::Commit,
    );
    assert!(found.expect("not an author problem").is_empty());
    assert!(
        world.repo.missed_a_read(),
        "git failing is not 'no commits'"
    );
    assert!(!world.repo.missed_a_read(), "asking clears it");

    let found = deplyd_core::change_lists::records(
        &world.repo,
        &["HEAD"],
        &[],
        "API",
        None,
        deplyd_core::change_lists::ChangeOrder::Commit,
    );
    assert_eq!(found.expect("records").len(), 1);
    assert!(!world.repo.missed_a_read());
}
