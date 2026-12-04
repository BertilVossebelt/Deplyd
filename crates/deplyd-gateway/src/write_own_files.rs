//! Writing deplyd's own files: whole or not at all, and readable by their owner
//! alone.
//!
//! A file is written beside its final name and then moved over it, so a crash or
//! a second process reading at the same moment sees the old file or the new one,
//! never half of each. On Unix, directories this creates are 0700 and files 0600.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Numbers each temporary file, so two threads of one process never share one.
static NEXT_TEMPORARY: AtomicU64 = AtomicU64::new(0);

/// Creates `directory` and its missing parents, private to the owner on Unix.
pub fn create_private_directory(directory: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(directory)
}

/// Opens `path` to append to, creating it private to the owner on Unix.
pub fn open_private_for_append(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    restrict_to_owner(&mut options);
    options.open(path)
}

/// Replaces the file at `path` with `contents` in one step.
#[allow(clippy::disallowed_methods)] // a file over its own old version, or its leftover removed
pub fn replace_privately(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        create_private_directory(parent)?;
    }

    // Named for this process and this write, so two writers never share one
    // half-written file.
    let number = NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{number}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);

    let replaced =
        write_synced(&temporary, contents).and_then(|()| std::fs::rename(&temporary, path));
    if replaced.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    replaced
}

fn write_synced(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    restrict_to_owner(&mut options);
    let mut file = options.open(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

fn restrict_to_owner(options: &mut OpenOptions) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = options;
}

#[cfg(test)]
#[path = "write_own_files_tests.rs"]
mod tests;
