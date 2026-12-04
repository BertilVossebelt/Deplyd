//! Tests for `remember.rs`.

use super::*;

#[test]
fn a_remembered_repo_is_saved_without_the_verbatim_prefix() {
    assert_eq!(without_verbatim_prefix(r"\\?\C:\code\app"), r"C:\code\app");
    assert_eq!(
        without_verbatim_prefix(r"\\?\UNC\server\share\app"),
        r"\\server\share\app"
    );
    assert_eq!(without_verbatim_prefix("/home/ada/app"), "/home/ada/app");
}
