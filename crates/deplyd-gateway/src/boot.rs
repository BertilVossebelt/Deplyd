//! Asking the machine to start a watch when it boots, before anyone logs in.
//!
//! Both are writes outside deplyd's own directory, made only when someone asks
//! for `--at-boot`: a scheduled task on Windows, and lingering on Linux, which
//! keeps a user's services running without a login.

use std::process::Stdio;

/// Runs `schtasks` with these arguments.
#[allow(clippy::disallowed_types)] // the gateway is the only place a process starts
pub fn schedule_task(args: &[String]) -> Result<(), String> {
    let output = std::process::Command::new("schtasks")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("could not run schtasks: {error}"))?;
    if output.status.success() {
        return Ok(());
    }

    // schtasks only says "Access is denied", which does not say what to do.
    let said = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(format!(
        "schtasks refused: {said}\nA task that starts at boot needs an elevated shell."
    ))
}

/// `loginctl enable-linger` for the current user, so the user's services start at
/// boot rather than at their first login.
#[allow(clippy::disallowed_types)] // the gateway is the only place a process starts
pub fn keep_user_services_running() -> Result<(), String> {
    let output = std::process::Command::new("loginctl")
        .arg("enable-linger")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("could not run loginctl: {error}"))?;
    if output.status.success() {
        return Ok(());
    }

    let said = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(format!("loginctl refused: {said}"))
}
