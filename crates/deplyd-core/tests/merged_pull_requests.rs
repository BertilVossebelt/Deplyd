mod support;

use deplyd_core::cache::Cache;
use deplyd_core::github::GitHub;
use deplyd_core::repo::Repo;
use deplyd_core::targets::{ShaSource, Target};
use support::{Sandbox, StubGitHub, TempCache};

fn target(sha: &str) -> Target {
    Target {
        label: "API".to_string(),
        job: "deploy".to_string(),
        run_id: 1,
        run_url: String::new(),
        run_started_at: String::new(),
        deployed_at: String::new(),
        run_workflow_file: String::new(),
        sha: sha.to_string(),
        sha_is_exact: true,
        sha_source: ShaSource::RunRef,
        sha_warning: String::new(),
        corroborated: false,
        skipped: Vec::new(),
        failed_steps: Vec::new(),
        scope: Vec::new(),
        concerns: Vec::new(),
        server: None,
    }
}

/// main: a direct commit, a feature merged as #7, a production sync merged as #8.
fn history(sandbox: &Sandbox) {
    sandbox.commit_at("base.txt", "base", "base", "2026-01-01T10:00:00+00:00");
    sandbox.branch("production");
    sandbox.commit_at("hotfix.txt", "fix", "hotfix", "2026-01-01T11:00:00+00:00");
    sandbox.switch("main");
    sandbox.branch("feature/widget");
    sandbox.commit_at("a.txt", "a", "first step", "2026-01-01T12:00:00+00:00");
    sandbox.commit_at("b.txt", "b", "second step", "2026-01-01T13:00:00+00:00");
    sandbox.switch("main");
    sandbox.commit_at("c.txt", "c", "direct", "2026-01-01T14:00:00+00:00");
    sandbox.merge_pull_request(
        7,
        "feature/widget",
        "Add the widget",
        "2026-01-01T15:00:00+00:00",
    );
    sandbox.merge_pull_request(
        8,
        "production",
        "Sync production",
        "2026-01-01T16:00:00+00:00",
    );
}

fn github() -> GitHub {
    GitHub::new(Box::new(StubGitHub::new()), "acme".into(), "widgets".into())
}

fn pr_from(number: u32, branch: &str) -> String {
    format!(
        "{{\"number\":{number},\"title\":\"pr\",\"state\":\"closed\",          \"merged_at\":\"2026-01-02T00:00:00Z\",\"head\":{{\"ref\":\"{branch}\"}}}}"
    )
}

/// The same history, but merged with the pull request title as the subject.
fn titled_history(sandbox: &Sandbox) {
    sandbox.commit_at("base.txt", "base", "base", "2026-01-01T10:00:00+00:00");
    sandbox.branch("production");
    sandbox.commit_at("hotfix.txt", "fix", "hotfix", "2026-01-01T11:00:00+00:00");
    sandbox.switch("main");
    sandbox.branch("feature/widget");
    sandbox.commit_at("a.txt", "a", "first step", "2026-01-01T12:00:00+00:00");
    sandbox.commit_at("b.txt", "b", "second step", "2026-01-01T13:00:00+00:00");
    sandbox.switch("main");
    sandbox.commit_at("c.txt", "c", "direct", "2026-01-01T14:00:00+00:00");
    sandbox.merge_pull_request_titled(
        7,
        "feature/widget",
        "Add the widget",
        "2026-01-01T15:00:00+00:00",
    );
    sandbox.merge_pull_request_titled(
        8,
        "production",
        "Sync production",
        "2026-01-01T16:00:00+00:00",
    );
}

fn ids(report: &deplyd_core::report::Status) -> Vec<(&str, &str)> {
    report
        .live
        .iter()
        .map(|entry| (entry.id.as_str(), entry.title.as_str()))
        .collect()
}

#[test]
fn the_commits_of_a_merged_pull_request_become_one_row() {
    let sandbox = Sandbox::new("merged-pr");
    history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let sync_branches = vec!["production".to_string()];
    let temp = TempCache::new("merged-pr");

    let mut report =
        deplyd_core::report::status(&repo, &targets, None, 50, 0, 200).expect("status");
    let mut cache = temp.open();
    report.group_merged_pull_requests(&repo, &targets, &sync_branches, &github(), &mut cache);

    // The sync pull request claims nothing, so the hotfix keeps its own row.
    let direct = sandbox.short(&sandbox.head_of("main~1^1"));
    let hotfix = sandbox.short(&sandbox.head_of("production"));
    let base = sandbox.short(&sandbox.head_of("main~1^1~1"));
    assert_eq!(
        ids(&report),
        [
            (direct.as_str(), "direct"),
            ("PR #7", "Add the widget"),
            (hotfix.as_str(), "hotfix"),
            (base.as_str(), "base"),
        ]
    );
    assert_eq!(report.page.len(), 4);

    // The merge commit proved the branch, so no GitHub lookup is needed for it.
    assert_eq!(cache.branch_for_pull_request(7), Some("feature/widget"));

    // A second run finds the commits on disk.
    let cache = temp.open();
    let merge = sandbox.head_of("main~1");
    assert_eq!(
        cache.commits_for_merge(&merge).map(<[String]>::len),
        Some(2)
    );
}

#[test]
fn without_the_setting_each_commit_keeps_its_row() {
    let sandbox = Sandbox::new("merged-pr-off");
    history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];

    let report = deplyd_core::report::status(&repo, &targets, None, 50, 0, 200).expect("status");
    let titles: Vec<&str> = report
        .live
        .iter()
        .map(|entry| entry.title.as_str())
        .collect();
    assert_eq!(
        titles,
        ["direct", "second step", "first step", "hotfix", "base"]
    );
}

#[test]
fn a_disabled_cache_still_groups() {
    let sandbox = Sandbox::new("merged-pr-nocache");
    history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];

    let mut report =
        deplyd_core::report::status(&repo, &targets, None, 50, 0, 200).expect("status");
    report.group_merged_pull_requests(&repo, &targets, &[], &github(), &mut Cache::disabled());
    let found: Vec<&str> = report.live.iter().map(|entry| entry.id.as_str()).collect();
    assert!(found.contains(&"PR #7"), "got {found:?}");
    // Without sync branches the sync pull request claims the hotfix too.
    assert!(found.contains(&"PR #8"), "got {found:?}");
}

#[test]
fn a_merge_with_the_pull_request_title_as_subject_becomes_one_row() {
    let sandbox = Sandbox::new("titled-pr");
    titled_history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let sync_branches = vec!["production".to_string()];
    let stub = StubGitHub::new()
        .pull_request(7, &pr_from(7, "feature/widget"))
        .pull_request(8, &pr_from(8, "production"));
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    let mut report =
        deplyd_core::report::status(&repo, &targets, None, 50, 0, 200).expect("status");
    let mut cache = Cache::disabled();
    report.group_merged_pull_requests(&repo, &targets, &sync_branches, &github, &mut cache);

    // GitHub named the sync branch, so the sync pull request claims nothing.
    let titles: Vec<(&str, &str)> = ids(&report);
    assert_eq!(titles[1], ("PR #7", "Add the widget"));
    assert_eq!(titles[2].1, "hotfix");
    assert_eq!(titles.len(), 4);
}

#[test]
fn a_titled_merge_with_an_unknown_branch_claims_nothing() {
    let sandbox = Sandbox::new("titled-pr-unknown");
    titled_history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let sync_branches = vec!["production".to_string()];

    let mut report =
        deplyd_core::report::status(&repo, &targets, None, 50, 0, 200).expect("status");
    let mut cache = Cache::disabled();
    report.group_merged_pull_requests(&repo, &targets, &sync_branches, &github(), &mut cache);

    // It could be a sync, and grouping it would hide the changes it carries.
    let titles: Vec<&str> = report
        .live
        .iter()
        .map(|entry| entry.title.as_str())
        .collect();
    assert_eq!(
        titles,
        ["direct", "second step", "first step", "hotfix", "base"]
    );
}
