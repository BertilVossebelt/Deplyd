//! Tests for `read_only_git.rs`.

use super::*;

#[test]
fn a_parents_git_variables_are_cleared_and_the_rest_kept() {
    let parent = [
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "GIT_TRACE_PACKET",
        "GIT_CEILING_DIRECTORIES",
        "HOME",
        "SSH_AUTH_SOCK",
        "GIT_SSH_COMMAND",
    ]
    .map(OsString::from);

    let cleared = variables_to_clear(parent.into_iter());
    for name in [
        "GIT_DIR",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "GIT_TRACE_PACKET",
    ] {
        assert!(
            cleared.contains(&OsString::from(name)),
            "{name} reaches git"
        );
    }
    for name in [
        "GIT_CEILING_DIRECTORIES",
        "HOME",
        "SSH_AUTH_SOCK",
        "GIT_SSH_COMMAND",
    ] {
        assert!(
            !cleared.contains(&OsString::from(name)),
            "{name} was cleared"
        );
    }
}
