mod support;

use deplyd_core::git::Repo;
use deplyd_core::github::Cache;
use deplyd_core::github::GitHub;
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
        sha_conflict: false,
        stale: None,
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
    pr_merged_as(number, branch, "pr", "")
}

/// A merged pull request as GitHub returns it, with the merge commit it made.
fn pr_merged_as(number: u32, branch: &str, title: &str, merge: &str) -> String {
    format!(
        "{{\"number\":{number},\"title\":\"{title}\",\"state\":\"closed\",\
          \"merged_at\":\"2026-01-02T00:00:00Z\",\"merge_commit_sha\":\"{merge}\",\
          \"head\":{{\"ref\":\"{branch}\"}}}}"
    )
}

/// The same history, but merged locally, so no subject names a pull request.
fn unnamed_history(sandbox: &Sandbox) {
    sandbox.commit_at("base.txt", "base", "base", "2026-01-01T10:00:00+00:00");
    sandbox.branch("production");
    sandbox.commit_at("hotfix.txt", "fix", "hotfix", "2026-01-01T11:00:00+00:00");
    sandbox.switch("main");
    sandbox.branch("feature/widget");
    sandbox.commit_at("a.txt", "a", "first step", "2026-01-01T12:00:00+00:00");
    sandbox.commit_at("b.txt", "b", "second step", "2026-01-01T13:00:00+00:00");
    sandbox.switch("main");
    sandbox.commit_at("c.txt", "c", "direct", "2026-01-01T14:00:00+00:00");
    sandbox.merge_branch("feature/widget", "2026-01-01T15:00:00+00:00");
    sandbox.merge_branch("production", "2026-01-01T16:00:00+00:00");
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

fn ids(report: &deplyd_core::change_lists::Status) -> Vec<(&str, &str)> {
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

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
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

    let report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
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

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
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

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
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

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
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

#[test]
fn github_names_the_pull_request_of_a_merge_whose_subject_does_not() {
    let sandbox = Sandbox::new("unnamed-pr");
    unnamed_history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let sync_branches = vec!["production".to_string()];
    let feature_merge = sandbox.head_of("main~1");
    let sync_merge = sandbox.head();
    let widget = pr_merged_as(7, "feature/widget", "Add the widget", &feature_merge);
    let stub = std::sync::Arc::new(
        StubGitHub::new()
            .commit_pull_requests(&feature_merge, std::slice::from_ref(&widget))
            // The sync merge holds the widget commits too, but did not merge #7.
            .commit_pull_requests(&sync_merge, &[widget]),
    );
    let github = GitHub::new(
        Box::new(support::SharedStub(stub.clone())),
        "acme".into(),
        "widgets".into(),
    );
    let temp = TempCache::new("unnamed-pr");

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
    let mut cache = temp.open();
    report.group_merged_pull_requests(&repo, &targets, &sync_branches, &github, &mut cache);

    let titles = ids(&report);
    assert_eq!(titles[1], ("PR #7", "Add the widget"));
    assert_eq!(titles[2].1, "hotfix");
    assert_eq!(titles.len(), 4);

    // Both answers are kept, the empty one too, so a second run asks nothing.
    let asked = stub.asked_for().len();
    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
    let mut cache = temp.open();
    report.group_merged_pull_requests(&repo, &targets, &sync_branches, &github, &mut cache);
    assert_eq!(ids(&report)[1], ("PR #7", "Add the widget"));
    assert_eq!(stub.asked_for().len(), asked);
}

#[test]
fn grouping_reads_only_as_far_back_as_the_page_needs() {
    let sandbox = Sandbox::new("merged-pr-page");
    history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let sync_branches = vec!["production".to_string()];

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        1,
        1,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
    report.group_merged_pull_requests(
        &repo,
        &targets,
        &sync_branches,
        &github(),
        &mut Cache::disabled(),
    );

    // The second row is the same as when everything is grouped.
    let direct = sandbox.short(&sandbox.head_of("main~1^1"));
    assert_eq!(
        ids(&report),
        [(direct.as_str(), "direct"), ("PR #7", "Add the widget")]
    );
    assert_eq!(report.page.len(), 1);
    assert_eq!(report.page[0].id, "PR #7");
    assert!(report.partial);
}

#[test]
fn an_unnamed_merge_github_cannot_answer_for_keeps_its_rows() {
    let sandbox = Sandbox::new("unnamed-pr-offline");
    unnamed_history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];

    let mut report = deplyd_core::change_lists::status(
        &repo,
        &targets,
        None,
        50,
        0,
        200,
        deplyd_core::change_lists::ChangeOrder::Commit,
    )
    .expect("status");
    report.group_merged_pull_requests(&repo, &targets, &[], &github(), &mut Cache::disabled());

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
fn the_merged_order_lists_a_pull_request_where_it_landed() {
    let sandbox = Sandbox::new("merged-order");
    history(&sandbox);
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let sync_branches = vec!["production".to_string()];
    let temp = TempCache::new("merged-order");
    let order = deplyd_core::change_lists::ChangeOrder::Merged;

    let mut report = deplyd_core::change_lists::status(&repo, &targets, None, 50, 0, 200, order)
        .expect("status");
    let mut cache = temp.open();
    report.name_merge_rows(&repo, &targets, &sync_branches, &github(), &mut cache);

    // The widget's commits are older than the direct commit, but it was merged later.
    let direct = sandbox.short(&sandbox.head_of("main~1^1"));
    let base = sandbox.short(&sandbox.head_of("main~1^1~1"));
    assert_eq!(
        ids(&report),
        [
            ("PR #7", "Add the widget"),
            (direct.as_str(), "direct"),
            (base.as_str(), "base"),
        ]
    );
}

#[test]
fn the_merged_order_matches_the_author_of_the_commits_not_of_the_merge() {
    let sandbox = Sandbox::new("merged-order-author");
    sandbox.commit_at("base.txt", "base", "base", "2026-01-01T10:00:00+00:00");
    sandbox.branch("feature/widget");
    sandbox.set_config("user.name", "Grace Hopper");
    sandbox.commit_at("a.txt", "a", "first step", "2026-01-01T12:00:00+00:00");
    sandbox.set_config("user.name", "Ada Lovelace");
    sandbox.switch("main");
    sandbox.commit_at("c.txt", "c", "direct", "2026-01-01T14:00:00+00:00");
    sandbox.merge_pull_request(
        7,
        "feature/widget",
        "Add the widget",
        "2026-01-01T15:00:00+00:00",
    );
    let repo = Repo::discover(&sandbox.path()).expect("repo");
    let targets = [target(&sandbox.head())];
    let temp = TempCache::new("merged-order-author");
    let order = deplyd_core::change_lists::ChangeOrder::Merged;

    // Ada merged the widget, but Grace wrote it.
    let mut report =
        deplyd_core::change_lists::status(&repo, &targets, Some("Grace"), 50, 0, 200, order)
            .expect("status");
    let mut cache = temp.open();
    report.name_merge_rows(&repo, &targets, &[], &github(), &mut cache);

    assert_eq!(ids(&report), [("PR #7", "Add the widget")]);
    assert_eq!(report.live[0].author, "Grace Hopper");
}
