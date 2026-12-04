//! Tests for `write_own_files.rs`.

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
