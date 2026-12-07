// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::model::{ActionCategory, ActionPayload};
use banyux_quick_action::providers::files::{scan_user_files_and_folders, FileSearchConfig};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[test]
fn bounded_file_and_folder_search_discovers_entries_and_blocks_symlinks_dotdirs_and_depth_overflow()
{
    let tmp = std::env::temp_dir().join(format!("banyux_qa_files_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);

    let docs = tmp.join("Documents");
    fs::create_dir_all(docs.join("Work/Sub1/Sub2/TooDeep")).unwrap();
    fs::write(docs.join("budget_2026.pdf"), b"%PDF-1.7").unwrap();
    fs::write(docs.join("Work/notes.md"), b"# Notes").unwrap();
    fs::write(docs.join("Work/Sub1/Sub2/TooDeep/secret_deep.txt"), b"deep").unwrap();

    // Hidden sensitive directory (.ssh) and noisy build dir (node_modules) MUST be skipped
    fs::create_dir_all(docs.join(".ssh")).unwrap();
    fs::write(docs.join(".ssh/id_ed25519"), b"PRIVATE KEY").unwrap();
    fs::create_dir_all(docs.join("node_modules/pkg")).unwrap();
    fs::write(docs.join("node_modules/pkg/index.js"), b"module").unwrap();

    // Symlink escapes (symlinked directory -> /etc and symlinked file -> /etc/passwd) MUST be rejected!
    symlink(Path::new("/etc"), docs.join("escape_etc")).unwrap();
    if Path::new("/etc/passwd").exists() {
        symlink(Path::new("/etc/passwd"), docs.join("passwd_link.txt")).unwrap();
    }

    // Unreadable directory (0o000) must not crash or abort sibling discovery
    let locked = docs.join("LockedVault");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("inside.txt"), b"locked").unwrap();
    let mut p_locked = fs::metadata(&locked).unwrap().permissions();
    p_locked.set_mode(0o000);
    fs::set_permissions(&locked, p_locked).unwrap();

    let cfg = FileSearchConfig {
        roots: vec![docs.clone()],
        max_depth: 2,
        max_entries: 100,
        include_hidden: false,
    };

    let items = scan_user_files_and_folders(&cfg, None);

    // Restore permissions before assertions so cleanup always succeeds
    let mut p_restore = fs::metadata(&locked).unwrap().permissions();
    p_restore.set_mode(0o755);
    let _ = fs::set_permissions(&locked, p_restore);

    assert!(items.iter().any(|i| i.title == "budget_2026.pdf"
        && i.category == ActionCategory::File
        && matches!(&i.payload, ActionPayload::OpenFile { .. })));
    assert!(items.iter().any(|i| i.title == "Work"
        && i.category == ActionCategory::Folder
        && matches!(&i.payload, ActionPayload::OpenFolder { .. })));
    assert!(items
        .iter()
        .any(|i| i.title == "notes.md" && i.category == ActionCategory::File));

    // Must NOT index symlinks, hidden dotdirs, node_modules, or beyond max_depth=2
    for forbidden in [
        "escape_etc",
        "passwd",
        "passwd_link.txt",
        "id_ed25519",
        ".ssh",
        "index.js",
        "secret_deep.txt",
    ] {
        assert!(
            !items.iter().any(|i| i.title == forbidden),
            "Forbidden entry '{forbidden}' must never be indexed, got: {items:?}"
        );
    }

    // Pre-cancelled flag returns immediately with 0 entries
    let cancelled = AtomicBool::new(true);
    assert!(scan_user_files_and_folders(&cfg, Some(&cancelled)).is_empty());

    let _ = fs::remove_dir_all(&tmp);
}
