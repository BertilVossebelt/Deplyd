//! Tests for `targets/`.

use super::{ShaSource, Target, deployment_environment, strip_leading_expression};

fn scoped(scope: &[&str]) -> Target {
    Target {
        label: "API".into(),
        job: "deploy-api".into(),
        run_id: 1,
        run_url: String::new(),
        run_started_at: String::new(),
        deployed_at: String::new(),
        run_workflow_file: String::new(),
        sha: String::new(),
        sha_is_exact: true,
        sha_source: ShaSource::RunRef,
        sha_warning: String::new(),
        sha_conflict: false,
        stale: None,
        corroborated: false,
        skipped: Vec::new(),
        failed_steps: Vec::new(),
        scope: scope.iter().map(|path| (*path).to_string()).collect(),
        concerns: Vec::new(),
        server: None,
    }
}

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_string()).collect()
}

#[test]
fn a_scope_covers_its_own_directory_only() {
    let target = scoped(&["services/api"]);
    assert!(target.covers(&files(&["services/api/main.rs"])));
    assert!(target.covers(&files(&["services/api"])));
    assert!(!target.covers(&files(&["services/api-v2/main.rs"])));
    assert!(!target.covers(&files(&["services/apis.md"])));
}

#[test]
fn a_scope_written_as_a_working_directory_matches_git_paths() {
    assert!(scoped(&["./api"]).covers(&files(&["api/x.rs"])));
    assert!(scoped(&["api/"]).covers(&files(&["api/x.rs"])));
    assert!(scoped(&["."]).covers(&files(&["anything.rs"])));
}

#[test]
fn deployments_are_asked_for_under_the_declared_name() {
    assert_eq!(deployment_environment(Some("prod"), "production"), "prod");
    assert_eq!(
        deployment_environment(Some("${{ inputs.environment }}"), "production"),
        "production"
    );
    assert_eq!(deployment_environment(None, "production"), "production");
}

#[test]
fn a_scope_under_a_folder_named_at_run_time_is_read_as_the_repo_path() {
    assert_eq!(
        strip_leading_expression("${{ inputs.environment }}/src/Back-end"),
        "src/Back-end"
    );
    assert_eq!(strip_leading_expression("${{ inputs.dir }}"), "");
    assert_eq!(strip_leading_expression("services/api"), "services/api");
}
