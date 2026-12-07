// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::config::{load_config, save_config, AppConfig, CustomActionSpec, QaPaths};
use banyux_quick_action::error::QaError;
use banyux_quick_action::providers::custom_actions::validate_custom_action;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn base_spec(exec: &str, args: &[&str]) -> CustomActionSpec {
    CustomActionSpec {
        id: "test-custom".to_string(),
        name: "Test Custom".to_string(),
        description: "Test".to_string(),
        executable: exec.to_string(),
        args: args.iter().map(|s| (*s).to_string()).collect(),
        working_dir: None,
        keywords: Vec::new(),
        shortcut_hint: None,
        enabled: true,
        favorite: false,
    }
}

#[test]
fn rejects_privilege_escalation_shells_traversal_symlinks_and_dot_segments() {
    // 1. Privilege escalation & shell command wrappers must be rejected in custom actions
    for forbidden_exec in [
        "sudo",
        "/usr/bin/sudo",
        "pkexec",
        "su",
        "doas",
        "sh",
        "/bin/sh",
        "bash",
    ] {
        let spec = base_spec(forbidden_exec, &["-c", "id"]);
        assert!(
            matches!(
                validate_custom_action(&spec, None),
                Err(QaError::SafetyViolation(_))
            ),
            "Expected SafetyViolation for '{forbidden_exec}'"
        );
    }

    // 2. Path traversal in working_dir or executable rejected
    let mut trav = base_spec("/bin/echo", &["hi"]);
    trav.working_dir = Some(PathBuf::from("/tmp/../etc"));
    assert!(matches!(
        validate_custom_action(&trav, None),
        Err(QaError::SafetyViolation(_))
    ));

    // 3. Control / NUL bytes in args rejected
    let nul_spec = base_spec("/bin/echo", &["bad\0arg"]);
    assert!(matches!(
        validate_custom_action(&nul_spec, None),
        Err(QaError::SafetyViolation(_))
    ));

    // 4. Symlinked config directory & '/.' dot-segment rejected
    let tmp = std::env::temp_dir().join(format!("banyux_qa_sec_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("real_cfg")).unwrap();
    symlink(tmp.join("real_cfg"), tmp.join("sym_cfg")).unwrap();

    let mut bad_paths = QaPaths::from_test_root(&tmp);
    bad_paths.config_dir = tmp.join("sym_cfg");
    assert!(matches!(
        save_config(&bad_paths, &AppConfig::default()),
        Err(QaError::SafetyViolation(_))
    ));
    assert!(matches!(
        load_config(&bad_paths),
        Err(QaError::SafetyViolation(_))
    ));

    bad_paths.config_dir = PathBuf::from(format!("{}/.", tmp.join("sym_cfg").display()));
    assert!(matches!(
        save_config(&bad_paths, &AppConfig::default()),
        Err(QaError::SafetyViolation(_))
    ));

    let _ = fs::remove_dir_all(&tmp);
}
