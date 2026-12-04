//! Tests for `name_targets.rs`.

use super::deployment_label;

#[test]
fn a_deployment_is_labelled_by_what_it_deployed() {
    assert_eq!(deployment_label("Production \u{2013} opg-shop"), "OPG-SHOP");
    assert_eq!(deployment_label("staging - storefront"), "STOREFRONT");
    assert_eq!(deployment_label("production"), "PRODUCTION");
}
