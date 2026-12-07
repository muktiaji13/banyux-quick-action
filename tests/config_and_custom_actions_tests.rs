// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::config::{
    load_config, save_config, CustomActionSpec, QaPaths, ThemePreference,
};
use banyux_quick_action::history::{load_history, record_execution};
use banyux_quick_action::model::ActionCategory;
use banyux_quick_action::providers::custom_actions::build_custom_actions;
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn config_roundtrip_atomic_0600_corrupt_recovery_custom_actions_and_recent_history() {
    let tmp = std::env::temp_dir().join(format!("banyux_qa_cfg_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let paths = QaPaths::from_test_root(&tmp);

    // Missing config returns clean defaults
    let mut cfg = load_config(&paths).expect("missing config returns defaults");
    assert_eq!(cfg.theme, ThemePreference::Dark);

    // Create executable stub for custom action
    let bin_dir = tmp.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let editor_bin = bin_dir.join("code-oss");
    fs::write(&editor_bin, "#!/bin/sh\nexit 0\n").unwrap();
    let mut perms = fs::metadata(&editor_bin).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&editor_bin, perms).unwrap();

    cfg.theme = ThemePreference::Light;
    cfg.favorites.insert("app.firefox".to_string());
    cfg.custom_actions.push(CustomActionSpec {
        id: "open-banyux-repo".to_string(),
        name: "Open BANYUX Repo".to_string(),
        description: "Open BANYUX OS workspace in editor".to_string(),
        executable: editor_bin.to_string_lossy().into_owned(),
        args: vec!["--new-window".to_string()],
        working_dir: Some(tmp.clone()),
        keywords: vec!["workspace".to_string(), "code".to_string()],
        shortcut_hint: Some("Ctrl+Shift+B".to_string()),
        enabled: true,
        favorite: true,
    });
    cfg.custom_actions.push(CustomActionSpec {
        id: "disabled-item".to_string(),
        name: "Disabled Action".to_string(),
        description: "Should not appear".to_string(),
        executable: editor_bin.to_string_lossy().into_owned(),
        args: Vec::new(),
        working_dir: None,
        keywords: Vec::new(),
        shortcut_hint: None,
        enabled: false,
        favorite: false,
    });

    save_config(&paths, &cfg).expect("save_config succeeds");
    let mode = fs::metadata(paths.config_dir.join("config.json"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "config.json must be private 0600");

    let loaded = load_config(&paths).expect("reload config");
    assert_eq!(loaded.theme, ThemePreference::Light);
    assert!(loaded.favorites.contains("app.firefox"));

    let built = build_custom_actions(&loaded.custom_actions, Some(bin_dir.as_os_str()));
    assert_eq!(built.len(), 1, "disabled custom actions must be omitted");
    assert_eq!(built[0].category, ActionCategory::Custom);
    assert_eq!(built[0].title, "Open BANYUX Repo");

    // Corrupt JSON gracefully recovers defaults without crashing
    fs::write(paths.config_dir.join("config.json"), b"{ broken json !!!").unwrap();
    let recovered = load_config(&paths).expect("corrupt config recovers defaults");
    assert_eq!(recovered.theme, ThemePreference::Dark);
    assert!(paths.config_dir.join("config.json.corrupt").is_file());

    // UsageHistory records executions, deduplicates, and computes positive boost
    record_execution(&paths, "app.one").unwrap();
    record_execution(&paths, "app.two").unwrap();
    let hist = record_execution(&paths, "app.one").unwrap();
    assert_eq!(hist.entries.len(), 2);
    assert_eq!(hist.entries[0].action_id, "app.one");
    assert_eq!(hist.entries[0].run_count, 2);

    let reloaded_hist = load_history(&paths);
    let boosts = reloaded_hist.to_boost_map();
    assert!(
        boosts.get("app.one").copied().unwrap_or(0) > boosts.get("app.two").copied().unwrap_or(0)
    );

    let _ = fs::remove_dir_all(&tmp);
}
