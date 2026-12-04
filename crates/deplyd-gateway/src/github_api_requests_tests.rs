//! Tests for `github_api_requests.rs`.

use super::*;
use reqwest::header::HeaderMap;

#[test]
fn an_environment_name_is_encoded_into_the_query() {
    let route = Route::Deployments {
        environment: Some("Production \u{2013} opg-shop".into()),
        limit: 20,
    };
    assert_eq!(
        route.path("owner", "repo"),
        "repos/owner/repo/deployments?environment=Production%20%E2%80%93%20opg-shop&per_page=20"
    );
}

#[test]
fn owner_repo_and_workflow_are_encoded_into_the_path() {
    let route = Route::WorkflowRuns {
        workflow_file: "%2e%2e/a?b#c.yml".into(),
        limit: 5,
    };
    assert_eq!(
        route.path("own#er", "re?po%"),
        "repos/own%23er/re%3Fpo%25/actions/workflows/%252e%252e%2Fa%3Fb%23c.yml/runs?per_page=5"
    );
}

#[test]
fn a_route_is_shown_with_its_placeholders() {
    assert_eq!(
        Route::LatestRelease.to_string(),
        "GET repos/{owner}/{repo}/releases/latest"
    );
}

fn allowance(remaining: u32, reset: i64) -> Allowance {
    Allowance {
        limit: 5000,
        remaining,
        reset,
    }
}

#[test]
fn within_one_window_the_lower_allowance_is_kept() {
    let kept = newer_or_worse(Some(allowance(100, 1000)), allowance(4000, 1000));
    assert_eq!(kept, allowance(100, 1000));
    let kept = newer_or_worse(Some(allowance(4000, 1000)), allowance(100, 1000));
    assert_eq!(kept, allowance(100, 1000));
}

#[test]
fn a_new_window_replaces_the_old_allowance() {
    let kept = newer_or_worse(Some(allowance(3, 1000)), allowance(4999, 4600));
    assert_eq!(kept, allowance(4999, 4600));
}

/// Answers each request on a loopback port with `answer`, for as many requests
/// as are made. Returns the base URL.
fn answering(answer: &'static str) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            answer_one(stream, answer);
        }
    });
    format!("http://{address}")
}

fn answer_one(mut stream: std::net::TcpStream, answer: &str) {
    use std::io::{BufRead, BufReader, Write};
    let mut reader = BufReader::new(stream.try_clone().expect("a stream"));
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
        line.clear();
    }
    let _ = stream.write_all(answer.as_bytes());
}

fn get_from(answer: &'static str) -> Result<String, HttpError> {
    let http = ReadOnlyHttp::new("token".into(), answering(answer)).expect("a client");
    http.get(&Route::LatestRelease, "owner", "repo")
}

#[test]
fn a_failure_is_reported_with_its_status() {
    let answer = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let error = get_from(answer).expect_err("a failure");
    assert!(
        matches!(error, HttpError::Status { code: 404, .. }),
        "got: {error}"
    );
}

#[test]
fn a_forbidden_without_a_pause_is_reported_with_its_status() {
    let answer = "HTTP/1.1 403 Forbidden\r\nx-ratelimit-remaining: 4000\r\n\
                  Content-Length: 0\r\nConnection: close\r\n\r\n";
    let error = get_from(answer).expect_err("a failure");
    assert!(
        matches!(error, HttpError::Status { code: 403, .. }),
        "got: {error}"
    );
}

#[test]
fn a_rate_limit_is_reported_with_the_wait() {
    let answer = "HTTP/1.1 429 Too Many Requests\r\nretry-after: 7\r\n\
                  Content-Length: 0\r\nConnection: close\r\n\r\n";
    let error = get_from(answer).expect_err("a failure");
    assert!(
        matches!(error, HttpError::RateLimited { wait, .. } if wait == Duration::from_secs(7)),
        "got: {error}"
    );
}

#[test]
fn a_success_is_the_body() {
    let answer = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
    assert_eq!(get_from(answer).expect("an answer"), "{}");
}

/// Answers like GitHub does: 304 when the request names the current ETag,
/// else 200 with the body. `bodies` gives the body per request, in order.
/// Returns the base URL and the `If-None-Match` each request carried.
fn answering_with_etags(
    bodies: &'static [&'static str],
) -> (
    String,
    std::sync::Arc<std::sync::Mutex<Vec<Option<String>>>>,
) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for (body, mut stream) in bodies.iter().zip(listener.incoming().flatten()) {
            let mut reader = BufReader::new(stream.try_clone().expect("a stream"));
            let mut line = String::new();
            let mut if_none_match = None;
            while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                let lower = line.to_ascii_lowercase();
                if let Some(value) = lower.strip_prefix("if-none-match:") {
                    if_none_match = Some(value.trim().to_string());
                }
                line.clear();
            }
            let etag = format!("\"{body}\"");
            let answer = if if_none_match.as_deref() == Some(etag.as_str()) {
                "HTTP/1.1 304 Not Modified\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_string()
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nETag: {etag}\r\nContent-Length: {}\r\n\
                     Connection: close\r\n\r\n{body}",
                    body.len()
                )
            };
            seen.lock().expect("a lock").push(if_none_match);
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (format!("http://{address}"), asked)
}

#[test]
fn an_unchanged_answer_is_asked_with_its_etag_and_kept() {
    let (base, asked) = answering_with_etags(&["first", "first"]);
    let http = ReadOnlyHttp::new("token".into(), base).expect("a client");
    let route = Route::LatestRelease;

    assert_eq!(
        http.get(&route, "owner", "repo").expect("an answer"),
        "first"
    );
    assert_eq!(
        http.get(&route, "owner", "repo").expect("an answer"),
        "first"
    );
    let asked = asked.lock().expect("a lock").clone();
    assert_eq!(asked, vec![None, Some("\"first\"".to_string())]);
}

#[test]
fn a_changed_answer_replaces_the_kept_one() {
    let (base, asked) = answering_with_etags(&["first", "second", "second"]);
    let http = ReadOnlyHttp::new("token".into(), base).expect("a client");
    let route = Route::LatestRelease;

    assert_eq!(
        http.get(&route, "owner", "repo").expect("an answer"),
        "first"
    );
    assert_eq!(
        http.get(&route, "owner", "repo").expect("an answer"),
        "second"
    );
    assert_eq!(
        http.get(&route, "owner", "repo").expect("an answer"),
        "second"
    );
    let asked = asked.lock().expect("a lock").clone();
    assert_eq!(asked[2], Some("\"second\"".to_string()));
}

#[test]
fn a_log_is_never_asked_with_an_etag() {
    let (base, asked) = answering_with_etags(&["log", "log"]);
    let http = ReadOnlyHttp::new("token".into(), base).expect("a client");
    let route = Route::JobLog { job_id: 1 };

    http.get(&route, "owner", "repo").expect("an answer");
    http.get(&route, "owner", "repo").expect("an answer");
    assert_eq!(*asked.lock().expect("a lock"), vec![None, None]);
}

fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in pairs {
        map.insert(
            reqwest::header::HeaderName::from_bytes(name.as_bytes()).expect("a header name"),
            value.parse().expect("a header value"),
        );
    }
    map
}

#[test]
fn retry_after_is_taken_at_its_word() {
    let wait = asked_to_wait(&headers(&[("retry-after", "42")]));
    assert_eq!(wait, Some(Duration::from_secs(42)));
}

#[test]
fn retry_after_wins_over_the_reset_time() {
    // Secondary limits send retry-after; the hour-away reset would stop a
    // watcher for an hour over a momentary burst.
    let wait = asked_to_wait(&headers(&[
        ("retry-after", "30"),
        ("x-ratelimit-remaining", "0"),
        ("x-ratelimit-reset", "99999999999"),
    ]));
    assert_eq!(wait, Some(Duration::from_secs(30)));
}

#[test]
fn a_spent_allowance_waits_for_the_reset() {
    let soon = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock")
        .as_secs()
        + 120;
    let wait = asked_to_wait(&headers(&[
        ("x-ratelimit-remaining", "0"),
        ("x-ratelimit-reset", &soon.to_string()),
    ]))
    .expect("a wait");

    assert!(
        wait.as_secs() > 100 && wait.as_secs() <= 120,
        "about two minutes, got {}s",
        wait.as_secs()
    );
}

#[test]
fn a_reset_already_past_still_waits_a_moment() {
    let wait = asked_to_wait(&headers(&[
        ("x-ratelimit-remaining", "0"),
        ("x-ratelimit-reset", "1"),
    ]));
    assert_eq!(
        wait,
        Some(Duration::from_secs(1)),
        "never a wait of nothing"
    );
}

#[test]
fn a_forbidden_with_allowance_left_is_not_a_pause() {
    // 403 also means "you may not read this", and sleeping on that is a
    // watcher that appears to hang.
    assert_eq!(
        asked_to_wait(&headers(&[("x-ratelimit-remaining", "4999")])),
        None
    );
    assert_eq!(asked_to_wait(&headers(&[])), None);
}
