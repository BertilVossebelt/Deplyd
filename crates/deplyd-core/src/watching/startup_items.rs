//! Watchers that come back when the machine does.
//!
//! At login, each platform's way in is a file: a `.cmd` in the Startup folder on
//! Windows, a LaunchAgent plist on macOS, a systemd user unit on Linux. No
//! installer, no privileges.
//!
//! At boot, before anyone logs in, it is a scheduled task on Windows, which needs
//! an elevated shell, and the same user unit on Linux with lingering turned on.
//! macOS is not offered: it would take a LaunchDaemon and root.
//!
//! The file runs `deplyd watch start <id>`, not the watch itself. deplyd
//! does not remove startup files, so turning one off is a line in the record it
//! consults rather than a deletion nobody can undo.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    /// The watch as it was asked for, ready to hand back to deplyd.
    pub args: Vec<String>,
    pub repo: String,
    pub enabled: bool,
    pub created_at: i64,
    /// What was written, and where. The file stays, so it can be named for
    /// anyone who wants to remove it by hand.
    pub os_file: String,
    /// Starts when the machine does, rather than when someone logs in.
    #[serde(default)]
    pub at_boot: bool,
}

impl Entry {
    pub fn path(&self) -> PathBuf {
        directory().join(format!("{}.json", self.id))
    }

    pub fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        crate::gateway::write_own_files::replace_privately(&self.path(), text.as_bytes())
    }
}

pub fn directory() -> PathBuf {
    crate::settings::config_directory().join("startup")
}

pub fn all() -> Vec<Entry> {
    let Ok(entries) = std::fs::read_dir(directory()) else {
        return Vec::new();
    };
    let mut found: Vec<Entry> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok())
        .collect();
    found.sort_by_key(|entry| std::cmp::Reverse(entry.created_at));
    found
}

/// By id, or a unique prefix of it.
pub fn find(id: &str) -> Result<Entry, String> {
    let held = all();
    if let Some(exact) = held.iter().find(|entry| entry.id == id) {
        return Ok(exact.clone());
    }
    let mut matching = held.iter().filter(|entry| entry.id.starts_with(id));
    let Some(first) = matching.next() else {
        return Err(format!("Nothing starts at boot called {id}."));
    };
    match matching.next() {
        None => Ok(first.clone()),
        Some(_) => Err(format!("{id} names more than one.")),
    }
}

/// Turns one on or off. The file stays either way.
pub fn set_enabled(id: &str, enabled: bool) -> Result<Entry, String> {
    let mut entry = find(id)?;
    entry.enabled = enabled;
    entry
        .save()
        .map_err(|error| format!("could not write {}: {error}", entry.path().display()))?;
    Ok(entry)
}

/// Which of the three shapes to write. Passed rather than asked, so the other
/// two can be tested from whichever one you are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    pub fn here() -> Self {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Linux
        }
    }
}

/// Where this platform looks for things to start at login.
pub fn os_location() -> Result<PathBuf, String> {
    location_for(Platform::here())
}

pub fn location_for(platform: Platform) -> Result<PathBuf, String> {
    if platform == Platform::Windows {
        let appdata = std::env::var_os("APPDATA").ok_or_else(|| {
            "APPDATA is not set, so the Startup folder cannot be found".to_string()
        })?;
        // A component at a time, so the path does not mix both slashes.
        return Ok(PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup"));
    }
    let home = std::env::var_os("HOME")
        .ok_or_else(|| "HOME is not set, so there is nowhere to put it".to_string())?;
    let home = PathBuf::from(home);
    if platform == Platform::MacOs {
        return Ok(home.join("Library").join("LaunchAgents"));
    }
    Ok(home.join(".config").join("systemd").join("user"))
}

/// The file this platform wants, and what goes in it.
pub fn os_file(platform: Platform, id: &str, exe: &str) -> (String, String) {
    if platform == Platform::Windows {
        // Windowless, so logging in does not flash a console at you.
        return (
            format!("deplyd-{id}.cmd"),
            format!("@echo off\r\nstart \"\" /b \"{exe}\" watch start {id}\r\n"),
        );
    }
    if platform == Platform::MacOs {
        let exe = xml_escape(exe);
        return (
            format!("com.deplyd.{id}.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.deplyd.{id}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>watch</string>
    <string>start</string>
    <string>{id}</string>
  </array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
            ),
        );
    }
    let exe = systemd_quote(exe);
    // RemainAfterExit and KillMode are load-bearing: ExecStart returns as soon
    // as the watcher is started, and systemd reads that as the unit having
    // finished, then tears the cgroup down with the watcher inside it.
    (
        format!("deplyd-{id}.service"),
        format!(
            "[Unit]\n\
             Description=deplyd watcher {id}\n\
             After=network-online.target\n\n\
             [Service]\n\
             Type=oneshot\n\
             RemainAfterExit=yes\n\
             KillMode=process\n\
             ExecStart={exe} watch start {id}\n\n\
             [Install]\n\
             WantedBy=default.target\n"
        ),
    )
}

/// Safe inside a plist string.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// One argument for a systemd `ExecStart`, so a path with spaces stays one path.
/// `%` is a specifier and `$` a variable there, so both are doubled.
fn systemd_quote(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!("\"{escaped}\"")
}

/// The scheduled task a watch at boot is on Windows.
pub fn boot_task_name(id: &str) -> String {
    format!("deplyd-{id}")
}

/// What `schtasks` is given to start a watch at boot as `account`. No password is
/// stored, so the task runs without a login. The minute's delay gives the network
/// time to come up.
pub fn boot_task_args(id: &str, exe: &str, account: &str) -> Vec<String> {
    let command = format!("\"{exe}\" watch start {id}");
    [
        "/create",
        "/tn",
        &boot_task_name(id),
        "/sc",
        "onstart",
        "/delay",
        "0001:00",
        "/ru",
        account,
        "/np",
        "/tr",
        &command,
        "/f",
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect()
}

/// Makes a watch start at boot and returns what was written, for the record.
pub fn install_at_boot(id: &str, exe: &str) -> Result<String, String> {
    let platform = Platform::here();
    if platform == Platform::MacOs {
        return Err("--at-boot is not offered on macOS. --at-login is.".to_string());
    }

    if platform == Platform::Windows {
        let domain = std::env::var("USERDOMAIN").unwrap_or_default();
        let user = std::env::var("USERNAME")
            .map_err(|_| "USERNAME is not set, so there is no account to run as".to_string())?;
        let account = if domain.is_empty() {
            user
        } else {
            format!("{domain}\\{user}")
        };
        crate::gateway::start_at_boot::schedule_task(&boot_task_args(id, exe, &account))?;
        return Ok(format!("Task Scheduler: {}", boot_task_name(id)));
    }

    // Before the unit, so a refusal leaves nothing behind without a record.
    crate::gateway::start_at_boot::keep_user_services_running()?;
    let written = install(id, exe)?;
    Ok(written.display().to_string())
}

/// Writes the platform's file and returns where it went. On Linux it also makes
/// the `default.target.wants` link `systemctl --user enable` would, so no
/// service manager has to be talked to.
pub fn install(id: &str, exe: &str) -> Result<PathBuf, String> {
    let platform = Platform::here();
    let directory = location_for(platform)?;
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("could not make {}: {error}", directory.display()))?;

    let (name, body) = os_file(platform, id, exe);
    let path = directory.join(&name);
    std::fs::write(&path, body)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let wants = directory.join("default.target.wants");
        if std::fs::create_dir_all(&wants).is_ok() {
            let link = wants.join(&name);
            // symlink_metadata, not exists: a link pointing at a unit that has
            // moved reads as absent, and creating it then fails as already
            // there - leaving it enabled-looking and never starting.
            if std::fs::symlink_metadata(&link).is_err() {
                let _ = std::os::unix::fs::symlink(&path, &link);
            }
        }
    }

    Ok(path)
}

/// Time and pid together. Time alone collides within a second, and the loser
/// leaves a startup file behind that runs a watch nothing knows about.
pub fn new_id(pid: u32) -> String {
    crate::watching::watcher_records::new_id(pid)
}

/// An entry already asking for this exact watch on this exact repo. Without it
/// the startup folder collects one file per run of the command, each starting
/// its own watcher at every boot - and deplyd cannot delete them again.
pub fn already_registered(repo: &str, args: &[String]) -> Option<Entry> {
    matching(&all(), repo, args).cloned()
}

/// The same question against a list, so it can be tested without a config
/// directory.
pub fn matching<'a>(held: &'a [Entry], repo: &str, args: &[String]) -> Option<&'a Entry> {
    held.iter()
        .find(|entry| entry.repo == repo && entry.args == args)
}
