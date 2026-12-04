//! `deplyd update`.

use crate::report_inputs::test_stubs;
use crate::terminal;
use crate::{DEPLYD_NAME, DEPLYD_OWNER, DEPLYD_RAW, GITHUB_API};
use anstream::println;
use deplyd_core::gateway::find_github_token;
use deplyd_core::gateway::github_api_requests::ReadOnlyHttp;
use deplyd_core::github::GitHub;

/// Asks which release is newest and says whether this is it. A signpost:
/// replacing the binary is the installer's job.
pub(crate) fn show_update() {
    let current = env!("CARGO_PKG_VERSION");

    let asking = |transport| {
        GitHub::new(transport, DEPLYD_OWNER.into(), DEPLYD_NAME.into()).latest_release()
    };
    let latest = match test_stubs::FileTransport::from_environment() {
        Some(files) => asking(Box::new(files)),
        None => find_github_token::find()
            .ok()
            .and_then(|found| ReadOnlyHttp::new(found.token, GITHUB_API.to_string()).ok())
            .and_then(|http| asking(Box::new(http))),
    };

    println!();
    println!("{}deplyd {current}{:#}", terminal::ACCENT, terminal::ACCENT);
    println!();

    let latest = latest.map(|tag| terminal::clean(&tag));
    match latest.as_deref() {
        Some(tag) if tag.trim_start_matches('v') == current => {
            println!("  Up to date: {tag} is the newest release.");
            println!();
            return;
        }
        Some(tag) => println!("  {tag} is out. To update, run:"),
        // Not being able to ask is not the same as being current, so it says which.
        None => println!("  Could not ask which release is newest. To update, run:"),
    }

    println!();
    println!("  {}", install_line());
    println!();
    println!("  That replaces the binary where it already is. Uninstalling first is");
    println!("  not needed, and deplyd cannot do it itself: see deplyd check.");
    println!();
}

/// The line that installs the newest release. Installing over an existing copy
/// is the update, so there is nothing separate to print.
fn install_line() -> String {
    let custom_directory = find_custom_install_directory();
    match (cfg!(windows), custom_directory) {
        (true, None) => format!("irm {DEPLYD_RAW}/install.ps1 | iex"),
        (true, Some(directory)) => {
            format!("$env:DEPLYD_INSTALL_DIR = '{directory}'; irm {DEPLYD_RAW}/install.ps1 | iex")
        }
        (false, None) => format!("curl -fsSL {DEPLYD_RAW}/install.sh | sh"),
        (false, Some(directory)) => {
            format!("curl -fsSL {DEPLYD_RAW}/install.sh | DEPLYD_INSTALL_DIR='{directory}' sh")
        }
    }
}

/// Finds the folder this binary runs from when it is not the installers' default.
fn find_custom_install_directory() -> Option<String> {
    let running = std::env::current_exe().ok()?;
    let directory = running.parent()?;
    // The same defaults as install.sh and install.ps1.
    let default = if cfg!(windows) {
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs\\deplyd")
    } else {
        std::path::PathBuf::from(std::env::var_os("HOME")?).join(".local/bin")
    };

    let same = match (directory.canonicalize(), default.canonicalize()) {
        (Ok(directory), Ok(default)) => directory == default,
        _ => false,
    };
    if same {
        return None;
    }
    Some(directory.display().to_string())
}
