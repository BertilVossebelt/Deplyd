//! The command line a copy in the background or at startup runs with.

use super::*;

/// Whether this command line should hand the watch to a detached copy. Its own
/// function so it can be tested without starting anything: getting it wrong is
/// deplyd spawning deplyd until something stops it.
pub fn should_detach(command: &Command) -> bool {
    match command {
        Command::Watch {
            background,
            at_login,
            at_boot,
            watcher_id,
            ..
        } => (*background || *at_login || *at_boot) && watcher_id.is_none(),
        _ => false,
    }
}

/// The command line a login or boot entry should remember. `--at-login` and
/// `--at-boot` go, or every start registers another; `--background` stays, or a
/// start begins a watch with nothing in `deplyd list watchers` and no way to stop
/// it. The repo is pinned, since a machine starting up is in no directory in
/// particular.
pub fn args_for_startup(given: &[String], repo_root: &str) -> Vec<String> {
    // --watcher-id goes too: it names one run, and a boot that replayed it would
    // beat against a record belonging to a watcher that stopped months ago.
    let mut args = without_option(given, "--watcher-id");
    args.retain(|arg| !matches!(arg.as_str(), "--at-login" | "--at-boot"));

    if !args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--background" | "-B"))
    {
        args.push("--background".into());
    }
    pin_repo_path(&args, repo_root)
}

/// The command line a background watcher runs. The flags that detach or register
/// a watch go, or the watcher would start another one, and the repo is pinned so
/// it does not depend on the directory it inherits.
pub fn args_for_watcher(given: &[String], repo_root: &str) -> Vec<String> {
    let args: Vec<String> = given
        .iter()
        .filter(|arg| {
            !matches!(
                arg.as_str(),
                "--background" | "-B" | "--at-login" | "--at-boot"
            )
        })
        .cloned()
        .collect();
    pin_repo_path(&args, repo_root)
}

/// Replaces whatever repo path was given with the repo's root, which is absolute:
/// a relative one would be read against a directory the copy does not start in.
fn pin_repo_path(args: &[String], repo_root: &str) -> Vec<String> {
    let without_long = without_option(args, "--repo-path");
    let mut pinned = without_option(&without_long, "-R");
    pinned.push("--repo-path".into());
    pinned.push(repo_root.into());
    pinned
}

/// The arguments without one option and its value, in either spelling:
/// `--name value` or `--name=value`, and `-Nvalue` for a short one.
fn without_option(args: &[String], name: &str) -> Vec<String> {
    let joined = if name.starts_with("--") {
        format!("{name}=")
    } else {
        name.to_string()
    };
    let mut kept = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == name {
            skip_next = true;
            continue;
        }
        if !arg.starts_with(&joined) {
            kept.push(arg.clone());
        }
    }
    kept
}
