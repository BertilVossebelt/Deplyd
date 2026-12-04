//! The tutorials and guides with example output, checked against the binary. Each
//! test builds the repository a page is written against, runs the commands it
//! shows, and fails when the page no longer shows what deplyd prints.

mod support;

use std::path::Path;

use support::{Sandbox, merged_pr_json, runs_json};

/// A deploy workflow whose image build only checks that the image builds, which
/// detection still reads as a target.
const IMAGE_CHECK_WORKFLOW: &str = "\
name: Deploy
on:
  workflow_dispatch:
jobs:
  build-image:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: docker/build-push-action@v6
        with:
          context: .
          push: false
  deploy-web:
    needs: build-image
    runs-on: ubuntu-latest
    environment: production
    steps:
      - uses: actions/checkout@v4
      - run: echo \"Deploying the web app\"
";

const IMAGE_CHECK_JOBS: &str = "{\"jobs\":[\
    {\"id\":9001,\"name\":\"build-image\",\"conclusion\":\"success\",\
     \"started_at\":\"2026-09-24T10:00:00Z\",\"steps\":[\
       {\"name\":\"Set up job\",\"conclusion\":\"success\"},\
       {\"name\":\"Run actions/checkout@v4\",\"conclusion\":\"success\"},\
       {\"name\":\"Run docker/build-push-action@v6\",\"conclusion\":\"success\"},\
       {\"name\":\"Complete job\",\"conclusion\":\"success\"}]},\
    {\"id\":9002,\"name\":\"deploy-web\",\"conclusion\":\"success\",\
     \"started_at\":\"2026-09-24T10:01:00Z\",\"steps\":[\
       {\"name\":\"Set up job\",\"conclusion\":\"success\"},\
       {\"name\":\"Run actions/checkout@v4\",\"conclusion\":\"success\"},\
       {\"name\":\"Run echo \\\"Deploying the web app\\\"\",\"conclusion\":\"success\"},\
       {\"name\":\"Complete job\",\"conclusion\":\"success\"}]}]}";

const STAGING_WORKFLOW: &str = "\
name: Deploy staging
on:
  push:
    branches: [main]
jobs:
  deploy-web:
    runs-on: ubuntu-latest
    environment: staging
    steps:
      - uses: actions/checkout@v4
      - run: echo ship
";

const PRODUCTION_WORKFLOW: &str = "\
name: Deploy production
on:
  workflow_dispatch:
jobs:
  deploy-web:
    runs-on: ubuntu-latest
    environment: production
    steps:
      - uses: actions/checkout@v4
      - run: echo ship
";

/// The repository for "Fix a wrong report": one deploy run with both jobs.
fn image_check_repository() -> Sandbox {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy.yml", IMAGE_CHECK_WORKFLOW);
    sandbox.write("index.html", "<h1>Hello</h1>");
    let deployed_sha = sandbox.commit("feat: add the home page (#1)");

    sandbox.set_origin("acme/web");
    sandbox.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    sandbox.stub("runs-deploy.yml.json", &runs_json(500, &deployed_sha));
    sandbox.stub("jobs-500.json", IMAGE_CHECK_JOBS);
    sandbox.stub(
        "pr-1.json",
        &merged_pr_json(1, "add the home page", &deployed_sha),
    );
    sandbox
}

/// The repository for "Follow a change to production": pull request #1 is on
/// staging and production, #2 only on staging.
struct TwoEnvironments {
    sandbox: Sandbox,
    second: String,
}

fn two_environments_repository() -> TwoEnvironments {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-staging.yml", STAGING_WORKFLOW);
    sandbox.workflow("deploy-production.yml", PRODUCTION_WORKFLOW);
    sandbox.write("index.html", "<h1>Hello</h1>");
    let first = sandbox.commit("feat: add the home page (#1)");
    sandbox.write("index.html", "<h1>Hello, world</h1>");
    let second = sandbox.commit("feat: greet the whole world (#2)");

    sandbox.set_origin("acme/web");
    sandbox.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    sandbox.stub("runs-deploy-staging.yml.json", &runs_json(600, &second));
    sandbox.stub("jobs-600.json", &deploy_web_jobs(9600));
    sandbox.stub("runs-deploy-production.yml.json", &runs_json(500, &first));
    sandbox.stub("jobs-500.json", &deploy_web_jobs(9500));
    sandbox.stub("pr-1.json", &merged_pr_json(1, "add the home page", &first));
    sandbox.stub(
        "pr-2.json",
        &merged_pr_json(2, "greet the whole world", &second),
    );
    TwoEnvironments { sandbox, second }
}

/// The repository for "Find what a deploy shipped": run 500 deployed pull request
/// #1, run 501 a day later deployed #2 and #3.
fn two_deploys_repository() -> Sandbox {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", PRODUCTION_WORKFLOW);
    sandbox.write("index.html", "<h1>Hello</h1>");
    let first = sandbox.commit("feat: add the home page (#1)");
    sandbox.write("index.html", "<h1>Hello, world</h1>");
    let second = sandbox.commit("feat: greet the whole world (#2)");
    sandbox.write("about.html", "<h1>About</h1>");
    let third = sandbox.commit("feat: add an about page (#3)");

    sandbox.set_origin("acme/web");
    sandbox.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let older = runs_json(500, &first).replace(
        "\"id\":500,",
        "\"id\":500,\"name\":\"Deploy production\",\"run_number\":41,",
    );
    let newer = runs_json(501, &third)
        .replace(
            "\"id\":501,",
            "\"id\":501,\"name\":\"Deploy production\",\"run_number\":42,",
        )
        .replace("2026-09-24", "2026-09-25");
    let runs = format!(
        "{{\"workflow_runs\":[{},{}]}}",
        only_the_run(&newer),
        only_the_run(&older)
    );
    sandbox.stub("runs-deploy-production.yml.json", &runs);
    sandbox.stub("jobs-500.json", &deploy_web_jobs(9500));
    let newer_jobs = deploy_web_jobs(9501).replace("2026-09-24", "2026-09-25");
    sandbox.stub("jobs-501.json", &newer_jobs);
    sandbox.stub("pr-1.json", &merged_pr_json(1, "add the home page", &first));
    sandbox.stub(
        "pr-2.json",
        &merged_pr_json(2, "greet the whole world", &second),
    );
    sandbox.stub("pr-3.json", &merged_pr_json(3, "add an about page", &third));
    sandbox
}

/// One run out of the list that `runs_json` wraps it in.
fn only_the_run(runs: &str) -> String {
    runs.trim_start_matches("{\"workflow_runs\":[")
        .trim_end_matches("]}")
        .to_string()
}

fn deploy_web_jobs(job_id: u64) -> String {
    format!(
        "{{\"jobs\":[{{\"id\":{job_id},\"name\":\"deploy-web\",\"conclusion\":\"success\",\
          \"started_at\":\"2026-09-24T10:00:00Z\",\"steps\":[\
          {{\"name\":\"Set up job\",\"conclusion\":\"success\"}},\
          {{\"name\":\"Run actions/checkout@v4\",\"conclusion\":\"success\"}},\
          {{\"name\":\"Run echo ship\",\"conclusion\":\"success\"}},\
          {{\"name\":\"Complete job\",\"conclusion\":\"success\"}}]}}]}}"
    )
}

fn page(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{} should be readable", path.display()));
    // A checkout or an editor on Windows can give the page CRLF line endings.
    text.replace("\r\n", "\n")
}

/// The code blocks on a page in one language, in the order the page shows them.
fn code_blocks(page: &str, language: &str) -> Vec<String> {
    let fence = format!(
        "```{language}
"
    );
    page.split(fence.as_str())
        .skip(1)
        .map(|block| block[..block.find("```").expect("the block ends")].to_string())
        .collect()
}

/// Lines as a page and a terminal both show them: the marks deplyd prints into a
/// pipe, single spaces, no blank lines, and shas, times and paths that differ per
/// run masked.
fn normalise(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.replace('✓', "+").replace('✗', "x").replace('·', "-"))
        .map(|line| {
            line.split_whitespace()
                .map(mask_token)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|line| !line.is_empty())
        .collect()
}

fn mask_token(token: &str) -> &str {
    let is_sha = (7..=9).contains(&token.len())
        && token.chars().all(|c| c.is_ascii_hexdigit())
        && token.chars().any(|c| c.is_ascii_digit());
    let is_date = token.len() == 10 && token.chars().all(|c| c.is_ascii_digit() || c == '-');
    let is_time = token.len() == 5 && token.as_bytes()[2] == b':';
    let is_path = token.contains('/') || token.contains('\\');

    if is_sha {
        return "<sha>";
    }
    if is_date || is_time {
        return "<time>";
    }
    if is_path {
        return "<path>";
    }
    token
}

/// Runs a command as a page shows it, and fails unless the page shows its output
/// under it.
fn assert_page_shows(page: &str, sandbox: &Sandbox, command: &str) {
    let args: Vec<&str> = command.split_whitespace().skip(1).collect();
    assert_page_shows_run(page, sandbox, command, &args);
}

/// The same, for a command the page shows with other arguments than the test
/// runs, like a script path that differs per operating system.
fn assert_page_shows_run(page: &str, sandbox: &Sandbox, command: &str, args: &[&str]) {
    let output = sandbox.deplyd_stdout(args);
    assert_page_shows_output(page, command, &output);
}

fn exit_code(sandbox: &Sandbox, command: &str) -> i32 {
    let args: Vec<&str> = command.split_whitespace().skip(1).collect();
    let (_, code) = sandbox.deplyd_stubbed(&args);
    code
}

fn assert_page_shows_output(page: &str, command: &str, output: &str) {
    let mut expected = normalise(&format!("$ {command}"));
    expected.extend(normalise(output));
    let shown = normalise(page);
    assert!(
        shown
            .windows(expected.len())
            .any(|lines| lines == expected.as_slice()),
        "the page does not show this output:
{}",
        expected.join(
            "
"
        )
    );
}

#[test]
fn the_wrong_report_tutorial_shows_what_deplyd_prints() {
    let page = page("fix-a-wrong-report.md");
    let sandbox = image_check_repository();

    assert_page_shows(&page, &sandbox, "deplyd status");

    sandbox.write(".deplyd.json", &code_blocks(&page, "json")[0]);
    assert_page_shows(&page, &sandbox, "deplyd status");
}

#[test]
fn the_follow_a_change_tutorial_shows_what_deplyd_prints() {
    let page = page("follow-a-change.md");
    let world = two_environments_repository();
    let sandbox = &world.sandbox;

    assert_page_shows(&page, sandbox, "deplyd status");
    assert_page_shows(&page, sandbox, "deplyd list environments");
    let on_staging = "deplyd status pr 2 --environment staging";
    assert_page_shows(&page, sandbox, on_staging);
    assert_eq!(exit_code(sandbox, on_staging), 1);
    assert_page_shows(&page, sandbox, "deplyd status pr 2");
    assert_eq!(exit_code(sandbox, "deplyd status pr 2"), 3);

    // Someone starts the production deploy for #2.
    sandbox.stub(
        "runs-deploy-production.yml.json",
        &runs_json(501, &world.second),
    );
    sandbox.stub("jobs-501.json", &deploy_web_jobs(9501));
    assert_page_shows(&page, sandbox, "deplyd status pr 2");
    assert_eq!(exit_code(sandbox, "deplyd status pr 2"), 1);
}

#[test]
fn the_shipped_guide_shows_what_deplyd_prints() {
    let page = page("find-what-shipped.md");
    let sandbox = two_deploys_repository();

    assert_page_shows(&page, &sandbox, "deplyd list runs");
    assert_page_shows(&page, &sandbox, "deplyd status run 501");
    assert_page_shows(&page, &sandbox, "deplyd status run 500");
}

#[test]
fn the_hook_tutorial_shows_what_deplyd_prints() {
    let page = page("write-a-hook.md");
    let sandbox = Sandbox::empty();
    let (language, file) = if cfg!(windows) {
        ("powershell", "hooks/log-event.ps1")
    } else {
        ("sh", "hooks/log-event.sh")
    };
    let scripts = code_blocks(&page, language);
    let script = sandbox.repo().join(file);
    let script_path = script.to_string_lossy().into_owned();
    let log = sandbox.repo().join("hooks/deplyd.log");

    sandbox.write(file, &scripts[0]);
    make_executable(&script);
    let add = ["hooks", "add", script_path.as_str()];
    assert_page_shows_run(
        &page,
        &sandbox,
        "deplyd hooks add ./hooks/log-event.sh",
        &add,
    );
    assert_page_shows(&page, &sandbox, "deplyd list hooks");
    assert_page_shows(&page, &sandbox, "deplyd hooks test");
    let first_log = std::fs::read_to_string(&log).expect("the hook wrote its log");
    assert_page_shows_output(&page, "cat hooks/deplyd.log", &first_log);

    sandbox.write(file, &scripts[1]);
    make_executable(&script);
    assert_page_shows(&page, &sandbox, "deplyd hooks test");
    let second_log = std::fs::read_to_string(&log).expect("the hook wrote its log");
    assert_page_shows_output(&page, "cat hooks/deplyd.log", &second_log);
}

#[cfg(unix)]
fn make_executable(script: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(not(unix))]
fn make_executable(_script: &Path) {}
