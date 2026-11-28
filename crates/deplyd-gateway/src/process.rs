//! Waiting for a process deplyd started, up to a limit, and stopping it together
//! with what it started once the limit passes.
//!
//! Killing only the direct child leaves its own children running: `sh` running
//! `sleep 30`. On Unix a hook leads a process group of its own and the whole group
//! is killed. Git stays in deplyd's group, so ssh can still ask on the terminal and
//! Ctrl-C still reaches it; only git itself is killed. On Windows `taskkill /T`
//! walks the tree.

use std::process::{Child, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// CREATE_NO_WINDOW: a watcher in the background must not flash a console.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

/// Starts `command` in a process group of its own on Unix, so a stop reaches what
/// it starts. Windows needs nothing here: the tree is walked when it is stopped.
#[allow(clippy::disallowed_types)] // the gateway is the only place a process starts
pub fn in_own_group(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
}

/// Waits for `child` until `timeout`. None when the time ran out and the child
/// and what it started were stopped.
pub fn wait_or_stop(
    child: &mut Child,
    timeout: Duration,
    own_group: bool, // started through `in_own_group`
) -> std::io::Result<Option<ExitStatus>> {
    let started = Instant::now();
    // Short at first: most git commands finish in milliseconds.
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if started.elapsed() >= timeout {
            stop_tree(child, own_group);
            return Ok(None);
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

/// Stops `child` and everything it started, then reaps it.
#[allow(clippy::disallowed_types)] // the gateway is the only place a process starts
fn stop_tree(child: &mut Child, own_group: bool) {
    let pid = child.id();

    #[cfg(unix)]
    let mut command = {
        let mut command = std::process::Command::new("kill");
        // A negative pid names the group the child leads.
        let target = if own_group {
            format!("-{pid}")
        } else {
            pid.to_string()
        };
        command.args(["-KILL", "--", &target]);
        command
    };

    #[cfg(windows)]
    let _ = own_group;
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("taskkill");
        command
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .creation_flags(NO_WINDOW);
        command
    };

    let _ = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    // Covers a missing `kill` or `taskkill`; a no-op once the tree is gone.
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::disallowed_types)] // the gateway is the only place a process starts
    fn a_child_in_the_callers_group_is_still_stopped_at_the_limit() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();

        let status = wait_or_stop(&mut child, Duration::from_millis(100), false).unwrap();

        assert!(status.is_none());
        assert!(child.try_wait().unwrap().is_some());
    }
}
