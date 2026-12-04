//! Detection of workflow shapes found in public repositories, each cut down to
//! the part deplyd misread.

mod support;

use deplyd_core::command_context::Context;
use deplyd_core::settings::Settings;
use deplyd_core::workflows::facts_from_str;

fn context_of(label: &str, workflows: &[(&str, &str)]) -> Context {
    let sandbox = support::Sandbox::new(label);
    for (file, text) in workflows {
        sandbox.workflow(file, text);
    }
    Context::build(&sandbox.path(), None, Settings::default()).expect("a context")
}

fn deploy_files(context: &Context) -> Vec<&str> {
    context
        .deploy_facts()
        .map(|facts| facts.file.as_str())
        .collect()
}

const RELEASE: &str = "\
name: release
on: push
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: npm publish
";

#[test]
fn a_capitalised_deploy_name_is_a_deploy_whatever_the_file_is_called() {
    let ecs = "\
name: Deploy to Amazon ECS
on: push
jobs:
  deploy:
    runs-on: ubuntu-latest
    steps:
      - run: ./ship.sh
";
    let pipeline = "\
name: CI/CD Pipeline
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: make
";
    let context = context_of(
        "capitalised",
        &[
            ("release.yml", RELEASE),
            ("aws.yml", ecs),
            ("pipeline.yml", pipeline),
        ],
    );

    let found = deploy_files(&context);
    assert!(found.contains(&"aws.yml"), "got {found:?}");
    assert!(found.contains(&"pipeline.yml"), "got {found:?}");
}

#[test]
fn a_deploy_word_inside_another_word_is_not_a_deploy() {
    let relationship = "\
name: Relationship check
on: push
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - run: make check
";
    let context = context_of(
        "inside-a-word",
        &[("release.yml", RELEASE), ("relationship.yml", relationship)],
    );

    let found = deploy_files(&context);
    assert_eq!(found, vec!["release.yml"]);
}

#[test]
fn an_environment_named_by_an_expression_is_not_an_environment() {
    let workflow = "\
name: release
on: push
jobs:
  release:
    runs-on: ubuntu-latest
    environment: ${{ needs.plan.outputs.environment }}
    steps:
      - run: ./release.sh
  publish:
    runs-on: ubuntu-latest
    environment: pypi
    steps:
      - run: ./publish.sh
";
    let context = context_of("expression-environment", &[("release.yml", workflow)]);

    assert_eq!(context.environments, vec!["pypi"]);
}

#[test]
fn a_job_named_for_its_deploy_ships_even_through_a_deploy_hook() {
    let workflow = "\
name: Deploy Site
on: push
jobs:
  deploy-vercel:
    runs-on: ubuntu-latest
    steps:
      - run: curl -fsS -X POST \"$VERCEL_DEPLOY_HOOK\"
";
    let facts = facts_from_str("deploy-site.yml", workflow).expect("it reads");

    assert!(facts.jobs[0].deploys);
}

#[test]
fn a_byte_order_mark_does_not_hide_the_workflow() {
    let workflow = "\u{feff}# Deploy static content to GitHub Pages
name: pages
on: push
jobs:
  deploy:
    runs-on: ubuntu-latest
    environment: github-pages
    steps:
      - uses: actions/deploy-pages@v4
";
    let facts = facts_from_str("pages.yml", workflow).expect("it reads");

    assert_eq!(facts.declared_environments, vec!["github-pages"]);
}

#[test]
fn a_value_starting_on_the_line_below_its_key_reads() {
    let workflow = "\
name: release
on: pull_request
jobs:
  label:
    runs-on: ubuntu-latest
    if:
      github.event.action != 'closed' &&
      github.event.pull_request.merged
    steps:
      - uses: actions/stale@v9
        with:
          stale-issue-message:
            'Marked as stale. If this is
            still relevant, please comment.'
";
    let facts = facts_from_str("release.yml", workflow).expect("it reads");

    assert_eq!(facts.jobs[0].key, "label");
    assert_eq!(
        facts.jobs[0].step_count, 1,
        "the steps after it should survive"
    );
}

#[test]
fn a_flow_list_spanning_lines_reads() {
    let workflow = "\
name: cd
on: push
jobs:
  deploy:
    runs-on: ubuntu-latest
    strategy:
      matrix:
        target: [
          x86_64-unknown-linux-gnu,
          aarch64-apple-darwin
        ]
    steps:
      - run: ./deploy.sh
";
    let facts = facts_from_str("cd.yml", workflow).expect("it reads");

    assert_eq!(facts.jobs[0].matrix_dimensions, vec!["target"]);
}

#[test]
fn a_shared_list_of_steps_reads() {
    // GitHub Actions has accepted anchors and aliases since 2025.
    let workflow = "\
name: release
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps: &build-steps
      - uses: actions/checkout@v4
      - run: make
  deploy:
    runs-on: ubuntu-latest
    environment: production
    steps: *build-steps
";
    let facts = facts_from_str("release.yml", workflow).expect("it reads");

    assert_eq!(facts.declared_environments, vec!["production"]);
}

#[test]
fn a_separator_inside_a_block_of_text_is_not_a_new_document() {
    let workflow = "\
name: release
on: push
jobs:
  release:
    runs-on: ubuntu-latest
    environment: release
    steps:
      - uses: softprops/action-gh-release@v2
        with:
          body: |
            Notes.

            ---

            ## Provenance
";
    let facts = facts_from_str("release.yml", workflow).expect("it reads");

    assert_eq!(facts.declared_environments, vec!["release"]);
}

#[test]
fn an_action_run_from_its_docker_image_ships_like_the_action() {
    let workflow = "\
name: CI
on: push
jobs:
  release:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: docker://goreleaser/goreleaser:latest
        with:
          args: release
";
    let facts = facts_from_str("ci.yml", workflow).expect("it reads");

    assert!(facts.jobs[0].deploys);
}

#[test]
fn a_ci_workflow_with_a_release_job_is_not_refused() {
    let workflow = "\
name: CI
on: push
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - run: go test ./...
  release:
    needs: test
    runs-on: ubuntu-latest
    steps:
      - uses: docker://goreleaser/goreleaser:latest
        with:
          args: release
";
    let sandbox = support::Sandbox::new("ci-release");
    sandbox.workflow("ci.yml", workflow);
    let outcome = Context::build(&sandbox.path(), None, Settings::default());

    let Ok(context) = outcome else {
        panic!("refused: {}", outcome.err().unwrap());
    };
    assert_eq!(deploy_files(&context), vec!["ci.yml"]);
}

#[test]
fn publishing_to_a_package_store_ships() {
    let workflow = "\
name: snapcraft
on: workflow_dispatch
jobs:
  snap:
    runs-on: ubuntu-latest
    steps:
      - uses: snapcore/action-publish@v1
        with:
          snap: app.snap
  chocolatey:
    runs-on: windows-latest
    steps:
      - run: choco push app.nupkg --source https://push.chocolatey.org/
";
    let facts = facts_from_str("snapcraft.yml", workflow).expect("it reads");

    assert!(facts.jobs[0].deploys, "the snap job");
    assert!(facts.jobs[1].deploys, "the chocolatey job");
}
