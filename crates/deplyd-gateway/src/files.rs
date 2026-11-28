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
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let directory =
            std::env::temp_dir().join(format!("deplyd-files-{}-{name}", std::process::id()));
        let _ = std::fs::create_dir_all(&directory);
        directory
    }

    #[test]
    fn a_replaced_file_holds_the_new_contents_and_nothing_beside_it() {
        let directory = scratch("replace");
        let path = directory.join("record.json");
        replace_privately(&path, b"old").unwrap();
        replace_privately(&path, b"new").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        let names: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("record.json")]);
    }

    #[test]
    fn a_failed_replace_leaves_no_temporary_file_behind() {
        let directory = scratch("failed");
        // A directory where the file should go, so the final move fails.
        let path = directory.join("record.json");
        std::fs::create_dir_all(&path).unwrap();

        assert!(replace_privately(&path, b"new").is_err());
        let names: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("record.json")]);
    }

    #[test]
    fn threads_saving_one_file_do_not_share_a_temporary_file() {
        let directory = scratch("threads");
        let path = directory.join("record.json");
        let writers: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || (0..20).all(|_| replace_privately(&path, b"{}").is_ok()))
            })
            .collect();

        for writer in writers {
            assert!(writer.join().unwrap(), "every save should succeed");
        }
    }

    #[cfg(unix)]
    #[test]
    fn what_it_creates_only_its_owner_can_read() {
        use std::os::unix::fs::PermissionsExt;
        let directory = scratch("private").join("nested");
        let path = directory.join("record.json");
        replace_privately(&path, b"{}").unwrap();

        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&directory), 0o700);
        assert_eq!(mode(&path), 0o600);
    }
}
