//! Tests for `github/`.

use std::sync::Mutex;

use crate::gateway::github_api_requests::{HttpError, Route, Transport};

use super::*;

fn status(state: &str, log_url: Option<&str>) -> DeploymentStatus {
    DeploymentStatus {
        log_url: log_url.map(str::to_string),
        state: state.to_string(),
        created_at: "2026-11-27T15:05:00Z".to_string(),
        target_url: Some("https://vercel.com/acme/shop/abc".to_string()),
        environment_url: None,
    }
}

fn vercel_deployment() -> Deployment {
    Deployment {
        id: 8111717504,
        sha: "b5357988f".to_string(),
        environment: "Production \u{2013} storefront".to_string(),
        created_at: "2026-11-27T15:04:00Z".to_string(),
        creator: Some(Actor {
            login: "vercel[bot]".to_string(),
        }),
    }
}

#[test]
fn a_deployment_actions_made_is_told_apart_by_its_log_url() {
    let actions = status(
        "success",
        Some("https://github.com/acme/widgets/actions/runs/10234567890"),
    );
    assert!(made_by_actions(&[actions]));
    assert!(!made_by_actions(&[status("success", None)]));
}

#[test]
fn a_deployment_reads_as_a_run_by_its_newest_status() {
    let deployment = vercel_deployment();

    let live = run_from_deployment(&deployment, Some(&status("success", None)));
    assert!(live.succeeded() && live.from_deployment);
    assert_eq!(live.head_sha, "b5357988f");
    assert_eq!(live.html_url, "https://vercel.com/acme/shop/abc");
    assert_eq!(live.actor(), "vercel[bot]");

    // Replaced by a newer one, it still deployed.
    let replaced = run_from_deployment(&deployment, Some(&status("inactive", None)));
    assert!(replaced.succeeded());

    let broken = run_from_deployment(&deployment, Some(&status("error", None)));
    assert!(broken.completed() && !broken.succeeded());

    let going = run_from_deployment(&deployment, Some(&status("in_progress", None)));
    assert!(!going.completed());

    let unknown = run_from_deployment(&deployment, None);
    assert!(!unknown.completed(), "no status yet is not a deploy");
}

#[test]
fn reads_a_run_id_out_of_a_deployment_log_url() {
    assert_eq!(
        run_id_from_log_url("https://github.com/acme/widgets/actions/runs/10234567890"),
        Some(10_234_567_890)
    );
    assert_eq!(
        run_id_from_log_url("https://github.com/acme/widgets/actions/runs/123/job/456"),
        Some(123)
    );
    assert_eq!(run_id_from_log_url("https://example.com/nothing"), None);
}

/// Lists whichever deployment ids it is told to, each a finished Vercel deploy.
struct Listing(Mutex<Vec<u64>>);

impl Transport for Listing {
    fn get(&self, route: &Route, _owner: &str, _repo: &str) -> Result<String, HttpError> {
        match route {
            Route::Deployments { .. } => {
                let ids = self.0.lock().map(|ids| ids.clone()).unwrap_or_default();
                let listed: Vec<String> = ids
                    .iter()
                    .map(|id| format!(r#"{{"id":{id},"sha":"abc","environment":"Production"}}"#))
                    .collect();
                Ok(format!("[{}]", listed.join(",")))
            }
            _ => Ok(r#"[{"state":"success"}]"#.to_string()),
        }
    }
}

#[test]
fn settled_deployments_no_longer_listed_are_forgotten() {
    let github = GitHub::new(
        Box::new(Listing(Mutex::new(vec![1, 2, 3]))),
        "acme".into(),
        "widgets".into(),
    );
    assert_eq!(github.deployment_runs("Production").len(), 3);

    let github = GitHub {
        http: Box::new(Listing(Mutex::new(vec![3, 4]))),
        ..github
    };
    github.forget();
    assert_eq!(github.deployment_runs("Production").len(), 2);

    let settled = github.settled_deployments.lock().expect("lock");
    let mut kept: Vec<u64> = settled.keys().copied().collect();
    kept.sort_unstable();
    assert_eq!(kept, vec![3, 4]);
}

#[test]
fn deployment_keys_separate_environments() {
    assert_ne!(
        deployment_key(1, "production"),
        deployment_key(1, "staging")
    );
    assert_eq!(
        deployment_key(1, "Production"),
        deployment_key(1, "production")
    );
}
