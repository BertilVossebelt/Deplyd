//! `deplyd uninstall`.

use crate::DEPLYD_RAW;
use crate::terminal;
use anstream::println;

/// A signpost, not a deed: deplyd removes nothing but its own finished watcher
/// records, so uninstalling stays the installer's job and this prints the line.
pub(crate) fn show_uninstall() {
    println!();
    println!("{}Removing deplyd{:#}", terminal::ACCENT, terminal::ACCENT);
    println!();
    println!("  The installer takes back what it put there. Run:");
    println!();

    let repo = DEPLYD_RAW;
    if cfg!(windows) {
        println!("  & ([scriptblock]::Create((irm {repo}/install.ps1))) -Uninstall");
        println!();
        println!("  Add -Purge to take the remembered defaults and the cache too.");
    } else {
        println!("  curl -fsSL {repo}/install.sh | sh -s -- --uninstall");
        println!();
        println!("  Add --purge to take the remembered defaults and the cache too.");
    }

    println!();
    println!(
        "  Settings live in {}",
        deplyd_core::settings::config_directory().display()
    );
    println!("  deplyd does not delete, so it cannot do this itself. See: deplyd check");
    println!();
}
