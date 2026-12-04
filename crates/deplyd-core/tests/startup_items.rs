//! What gets written into each platform's startup folder.
//!
//! Two of the three can never be exercised on the machine running the tests, so
//! the shape is asserted: a bad plist or a unit with no [Install] section fails
//! silently at a login nobody is watching.

use deplyd_core::watching::startup_items::{Platform, os_file};

const EXE: &str = "/usr/local/bin/deplyd";

#[test]
fn every_platform_calls_deplyd_back_with_the_id() {
    // The file runs `watch start <id>`, never the watch itself: that
    // indirection is what lets one be turned off without deleting anything.
    for platform in [Platform::Windows, Platform::MacOs, Platform::Linux] {
        let (name, body) = os_file(platform, "abc123", EXE);
        assert!(
            body.contains("abc123"),
            "{platform:?} must pass the id along: {body}"
        );
        assert!(
            body.contains("watch") && body.contains("start"),
            "{platform:?} must call watch start: {body}"
        );
        assert!(
            name.contains("abc123"),
            "{platform:?} should name the file after it: {name}"
        );
    }
}

#[test]
fn the_windows_file_is_a_cmd_that_opens_no_window() {
    let (name, body) = os_file(Platform::Windows, "abc123", r"C:\deplyd.exe");
    assert!(name.ends_with(".cmd"), "got {name}");
    assert!(body.contains("@echo off"), "got {body}");
    // /b is what keeps a console from flashing up at every login.
    assert!(body.contains("/b"), "it should start windowless: {body}");
    assert!(body.contains("\r\n"), "a .cmd wants CRLF: {body:?}");
}

#[test]
fn the_macos_file_is_a_plist_that_runs_at_load() {
    let (name, body) = os_file(Platform::MacOs, "abc123", EXE);
    assert!(name.ends_with(".plist"), "got {name}");
    assert!(body.starts_with("<?xml"), "got {body}");
    assert!(body.contains("<key>RunAtLoad</key>"), "got {body}");
    assert!(body.contains("com.deplyd.abc123"), "the label: {body}");

    // Each argument is its own <string>, or launchd runs one long filename.
    for piece in ["<string>watch</string>", "<string>start</string>"] {
        assert!(body.contains(piece), "missing {piece} in {body}");
    }
    assert_eq!(
        body.matches("<string>").count(),
        body.matches("</string>").count(),
        "tags must balance or the plist will not parse"
    );
}

#[test]
fn the_linux_file_is_a_unit_systemd_will_enable() {
    let (name, body) = os_file(Platform::Linux, "abc123", EXE);
    assert!(name.ends_with(".service"), "got {name}");
    for section in ["[Unit]", "[Service]", "[Install]"] {
        assert!(body.contains(section), "missing {section} in {body}");
    }
    // Without WantedBy there is nothing for the link to point at, and the unit
    // sits there enabled-looking but never started.
    assert!(
        body.contains("WantedBy=default.target"),
        "it would never start: {body}"
    );
    // ExecStart returns as soon as the watcher is started. Without these,
    // systemd reads that as the unit finishing and tears down the cgroup.
    for directive in ["RemainAfterExit=yes", "KillMode=process"] {
        assert!(
            body.contains(directive),
            "missing {directive}, so the watcher would be killed at boot: {body}"
        );
    }
    assert!(
        body.contains(&format!("ExecStart=\"{EXE}\" watch start abc123")),
        "got {body}"
    );
}

#[test]
fn a_path_with_spaces_stays_one_argument_in_the_unit() {
    let (_, body) = os_file(Platform::Linux, "abc123", "/opt/my tools/deplyd");
    assert!(
        body.contains("ExecStart=\"/opt/my tools/deplyd\" watch start abc123"),
        "got {body}"
    );

    // % is a systemd specifier and $ a variable, so both are doubled.
    let (_, body) = os_file(Platform::Linux, "abc123", "/opt/100%/$HOME/de\"plyd");
    assert!(
        body.contains(r#"ExecStart="/opt/100%%/$$HOME/de\"plyd" watch start"#),
        "got {body}"
    );
}

#[test]
fn a_path_with_xml_characters_is_escaped_in_the_plist() {
    let (_, body) = os_file(Platform::MacOs, "abc123", "/Users/a&b/<x>/\"q'/deplyd");
    assert!(
        body.contains("<string>/Users/a&amp;b/&lt;x&gt;/&quot;q&apos;/deplyd</string>"),
        "got {body}"
    );
}

#[test]
fn each_platform_looks_somewhere_different() {
    // Reading the same folder on two platforms would mean one of them is wrong.
    let paths: Vec<_> = [Platform::Windows, Platform::MacOs, Platform::Linux]
        .into_iter()
        .filter_map(|p| deplyd_core::watching::startup_items::location_for(p).ok())
        .collect();
    for pair in paths.windows(2) {
        assert_ne!(pair[0], pair[1], "two platforms share a location");
    }
}

#[test]
fn the_boot_task_runs_as_the_account_without_a_password() {
    let args = deplyd_core::watching::startup_items::boot_task_args(
        "abc123",
        r"C:\Program Files\deplyd\deplyd.exe",
        r"OPG\admin",
    );
    let value = |flag: &str| {
        let at = args.iter().position(|arg| arg == flag);
        at.map(|at| args[at + 1].clone())
    };

    assert_eq!(value("/sc").as_deref(), Some("onstart"), "{args:?}");
    assert_eq!(value("/ru").as_deref(), Some(r"OPG\admin"), "{args:?}");
    assert_eq!(value("/tn").as_deref(), Some("deplyd-abc123"), "{args:?}");
    // /np stores no password, so the task runs without anyone logged in.
    assert!(args.iter().any(|arg| arg == "/np"), "{args:?}");
    // Quoted, or a path with a space runs C:\Program with the rest as arguments.
    assert_eq!(
        value("/tr").as_deref(),
        Some(r#""C:\Program Files\deplyd\deplyd.exe" watch start abc123"#),
        "{args:?}"
    );
}

#[test]
fn an_entry_written_before_boot_existed_reads_as_one_at_login() {
    let old = r#"{"id":"abc","args":[],"repo":"/r","enabled":true,"created_at":0,"os_file":"x"}"#;
    let entry: deplyd_core::watching::startup_items::Entry =
        serde_json::from_str(old).expect("still reads");
    assert!(!entry.at_boot);
}

#[test]
fn two_registrations_in_one_second_are_still_two_different_entries() {
    // Time alone collides, and the loser's record is overwritten while its
    // startup file stays behind - running a watch nothing has a record of.
    let first = deplyd_core::watching::startup_items::new_id(1000);
    let second = deplyd_core::watching::startup_items::new_id(1001);
    assert_ne!(first, second, "the pid is what tells them apart");
}

#[test]
fn asking_for_the_same_watch_twice_finds_the_one_already_there() {
    use deplyd_core::watching::startup_items::{Entry, matching};

    let entry = |id: &str, repo: &str, args: &[&str]| Entry {
        id: id.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        repo: repo.into(),
        enabled: true,
        created_at: 0,
        os_file: format!("/startup/deplyd-{id}.cmd"),
        at_boot: false,
    };

    let held = vec![
        entry("aaa", "/repo", &["watch", "--anyone", "--background"]),
        entry("bbb", "/other", &["watch", "--anyone", "--background"]),
    ];

    let same: Vec<String> = ["watch", "--anyone", "--background"]
        .iter()
        .map(|a| a.to_string())
        .collect();

    // Asking again for what is already there finds it, so nothing new is
    // written into a startup folder deplyd cannot clean up afterwards.
    assert_eq!(
        matching(&held, "/repo", &same).map(|e| e.id.as_str()),
        Some("aaa")
    );

    // A different repo is a different watch, even with the same arguments.
    assert!(matching(&held, "/elsewhere", &same).is_none());

    // So is a different watch on the same repo.
    let narrower: Vec<String> = ["watch", "-E", "staging", "--background"]
        .iter()
        .map(|a| a.to_string())
        .collect();
    assert!(matching(&held, "/repo", &narrower).is_none());
}
