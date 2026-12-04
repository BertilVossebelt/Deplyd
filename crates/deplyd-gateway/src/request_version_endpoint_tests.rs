//! Tests for `request_version_endpoint.rs`.

use super::*;

#[test]
fn only_web_addresses_are_asked() {
    assert!(refuse_other_schemes("https://example.com/version").is_ok());
    assert!(refuse_other_schemes("HTTP://example.com/version").is_ok());
    assert!(refuse_other_schemes("file:///etc/passwd").is_err());
    assert!(refuse_other_schemes("ftp://example.com").is_err());
}
