//! Reading the command line.

use super::*;
use clap::Parser;

#[test]
fn a_pull_request_number_may_be_pasted_with_its_hash() {
    assert_eq!(read_pull_request_number(Some(&"412".to_string())), Ok(412));
    assert_eq!(read_pull_request_number(Some(&"#412".to_string())), Ok(412));
}

#[test]
fn a_run_id_may_be_pasted_as_its_url() {
    let url = "https://github.com/acme/widgets/actions/runs/12345678901/job/987?pr=1";
    assert_eq!(
        read_run_id(Some(&"12345678901".to_string())),
        Ok(12345678901)
    );
    assert_eq!(read_run_id(Some(&url.to_string())), Ok(12345678901));
    assert!(read_run_id(Some(&"#204".to_string())).is_err());
    assert!(read_run_id(Some(&" ".to_string())).is_err());
}

#[test]
fn anything_that_is_not_a_number_is_named_before_gh_is_looked_for() {
    assert!(read_pull_request_number(Some(&"abc".to_string())).is_err());
    assert!(read_pull_request_number(Some(&"0".to_string())).is_err());
    assert!(read_pull_request_number(Some(&"-3".to_string())).is_err());
    assert!(read_pull_request_number(None).is_err());
}

#[test]
fn an_option_is_only_offered_by_the_verbs_that_act_on_it() {
    // --json reaches a verdict, so only the two verbs that reach one take it.
    assert!(Cli::try_parse_from(["deplyd", "status", "--json"]).is_ok());
    assert!(Cli::try_parse_from(["deplyd", "watch", "--json"]).is_ok());
    assert!(Cli::try_parse_from(["deplyd", "config", "--json"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "list", "authors", "--json"]).is_err());

    // --force only rewrites the file that config init writes.
    assert!(Cli::try_parse_from(["deplyd", "config", "init", "--force"]).is_ok());
    assert!(Cli::try_parse_from(["deplyd", "config", "--force"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "status", "--force"]).is_err());

    // Paging belongs to a listing, not to a question about one repo.
    assert!(Cli::try_parse_from(["deplyd", "status", "-T", "5"]).is_ok());
    assert!(Cli::try_parse_from(["deplyd", "config", "-T", "5"]).is_err());

    // A watch reports every change, so there is nothing to page.
    assert!(Cli::try_parse_from(["deplyd", "watch", "-T", "5"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "watch", "-S", "5"]).is_err());

    // Of the listings only runs narrows to an environment, and none to an author.
    let runs = Cli::try_parse_from(["deplyd", "list", "runs", "-E", "prod"]).expect("runs");
    assert_eq!(runs.command.options().environment.as_deref(), Some("prod"));
    for line in [
        &["deplyd", "list", "authors", "-E", "prod"][..],
        &["deplyd", "list", "environments", "-E", "prod"],
        &["deplyd", "list", "runs", "-A", "Ada"],
        &["deplyd", "list", "runs", "--anyone"],
    ] {
        assert!(Cli::try_parse_from(line).is_err(), "{line:?}");
    }
}

#[test]
fn the_gathered_options_carry_what_the_verb_was_given() {
    let parsed = Cli::try_parse_from(["deplyd", "status", "-E", "prod", "-T", "3", "-J"])
        .expect("documented shape");
    let options = parsed.command.options();
    assert_eq!(options.environment.as_deref(), Some("prod"));
    assert_eq!(options.take, Some(3));
    assert!(options.json);
    assert!(!options.force);

    // A verb that never offers an option still reports its default.
    let listing = Cli::try_parse_from(["deplyd", "list", "authors"]).expect("list authors");
    let options = listing.command.options();
    assert_eq!(options.take, None);
    assert!(!options.json);
}

#[test]
fn what_boot_remembers_can_be_found_and_stopped_again() {
    let given: Vec<String> = ["watch", "-E", "production", "--at-login"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let kept = args_for_startup(&given, "/repo");

    assert!(
        !kept.iter().any(|arg| arg == "--at-login"),
        "or every boot would register another one: {kept:?}"
    );
    assert!(
        kept.iter().any(|arg| arg == "--background"),
        "without it boot starts a watch with no record, which nothing can              list or stop: {kept:?}"
    );
    assert!(kept.iter().any(|arg| arg == "--repo-path"), "{kept:?}");
    assert!(kept.iter().any(|arg| arg == "/repo"), "{kept:?}");

    // What it was asked to watch survives.
    assert!(kept.iter().any(|arg| arg == "production"), "{kept:?}");
}

#[test]
fn a_watcher_runs_what_boot_remembers_without_starting_another() {
    let given: Vec<String> = ["watch", "-E", "production", "--at-login"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let remembered = args_for_startup(&given, "/repo");
    let run = args_for_watcher(&remembered, "/repo");

    assert!(
        !run.iter()
            .any(|arg| arg == "--background" || arg == "--at-login"),
        "or the watcher detaches yet again: {run:?}"
    );
    assert_eq!(
        run.iter().filter(|a| a.as_str() == "--repo-path").count(),
        1,
        "{run:?}"
    );
    assert!(run.iter().any(|arg| arg == "/repo"), "{run:?}");
    assert!(run.iter().any(|arg| arg == "production"), "{run:?}");
}

#[test]
fn a_watch_at_boot_does_not_register_itself_again() {
    let given: Vec<String> = ["watch", "--anyone", "--at-boot"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let kept = args_for_startup(&given, "/repo");
    assert!(!kept.iter().any(|arg| arg == "--at-boot"), "{kept:?}");
    assert!(kept.iter().any(|arg| arg == "--background"), "{kept:?}");

    let run = args_for_watcher(&kept, "/repo");
    assert!(!run.iter().any(|arg| arg == "--background"), "{run:?}");

    let parsed = Cli::try_parse_from(["deplyd", "watch", "--at-boot"]).expect("shape");
    assert!(should_detach(&parsed.command), "it implies the background");
    assert!(
        Cli::try_parse_from(["deplyd", "watch", "--at-boot", "--at-login"]).is_err(),
        "one or the other"
    );
    assert!(
        Cli::try_parse_from(["deplyd", "watch", "--at-startup"]).is_err(),
        "the old name is gone"
    );
}

#[test]
fn boot_does_not_inherit_one_run_s_identity() {
    // --watcher-id names a single run. Replayed at boot it would stamp a
    // record made months ago, so the new watcher would be invisible.
    let given: Vec<String> = ["watch", "--watcher-id", "abc123", "--at-login"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let kept = args_for_startup(&given, "/repo");

    assert!(
        !kept.iter().any(|arg| arg == "--watcher-id"),
        "the flag must go: {kept:?}"
    );
    assert!(
        !kept.iter().any(|arg| arg == "abc123"),
        "and its value with it, or clap reads it as something else: {kept:?}"
    );
    assert!(kept.iter().any(|arg| arg == "--background"), "{kept:?}");
}

#[test]
fn boot_does_not_repeat_what_was_already_given() {
    let given: Vec<String> = ["watch", "-B", "--repo-path", "/elsewhere"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let kept = args_for_startup(&given, "/repo");

    assert_eq!(
        kept.iter().filter(|a| a.as_str() == "--repo-path").count(),
        1,
        "two of them and clap takes the wrong one: {kept:?}"
    );
    assert!(
        !kept.iter().any(|arg| arg == "--background"),
        "-B is already the same thing: {kept:?}"
    );
    assert!(kept.iter().any(|arg| arg == "/repo"), "{kept:?}");
    assert!(!kept.iter().any(|arg| arg == "/elsewhere"), "{kept:?}");
}

#[test]
fn a_short_repo_path_is_pinned_once() {
    for given in [
        vec!["watch", "-R", "../app", "--at-login"],
        vec!["watch", "-R../app", "--at-login"],
    ] {
        let given: Vec<String> = given.iter().map(|s| s.to_string()).collect();
        let kept = args_for_startup(&given, "/repo");

        assert!(!kept.iter().any(|arg| arg.starts_with("-R")), "{kept:?}");
        assert!(!kept.iter().any(|arg| arg.contains("../app")), "{kept:?}");
        assert!(kept.iter().any(|arg| arg == "/repo"), "{kept:?}");
    }
}

#[test]
fn a_repo_path_given_with_an_equals_sign_is_pinned_once() {
    let given: Vec<String> = [
        "watch",
        "--repo-path=../app",
        "--watcher-id=abc123",
        "--at-login",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let remembered = args_for_startup(&given, "/repo");
    let run = args_for_watcher(&remembered, "/repo");

    for args in [&remembered, &run] {
        assert_eq!(
            args.iter().filter(|a| a.starts_with("--repo-path")).count(),
            1,
            "{args:?}"
        );
        assert!(!args.iter().any(|arg| arg.contains("../app")), "{args:?}");
        assert!(!args.iter().any(|arg| arg.contains("abc123")), "{args:?}");
        assert!(args.iter().any(|arg| arg == "/repo"), "{args:?}");

        let line = std::iter::once("deplyd".to_string()).chain(args.iter().cloned());
        assert!(Cli::try_parse_from(line).is_ok(), "clap refuses {args:?}");
    }
}

#[test]
fn a_watcher_never_asks_for_another_watcher() {
    // The child is started with the same line minus the flags, but the id
    // settles it: whatever survives, a copy that knows its own name must not
    // spawn a third. Getting this wrong is deplyd starting deplyd for ever.
    let parsed = Cli::try_parse_from(["deplyd", "watch", "--background"]).expect("shape");
    assert!(should_detach(&parsed.command), "the one you typed");

    let child = Cli::try_parse_from(["deplyd", "watch", "--watcher-id", "abc123"]).expect("shape");
    assert!(!should_detach(&child.command), "the one it started");

    // Even carrying the flags it was started from.
    let confused = Cli::try_parse_from([
        "deplyd",
        "watch",
        "--background",
        "--at-login",
        "--watcher-id",
        "abc123",
    ])
    .expect("shape");
    assert!(
        !should_detach(&confused.command),
        "the id has to win over the flags, or the flags spawn for ever"
    );

    // And --at-login alone still detaches: it implies the background.
    let booted = Cli::try_parse_from(["deplyd", "watch", "--at-login"]).expect("shape");
    assert!(should_detach(&booted.command));

    // Nothing else detaches, whatever it is given.
    let plain = Cli::try_parse_from(["deplyd", "status"]).expect("shape");
    assert!(!should_detach(&plain.command));
}

#[test]
fn the_command_line_parses_the_documented_shapes() {
    let parsed = Cli::try_parse_from(["deplyd", "status", "pr", "412", "-E", "production", "-J"])
        .expect("documented shape");
    assert_eq!(parsed.command.name(), "status pr");

    // watch takes its how-often flags on either side of the change.
    let watching = Cli::try_parse_from(["deplyd", "watch", "pr", "412", "--for", "2h"])
        .expect("documented shape");
    let Command::Watch {
        action: Some(WatchAction::Pr { number }),
        duration,
        ..
    } = watching.command
    else {
        panic!("watch pr should parse");
    };
    assert_eq!(number.as_deref(), Some("412"));
    assert_eq!(duration.as_deref(), Some("2h"));

    // Watching and managing a watcher are the same verb now.
    for (line, name) in [
        (vec!["deplyd", "watch", "stop", "abc"], "watch stop"),
        (vec!["deplyd", "watch", "restart"], "watch restart"),
        (vec!["deplyd", "watch", "start", "abc"], "watch start"),
        (vec!["deplyd", "watch", "run", "abc"], "watch start"),
        (vec!["deplyd", "watch", "log", "abc"], "watch log"),
        (
            vec!["deplyd", "watch", "startup", "run", "abc"],
            "watch startup run",
        ),
        (vec!["deplyd", "list", "watchers"], "list watchers"),
        (vec!["deplyd", "list", "hooks"], "list hooks"),
    ] {
        let parsed = Cli::try_parse_from(&line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        assert_eq!(parsed.command.name(), name, "{line:?}");
    }

    // And the spellings they replaced are gone.
    assert!(Cli::try_parse_from(["deplyd", "watchers"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "startup"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "watch", "startup", "disable", "abc"]).is_err());

    // Commands shorten while they stay unambiguous, at both levels.
    let short = Cli::try_parse_from(["deplyd", "li", "env"]).expect("list env should infer");
    assert_eq!(short.command.name(), "list environments");

    // The old flat spellings are gone rather than quietly still working.
    assert!(Cli::try_parse_from(["deplyd", "pr", "412"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "init"]).is_err());

    // And a bare command line is the same missing-subcommand error as a
    // bare `list`, rather than a help page of its own.
    let bare = Cli::try_parse_from(["deplyd"]).expect_err("a verb is required");
    assert_eq!(bare.kind(), clap::error::ErrorKind::MissingSubcommand);
    assert_eq!(
        Cli::try_parse_from(["deplyd", "list"])
            .expect_err("list needs one")
            .kind(),
        bare.kind(),
        "both should be the same kind of mistake"
    );

    // And a range is enforced rather than accepted and ignored.
    assert!(Cli::try_parse_from(["deplyd", "status", "-T", "0"]).is_err());
    assert!(Cli::try_parse_from(["deplyd", "status", "-T", "2000"]).is_err());
}
