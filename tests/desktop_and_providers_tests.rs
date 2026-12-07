// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::error::QaError;
use banyux_quick_action::execution::desktop_exec::parse_desktop_exec;
use banyux_quick_action::model::{ActionCategory, ActionPayload, Availability};
use banyux_quick_action::providers::applications::discover_applications;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn write_exec_stub(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
    let mut perms = fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&p, perms).unwrap();
    p
}

#[test]
fn desktop_exec_parser_handles_quotes_spaces_field_codes_and_rejects_malformed() {
    let dpath = Path::new("/usr/share/applications/my-app.desktop");
    let (prog, args) = parse_desktop_exec(
        "\"/opt/My App/bin/runner\" --title %c %i %u %F %% -- literal\\ arg",
        "My Cool App",
        Some("org.example.MyApp"),
        dpath,
    )
    .expect("valid Exec= must parse");

    assert_eq!(prog, "/opt/My App/bin/runner");
    assert_eq!(
        args,
        vec![
            "--title",
            "My Cool App",
            "--icon",
            "org.example.MyApp",
            "%",
            "--",
            "literal arg",
        ]
    );

    // Unbalanced quotes & control chars must be rejected
    assert!(matches!(
        parse_desktop_exec("\"/usr/bin/unclosed --arg", "Bad", None, dpath),
        Err(QaError::Validation(_))
    ));
    assert!(matches!(
        parse_desktop_exec("/usr/bin/app\nrm -rf /", "Bad", None, dpath),
        Err(QaError::Validation(_))
    ));
}

#[test]
fn xdg_application_discovery_enforces_shadowing_hidden_showin_and_tryexec() {
    let tmp = std::env::temp_dir().join(format!("banyux_qa_apps_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);

    let bin_dir = tmp.join("bin");
    write_exec_stub(&bin_dir, "firefox");
    write_exec_stub(&bin_dir, "banyux-cc");
    write_exec_stub(&bin_dir, "kde-only");

    let user_apps = tmp.join("user_share/applications");
    let sys_apps = tmp.join("sys_share/applications");
    fs::create_dir_all(&user_apps).unwrap();
    fs::create_dir_all(&sys_apps).unwrap();

    // System has firefox.desktop AND banyux.desktop AND kde.desktop AND broken-tryexec.desktop
    fs::write(
        sys_apps.join("org.mozilla.firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\nIcon=firefox\n",
    )
    .unwrap();

    // User overrides org.mozilla.firefox.desktop with Hidden=true -> MUST NOT resurface from sys_apps!
    fs::write(
        user_apps.join("org.mozilla.firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox\nHidden=true\n",
    )
    .unwrap();

    fs::write(
        sys_apps.join("org.banyux.ControlCenter.desktop"),
        "[Desktop Entry]\nType=Application\nName=BANYUX Control Center\nComment=Manage BANYUX OS\nKeywords=system;health;tuner;\nExec=banyux-cc\nIcon=org.banyux.ControlCenter\n",
    )
    .unwrap();

    fs::write(
        sys_apps.join("org.kde.only.desktop"),
        "[Desktop Entry]\nType=Application\nName=KDE Tool\nExec=kde-only\nOnlyShowIn=KDE;\n",
    )
    .unwrap();

    fs::write(
        sys_apps.join("org.missing.tryexec.desktop"),
        "[Desktop Entry]\nType=Application\nName=Missing App\nTryExec=/nonexistent/missing_bin\nExec=banyux-cc\n",
    )
    .unwrap();

    fs::write(
        sys_apps.join("malformed.desktop"),
        "not a desktop file at all\nName=Broken\n",
    )
    .unwrap();

    let path_env = OsString::from(bin_dir.as_os_str());
    let items = discover_applications(
        &[user_apps, sys_apps],
        Some("GNOME:BANYUX"),
        Some(&path_env),
    );

    assert_eq!(
        items.len(),
        1,
        "Only BANYUX Control Center should be visible (Firefox shadowed by user Hidden=true, KDE filtered by OnlyShowIn, TryExec missing, malformed skipped), got: {items:?}"
    );
    let cc = &items[0];
    assert_eq!(cc.title, "BANYUX Control Center");
    assert_eq!(cc.category, ActionCategory::Application);
    assert_eq!(cc.availability, Availability::Available);
    assert!(cc.keywords.iter().any(|k| k == "banyux-cc"));
    assert!(cc.keywords.iter().any(|k| k == "tuner"));
    assert!(
        matches!(&cc.payload, ActionPayload::DesktopApp { program, .. } if program == "banyux-cc")
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn system_actions_and_quick_settings_distinguish_direct_apply_vs_settings_page_vs_unavailable() {
    use banyux_quick_action::execution::Dispatcher;
    use banyux_quick_action::integration::desktop_env::probe_session_tools;
    use banyux_quick_action::model::{DirectOutcomeKind, ExecutionOutcome};
    use banyux_quick_action::providers::quick_settings::build_quick_settings_actions;
    use banyux_quick_action::providers::system_actions::build_system_actions;
    use std::collections::BTreeMap;

    let tmp = std::env::temp_dir().join(format!("banyux_qa_sys_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let bin1 = tmp.join("bin_no_ppd");
    write_exec_stub(&bin1, "loginctl");
    write_exec_stub(&bin1, "systemctl");
    write_exec_stub(&bin1, "banyux-control-center");

    let mut env_map = BTreeMap::new();
    env_map.insert("XDG_CURRENT_DESKTOP".to_string(), "GNOME".to_string());
    env_map.insert("XDG_SESSION_TYPE".to_string(), "wayland".to_string());

    let probe1 = probe_session_tools(Some(bin1.as_os_str()), &env_map);
    let sys_items = build_system_actions(&probe1);
    assert!(sys_items
        .iter()
        .any(|i| i.id == "sys.lock-screen" && i.availability.is_available()));
    assert!(sys_items
        .iter()
        .any(|i| i.id == "sys.banyux-control-center" && i.availability.is_available()));

    let reboot = sys_items
        .iter()
        .find(|i| i.id == "sys.reboot")
        .expect("sys.reboot registered");
    // Unconfirmed disruptive action MUST fail closed!
    assert!(matches!(
        Dispatcher::execute_item(reboot, false, true),
        Err(QaError::ConfirmationRequired(_))
    ));
    // Confirmed dry-run succeeds cleanly
    assert!(matches!(
        Dispatcher::execute_item(reboot, true, true).unwrap(),
        ExecutionOutcome::AppliedDirectly { .. }
    ));

    // Without powerprofilesctl, power actions must NOT pretend AppliedDirectly;
    // since banyux-control-center IS present, they open System Tuner page honestly (OpenedSettingsPage),
    // while bluetooth (no gnome-control-center) is Unavailable!
    let qs1 = build_quick_settings_actions(&probe1);
    let pwr1 = qs1
        .iter()
        .find(|i| i.id == "set.power-balanced")
        .expect("set.power-balanced");
    assert!(matches!(
        &pwr1.payload,
        ActionPayload::DirectCommand {
            outcome_kind: DirectOutcomeKind::OpenedSettingsPage,
            ..
        }
    ));
    assert!(matches!(
        Dispatcher::execute_item(pwr1, false, true).unwrap(),
        ExecutionOutcome::OpenedSettingsPage { .. }
    ));

    let bt1 = qs1
        .iter()
        .find(|i| i.id == "set.bluetooth")
        .expect("set.bluetooth");
    assert!(!bt1.availability.is_available());
    assert!(matches!(
        Dispatcher::execute_item(bt1, false, true),
        Err(QaError::Unsupported(_))
    ));

    // Now add powerprofilesctl and gnome-control-center -> power applies directly, bluetooth opens settings page!
    let bin2 = tmp.join("bin_with_ppd");
    write_exec_stub(&bin2, "powerprofilesctl");
    write_exec_stub(&bin2, "gnome-control-center");
    let probe2 = probe_session_tools(Some(bin2.as_os_str()), &env_map);
    let qs2 = build_quick_settings_actions(&probe2);
    let pwr2 = qs2
        .iter()
        .find(|i| i.id == "set.power-balanced")
        .expect("set.power-balanced");
    assert!(matches!(
        &pwr2.payload,
        ActionPayload::DirectCommand {
            outcome_kind: DirectOutcomeKind::AppliedDirectly,
            ..
        }
    ));
    assert!(matches!(
        Dispatcher::execute_item(pwr2, false, true).unwrap(),
        ExecutionOutcome::AppliedDirectly { .. }
    ));
    let bt2 = qs2
        .iter()
        .find(|i| i.id == "set.bluetooth")
        .expect("set.bluetooth");
    assert!(bt2.availability.is_available());
    assert!(matches!(
        Dispatcher::execute_item(bt2, false, true).unwrap(),
        ExecutionOutcome::OpenedSettingsPage { .. }
    ));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn shortcut_integration_detects_gnome_alt_space_conflict_and_renders_honest_manual_fallbacks() {
    use banyux_quick_action::integration::desktop_env::{probe_session_tools, DesktopEnvironment};
    use banyux_quick_action::integration::shortcuts::{
        evaluate_shortcut_registration, render_manual_shortcut_guide, ShortcutStatus,
    };
    use std::collections::BTreeMap;

    let tmp = std::env::temp_dir().join(format!("banyux_qa_sc_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let bin = tmp.join("bin");
    write_exec_stub(&bin, "gsettings");

    let mut gnome_env = BTreeMap::new();
    gnome_env.insert("XDG_CURRENT_DESKTOP".to_string(), "GNOME".to_string());
    let gnome_probe = probe_session_tools(Some(bin.as_os_str()), &gnome_env);

    // Default GNOME activate-window-menu owns <Alt>space -> ConflictDetected when !force
    let st_conflict =
        evaluate_shortcut_registration("<Alt>space", &gnome_probe, Some("['<Alt>space']"), false);
    assert!(
        matches!(st_conflict, ShortcutStatus::ConflictDetected { .. }),
        "Must detect GNOME window-menu conflict on <Alt>space, got {st_conflict:?}"
    );

    // Non-conflicting accelerator or --force -> SupportedViaGSettings
    let st_ok = evaluate_shortcut_registration(
        "<Ctrl><Alt>space",
        &gnome_probe,
        Some("['<Alt>space']"),
        false,
    );
    assert!(matches!(
        st_ok,
        ShortcutStatus::SupportedViaGSettings { .. }
    ));

    // Hyprland / Sway / KDE must NEVER pretend gsettings auto-registration works!
    for (desk_str, expected_de) in [
        ("Hyprland", DesktopEnvironment::Hyprland),
        ("sway", DesktopEnvironment::Sway),
        ("KDE", DesktopEnvironment::Kde),
    ] {
        let mut de_env = BTreeMap::new();
        de_env.insert("XDG_CURRENT_DESKTOP".to_string(), desk_str.to_string());
        let p = probe_session_tools(Some(bin.as_os_str()), &de_env);
        let st = evaluate_shortcut_registration("<Alt>space", &p, None, false);
        match st {
            ShortcutStatus::ManualSetupRequired {
                desktop,
                instructions,
            } => {
                assert_eq!(desktop, expected_de);
                assert!(instructions.contains("banyux-quick-action --toggle"));
            }
            other => panic!("Expected ManualSetupRequired for {desk_str}, got {other:?}"),
        }
    }

    let guide = render_manual_shortcut_guide("<Alt>space", DesktopEnvironment::Xfce);
    assert!(guide.contains("banyux-quick-action --toggle"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn installer_and_uninstaller_stage_binary_desktop_and_all_hicolor_icons_cleanly() {
    use std::process::Command;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let install_sh = root.join("scripts/install.sh");
    let uninstall_sh = root.join("scripts/uninstall.sh");
    assert!(install_sh.is_file(), "scripts/install.sh must exist");
    assert!(uninstall_sh.is_file(), "scripts/uninstall.sh must exist");

    let tmp = std::env::temp_dir().join(format!("banyux_qa_inst_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let prefix = tmp.join("usr");
    let fake_bin = write_exec_stub(&tmp.join("stage"), "banyux-quick-action");

    let out = Command::new("bash")
        .arg(&install_sh)
        .arg("--prefix")
        .arg(&prefix)
        .arg("--binary")
        .arg(&fake_bin)
        .arg("--skip-dep-check")
        .arg("--no-cache-update")
        .output()
        .expect("run scripts/install.sh");
    assert!(
        out.status.success(),
        "install.sh failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(prefix.join("bin/banyux-quick-action").is_file());
    let desktop_file = prefix.join("share/applications/org.banyux.QuickAction.desktop");
    assert!(desktop_file.is_file());
    for sz in [16u32, 24, 32, 48, 64, 128, 256, 512] {
        let icon_p = prefix.join(format!(
            "share/icons/hicolor/{sz}x{sz}/apps/org.banyux.QuickAction.png"
        ));
        assert!(icon_p.is_file(), "missing {sz}x{sz} icon");
        let bytes = fs::read(&icon_p).unwrap();
        assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n");
    }
    assert!(prefix
        .join("share/icons/hicolor/scalable/apps/org.banyux.QuickAction.svg")
        .is_file());

    let un_out = Command::new("bash")
        .arg(&uninstall_sh)
        .arg("--prefix")
        .arg(&prefix)
        .output()
        .expect("run scripts/uninstall.sh");
    assert!(un_out.status.success());
    assert!(!prefix.join("bin/banyux-quick-action").exists());
    assert!(!desktop_file.exists());

    let _ = fs::remove_dir_all(&tmp);
}
