//! Tests for `read_rate_limit.rs`.

use super::Quota;

fn at(limit: u32, remaining: u32) -> Quota {
    Quota {
        limit,
        remaining,
        reset: 0,
    }
}

#[test]
fn what_is_spent_is_what_is_gone() {
    let quota = at(5000, 4000);
    assert_eq!(quota.used(), 1000);
    assert!((quota.spent() - 0.2).abs() < f64::EPSILON);
}

#[test]
fn a_limit_of_nothing_reads_as_spent_rather_than_dividing_by_zero() {
    let quota = at(0, 0);
    assert_eq!(quota.used(), 0);
    assert!((quota.spent() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn more_remaining_than_the_limit_does_not_wrap() {
    // Not a shape GitHub sends; saturating_sub keeps it from reading as
    // four billion used.
    let quota = at(10, 99);
    assert_eq!(quota.used(), 0);
}

#[test]
fn a_reset_already_past_is_no_wait_at_all() {
    let quota = Quota {
        limit: 5000,
        remaining: 0,
        reset: 1,
    };
    assert_eq!(quota.refills_in(), None);
}
