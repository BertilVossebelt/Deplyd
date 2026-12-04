//! Reading workflow runs, their jobs and the jobs' logs.

use serde::Deserialize;

use crate::gateway::github_api_requests::{HttpError, Route};

use super::*;

#[derive(Debug, Clone, Deserialize)]
struct RunsResponse {
    #[serde(default)]
    workflow_runs: Vec<Run>,
}

#[derive(Debug, Clone, Deserialize)]
struct JobsResponse {
    #[serde(default)]
    total_count: usize,
    #[serde(default)]
    jobs: Vec<Job>,
}

impl GitHub {
    /// Recent runs of one workflow.
    pub fn runs_for_workflow(
        &self,
        workflow_file: &str,
        look_back: u32,
    ) -> Result<Vec<Run>, HttpError> {
        let body = self.get(&Route::WorkflowRuns {
            workflow_file: workflow_file.to_string(),
            limit: look_back,
        })?;
        let parsed: RunsResponse = serde_json::from_str(&body)
            .map_err(|error| HttpError::Transport(format!("unreadable runs: {error}")))?;
        Ok(parsed.workflow_runs)
    }

    /// Empty when the request failed, and the failure remembered: callers want a
    /// list to get on with, a watcher wants to know this was not an answer.
    fn runs_or_none(&self, workflow_file: &str, look_back: u32) -> Vec<Run> {
        match self.runs_for_workflow(workflow_file, look_back) {
            Ok(found) => found,
            Err(_) => {
                self.note_missed_read();
                Vec::new()
            }
        }
    }

    /// Recent runs of several workflows at once: they have nothing to do with
    /// each other, so waiting for each in turn was six round trips.
    pub fn runs_for_workflows(&self, workflows: &[WorkflowRequest]) -> Vec<(usize, Vec<Run>)> {
        let mut collected: Vec<(usize, Vec<Run>)> = Vec::new();

        for chunk in workflows.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|request| {
                        scope.spawn(move || {
                            let found = self.runs_or_none(&request.file, request.look_back);
                            (request.index, found)
                        })
                    })
                    .collect();

                for handle in handles {
                    if let Ok(found) = handle.join() {
                        collected.push(found);
                    }
                }
            });
        }

        collected.sort_by_key(|(index, _)| *index);
        collected
    }

    /// Several job logs at once: these are the large, slow requests.
    pub fn prefetch_logs(&self, job_ids: &[u64]) {
        let pending: Vec<u64> = {
            let Ok(caches) = self.caches.lock() else {
                return;
            };
            job_ids
                .iter()
                .copied()
                .filter(|id| !caches.logs.contains_key(id))
                .collect()
        };

        for chunk in pending.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|job_id| {
                        let id = *job_id;
                        scope.spawn(move || (id, self.get(&Route::JobLog { job_id: id }).ok()))
                    })
                    .collect();

                for handle in handles {
                    if let Ok((job_id, log)) = handle.join()
                        && let Ok(mut caches) = self.caches.lock()
                    {
                        caches.logs.insert(job_id, log);
                    }
                }
            });
        }
    }

    /// The jobs of a run, cached: several targets come from one run.
    pub fn jobs(&self, run_id: u64) -> Vec<Job> {
        if let Some(found) = self
            .caches
            .lock()
            .ok()
            .and_then(|caches| caches.jobs.get(&run_id).cloned())
        {
            return found;
        }

        let jobs = self.fetch_jobs_uncached(run_id);
        if let Ok(mut caches) = self.caches.lock() {
            caches.jobs.insert(run_id, jobs.clone());
        }
        jobs
    }

    /// Several runs' jobs at once: the call is small, the waiting is latency.
    pub fn prefetch_jobs(&self, run_ids: &[u64]) {
        let pending: Vec<u64> = {
            let Ok(caches) = self.caches.lock() else {
                return;
            };
            run_ids
                .iter()
                .copied()
                .filter(|id| !caches.jobs.contains_key(id))
                .collect()
        };

        for chunk in pending.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|run_id| {
                        let id = *run_id;
                        scope.spawn(move || (id, self.fetch_jobs_uncached(id)))
                    })
                    .collect();

                for handle in handles {
                    if let Ok((run_id, jobs)) = handle.join()
                        && let Ok(mut caches) = self.caches.lock()
                    {
                        caches.jobs.insert(run_id, jobs);
                    }
                }
            });
        }
    }

    /// Every job of a run, over as many pages as GitHub splits them into.
    fn fetch_jobs_uncached(&self, run_id: u64) -> Vec<Job> {
        let mut jobs = Vec::new();
        for page in 1..=MAX_JOB_PAGES {
            let Some(parsed) = self
                .read(&Route::RunJobs { run_id, page })
                .and_then(|body| self.parse::<JobsResponse>(&body))
            else {
                break;
            };

            let on_this_page = parsed.jobs.len();
            jobs.extend(parsed.jobs);
            if on_this_page < JOBS_PER_PAGE || jobs.len() >= parsed.total_count {
                break;
            }
        }
        jobs
    }

    /// One job's log as plain text. Per job, not per run: the run endpoint sends
    /// a zip told apart by a text column, which could hand one matrix leg
    /// another's commit.
    pub fn job_log(&self, job_id: u64) -> Option<String> {
        if let Ok(caches) = self.caches.lock()
            && let Some(found) = caches.logs.get(&job_id)
        {
            return found.clone();
        }

        let log = self.read(&Route::JobLog { job_id });
        if let Ok(mut caches) = self.caches.lock() {
            caches.logs.insert(job_id, log.clone());
        }
        log
    }
}
