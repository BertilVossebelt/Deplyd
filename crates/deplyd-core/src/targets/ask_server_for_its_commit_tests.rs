//! Tests for `ask_server_for_its_commit.rs`.

use super::*;

const DEPLOYED: &str = "0a2f0fd1b2c3d4e5f60718293a4b5c6d7e8f9012";

#[test]
fn a_plain_answer_is_the_commit() {
    assert_eq!(read_commit(" 0A2F0FD\n", None), Some("0a2f0fd".into()));
}

#[test]
fn a_field_is_read_from_json() {
    let body = r#"{"build":{"commit":"0a2f0fd1"}}"#;
    assert_eq!(
        read_commit(body, Some("build.commit")),
        Some("0a2f0fd1".into())
    );
    assert_eq!(read_commit(body, Some("build.sha")), None);
}

#[test]
fn a_commit_inside_a_version_is_found() {
    assert_eq!(
        read_commit("0.2.829+b23de9a393", None),
        Some("b23de9a393".into())
    );
    assert_eq!(
        read_commit(r#""0.2.829+b23de9a393""#, None),
        Some("b23de9a393".into())
    );
}

#[test]
fn a_number_of_digits_only_gives_way_to_a_commit_with_letters() {
    assert_eq!(read_commit("1234567", None), Some("1234567".into()));
    assert_eq!(
        read_commit("v1 20261128 0a2f0fd", None),
        Some("0a2f0fd".into())
    );
}

#[test]
fn two_possible_commits_are_refused() {
    assert_eq!(read_commit("0a2f0fd cb3717c", None), None);
}

#[test]
fn text_that_is_not_a_commit_is_refused() {
    assert_eq!(read_commit("ok", None), None);
    assert_eq!(read_commit("abc", None), None);
    assert_eq!(read_commit("<html></html>", None), None);
}

#[test]
fn a_short_sha_matches_the_start_of_the_deployed_one() {
    let answer = Ok("0a2f0fd".to_string());
    assert_eq!(
        compare(DEPLOYED, &answer, None),
        ServerCommit::Matches("0a2f0fd".into())
    );
}

#[test]
fn another_commit_differs() {
    let answer = Ok("cb3717c".to_string());
    assert_eq!(
        compare(DEPLOYED, &answer, None),
        ServerCommit::Differs("cb3717c".into())
    );
}

#[test]
fn a_failed_request_is_unreadable() {
    let answer = Err("the server answered 503".to_string());
    assert_eq!(
        compare(DEPLOYED, &answer, None),
        ServerCommit::Unreadable("the server answered 503".into())
    );
}
