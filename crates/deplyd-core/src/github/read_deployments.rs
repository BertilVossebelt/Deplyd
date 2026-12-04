//! Reading GitHub Deployments: the commit a run deployed, and deploys made
//! outside Actions.

use serde::Deserialize;

use crate::gateway::github_api_requests::Route;

use super::*;

#[derive(Debug, Clone, Deserialize)]
pub struct Deployment {
    pub id: u64,
    pub sha: String,
    #[serde(default)]
    pub environment: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub creator: Option<Actor>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeploymentStatus {
    #[serde(default)]
    pub log_url: Option<String>,
    /// success, failure, error, inactive, in_progress, queued or pending.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub target_url: Option<String>,
    #[serde(default)]
    pub environment_url: Option<String>,
}

pub(super) fn deployment_key(run_id: u64, environment: &str) -> String {
    format!("{run_id}|{}", environment.to_lowercase())
}

/// A deployment Actions made links back to its run from one of its statuses.
pub(super) fn made_by_actions(statuses: &[DeploymentStatus]) -> bool {
    statuses.iter().any(|status| {
        status
            .log_url
            .as_deref()
            .and_then(run_id_from_log_url)
            .is_some()
    })
}

/// A deployment in the shape of a run, from its newest status. A deployment that
/// a newer one replaced reads `inactive`, and it did deploy, so it counts as a
/// success.
pub(super) fn run_from_deployment(
    deployment: &Deployment,
    newest: Option<&DeploymentStatus>,
) -> Run {
    let state = newest
        .map(|status| status.state.as_str())
        .unwrap_or("queued");
    let (status, conclusion) = match state {
        "success" | "inactive" => ("completed", Some("success")),
        "failure" | "error" => ("completed", Some("failure")),
        "in_progress" => ("in_progress", None),
        _ => ("queued", None),
    };
    let url = newest
        .and_then(|status| {
            status
                .target_url
                .clone()
                .or_else(|| status.log_url.clone())
                .or_else(|| status.environment_url.clone())
        })
        .unwrap_or_default();
    let updated_at = newest
        .map(|status| status.created_at.clone())
        .unwrap_or_else(|| deployment.created_at.clone());

    Run {
        id: deployment.id,
        created_at: deployment.created_at.clone(),
        html_url: url,
        status: status.to_string(),
        conclusion: conclusion.map(str::to_string),
        head_sha: deployment.sha.clone(),
        name: deployment.environment.clone(),
        run_number: 0,
        triggering_actor: deployment.creator.clone(),
        updated_at,
        run_started_at: None,
        run_attempt: 1,
        workflow_file: deployment.environment.clone(),
        workflow_token: crate::workflows::token(&deployment.environment),
        needs_log: false,
        from_deployment: true,
    }
}

/// A deployment status links back to the run that created it through its log URL.
pub(super) fn run_id_from_log_url(url: &str) -> Option<u64> {
    let (_, tail) = url.split_once("/actions/runs/")?;
    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

impl GitHub {
    /// Walks an environment's deployments for the run ids that created them,
    /// recording each commit. One walk per environment, statuses together.
    pub fn deployments(&self, environment: &str) -> Vec<u64> {
        if let Ok(caches) = self.caches.lock()
            && let Some(found) = caches.deployments_asked.get(environment)
        {
            return found.clone();
        }

        let route = Route::Deployments {
            environment: (!environment.is_empty()).then(|| environment.to_string()),
            limit: DEPLOYMENTS_PER_ENVIRONMENT,
        };

        let deployments: Vec<Deployment> = match self.get(&route) {
            Ok(body) => self.parse(&body).unwrap_or_default(),
            Err(_) => {
                self.note_missed_read();
                Vec::new()
            }
        };

        let mut run_ids: Vec<u64> = Vec::new();
        let mut shas: Vec<(u64, String, String)> = Vec::new();

        for chunk in deployments.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|deployment| {
                        scope.spawn(move || {
                            let statuses =
                                self.deployment_statuses(deployment.id).unwrap_or_default();
                            (deployment, statuses)
                        })
                    })
                    .collect();

                for handle in handles {
                    let Ok((deployment, statuses)) = handle.join() else {
                        continue;
                    };
                    for status in statuses {
                        let Some(run_id) = status.log_url.as_deref().and_then(run_id_from_log_url)
                        else {
                            continue;
                        };
                        if !run_ids.contains(&run_id) {
                            run_ids.push(run_id);
                        }
                        shas.push((
                            run_id,
                            deployment.environment.clone(),
                            deployment.sha.clone(),
                        ));
                    }
                }
            });
        }

        if let Ok(mut caches) = self.caches.lock() {
            for (run_id, environment, sha) in shas {
                if sha.is_empty() {
                    continue;
                }
                caches
                    .deployment_shas
                    .entry(deployment_key(run_id, &environment))
                    .or_insert_with(|| sha.clone());
                // A run-wide entry too, used only when the environment is unknown.
                caches
                    .deployment_shas
                    .entry(deployment_key(run_id, ""))
                    .or_insert(sha);
            }
            caches
                .deployments_asked
                .insert(environment.to_string(), run_ids.clone());
        }

        run_ids
    }

    /// The environments whose newest deployment was made outside Actions, by
    /// Vercel for one. One listing, and one status request per environment.
    pub fn deployment_environments(&self) -> Vec<String> {
        // As many as one request returns: previews come by the dozen, and the
        // newest twenty can all be previews.
        let route = Route::Deployments {
            environment: None,
            limit: 100,
        };
        let deployments: Vec<Deployment> = match self.get(&route) {
            Ok(body) => self.parse(&body).unwrap_or_default(),
            Err(_) => {
                self.note_missed_read();
                Vec::new()
            }
        };

        let mut newest: Vec<&Deployment> = Vec::new();
        for deployment in &deployments {
            let seen = newest
                .iter()
                .any(|kept| kept.environment == deployment.environment);
            if !seen && !deployment.environment.is_empty() {
                newest.push(deployment);
            }
        }

        let mut found = Vec::new();
        for deployment in newest {
            let Some(statuses) = self.deployment_statuses(deployment.id) else {
                continue;
            };
            if !made_by_actions(&statuses) {
                found.push(deployment.environment.clone());
            }
        }
        found
    }

    /// The deployments of one environment that were made outside Actions, as runs,
    /// newest first. Deployments that Actions made are read through their run.
    pub fn deployment_runs(&self, environment: &str) -> Vec<Run> {
        if let Ok(caches) = self.caches.lock()
            && let Some(found) = caches.deployment_runs_asked.get(environment)
        {
            return found.clone();
        }

        let route = Route::Deployments {
            environment: Some(environment.to_string()),
            limit: DEPLOYMENTS_PER_ENVIRONMENT,
        };
        let deployments: Vec<Deployment> = match self.get(&route) {
            Ok(body) => self.parse(&body).unwrap_or_default(),
            Err(_) => {
                self.note_missed_read();
                Vec::new()
            }
        };

        // Only what the latest listing still names, so a long-lived watcher's memory
        // stays the size of one listing per environment.
        if let Ok(mut settled) = self.settled_deployments.lock() {
            settled.retain(|id, run| {
                !run.name.eq_ignore_ascii_case(environment)
                    || deployments.iter().any(|listed| listed.id == *id)
            });
        }

        let mut runs: Vec<Run> = Vec::new();
        for chunk in deployments.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|deployment| scope.spawn(move || self.deployment_run(deployment)))
                    .collect();
                for handle in handles {
                    if let Ok(Some(run)) = handle.join() {
                        runs.push(run);
                    }
                }
            });
        }

        if let Ok(mut caches) = self.caches.lock() {
            caches
                .deployment_runs_asked
                .insert(environment.to_string(), runs.clone());
        }
        runs
    }

    /// One deployment as a run, or None when Actions made it or its statuses could
    /// not be read.
    fn deployment_run(&self, deployment: &Deployment) -> Option<Run> {
        if let Ok(settled) = self.settled_deployments.lock()
            && let Some(found) = settled.get(&deployment.id)
        {
            return Some(found.clone());
        }

        let statuses = self.deployment_statuses(deployment.id)?;
        if made_by_actions(&statuses) {
            return None;
        }
        let run = run_from_deployment(deployment, statuses.first());
        if run.completed()
            && let Ok(mut settled) = self.settled_deployments.lock()
        {
            settled.insert(deployment.id, run.clone());
        }
        Some(run)
    }

    /// None when they could not be read: no statuses would read as a deployment
    /// still queued.
    fn deployment_statuses(&self, deployment_id: u64) -> Option<Vec<DeploymentStatus>> {
        let route = Route::DeploymentStatuses {
            deployment_id,
            limit: 5,
        };
        let body = self.read(&route)?;
        self.parse(&body)
    }

    /// The commit a deployment record names for a run, if one has been seen.
    pub fn deployment_sha(
        &self,
        run_id: u64,
        environment: &str,
        allow_fetch: bool,
    ) -> Option<String> {
        if let Some(found) = self.find_deployment_sha(run_id, environment) {
            return Some(found);
        }
        if !allow_fetch {
            return None;
        }
        let _ = self.deployments(environment);
        self.find_deployment_sha(run_id, environment)
    }

    fn find_deployment_sha(&self, run_id: u64, environment: &str) -> Option<String> {
        let caches = self.caches.lock().ok()?;
        if let Some(found) = caches
            .deployment_shas
            .get(&deployment_key(run_id, environment))
        {
            return Some(found.clone());
        }
        // With an environment named, stop rather than borrow another one's
        // commit: a wrong comparison reads as a real disagreement.
        if !environment.is_empty() {
            return None;
        }
        caches
            .deployment_shas
            .get(&deployment_key(run_id, ""))
            .cloned()
    }
}
