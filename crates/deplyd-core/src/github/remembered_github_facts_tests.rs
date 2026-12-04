//! Tests for `remembered_github_facts.rs`.

use super::*;

#[test]
fn a_disabled_cache_keeps_nothing() {
    let mut cache = Cache::disabled();
    cache.remember_sha(1, "a".repeat(40).as_str(), "");
    assert!(cache.sha_for_job(1).is_none());
    cache.save();
}

#[test]
fn the_first_answer_for_a_job_wins() {
    let mut cache = Cache::disabled();
    cache.path = std::env::temp_dir().join("deplyd-cache-test-unused.json");
    cache.remember_sha(1, "a", "");
    cache.remember_sha(1, "b", "");
    assert_eq!(cache.sha_for_job(1).map(|r| r.sha.as_str()), Some("a"));
}

#[test]
fn two_processes_saving_keep_what_each_learned() {
    let path = std::env::temp_dir().join(format!("deplyd-cache-{}-both.json", std::process::id()));
    let mut first = Cache::at(path.clone());
    let mut second = Cache::at(path.clone());
    first.remember_sha(1, "a", "");
    second.remember_sha(2, "b", "");
    first.save();
    second.save();

    let reopened = Cache::at(path);
    assert_eq!(reopened.sha_for_job(1).map(|r| r.sha.as_str()), Some("a"));
    assert_eq!(reopened.sha_for_job(2).map(|r| r.sha.as_str()), Some("b"));
}

#[test]
fn pruning_drops_the_oldest_first() {
    let mut cache = Cache::disabled();
    cache.path = std::env::temp_dir().join("deplyd-cache-test-unused.json");
    for id in 0..(MAX_ENTRIES as u64 + 10) {
        cache.remember_sha(id, "sha", "");
    }
    cache.prune();
    assert_eq!(cache.len(), MAX_ENTRIES);
    assert!(cache.sha_for_job(0).is_none(), "oldest gone");
    assert!(
        cache.sha_for_job(MAX_ENTRIES as u64 + 9).is_some(),
        "newest kept"
    );
}
