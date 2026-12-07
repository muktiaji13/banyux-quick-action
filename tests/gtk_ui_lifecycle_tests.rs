// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::app::{is_running_as_root, parse_cli_args, CliCommand};
use banyux_quick_action::error::QaError;
use banyux_quick_action::fs_safe::{
    open_dir_nofollow, read_regular_file_nofollow, sanitize_text, write_regular_file_atomic,
};
use banyux_quick_action::model::ActionCategory;
use banyux_quick_action::ui::launcher::{
    active_idle_timer_count, build_mock_seed_items, LauncherWindow,
};
use gtk4::prelude::*;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;

fn verify_root_guard_and_cli_parsing() {
    assert!(is_running_as_root(0), "euid 0 must be blocked");
    assert!(
        !is_running_as_root(1000),
        "normal user euid must be allowed"
    );

    assert_eq!(
        parse_cli_args(&["--toggle".to_string()]).unwrap(),
        CliCommand::LaunchGui {
            toggle: true,
            initial_query: None,
        }
    );
    assert_eq!(
        parse_cli_args(&["--query".to_string(), "firefox".to_string()]).unwrap(),
        CliCommand::LaunchGui {
            toggle: false,
            initial_query: Some("firefox".to_string()),
        }
    );
    assert_eq!(
        parse_cli_args(&[
            "--search-cli".to_string(),
            "port".to_string(),
            "--json".to_string()
        ])
        .unwrap(),
        CliCommand::SearchCli {
            query: "port".to_string(),
            json: true,
        }
    );
    assert_eq!(
        parse_cli_args(&[
            "--register-shortcut".to_string(),
            "<Ctrl><Alt>space".to_string(),
            "--force".to_string()
        ])
        .unwrap(),
        CliCommand::RegisterShortcut {
            accelerator: Some("<Ctrl><Alt>space".to_string()),
            force: true,
        }
    );
    assert_eq!(
        parse_cli_args(&["--doctor".to_string()]).unwrap(),
        CliCommand::Doctor
    );
    assert_eq!(
        parse_cli_args(&["--version".to_string()]).unwrap(),
        CliCommand::Version
    );
}

fn verify_fs_safe_primitives() {
    assert_eq!(
        sanitize_text("Hello\u{202E}World\x07\nTest"),
        "HelloWorld Test"
    );

    let tmp = std::env::temp_dir().join(format!("banyux_qa_m1_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("real")).unwrap();
    symlink(tmp.join("real"), tmp.join("sym")).unwrap();

    // Symlink dir and '/.' bypass must both raise SafetyViolation
    assert!(matches!(
        open_dir_nofollow(&tmp.join("sym")),
        Err(QaError::SafetyViolation(_))
    ));
    let dot_path = PathBuf::from(format!("{}/.", tmp.join("sym").display()));
    assert!(matches!(
        open_dir_nofollow(&dot_path),
        Err(QaError::SafetyViolation(_))
    ));

    // Missing directory returns Ok(None) via structured NotFound
    assert_eq!(
        read_regular_file_nofollow(&tmp.join("missing_dir"), "config.json", 4096).unwrap(),
        None
    );

    // Restrictive umask 0077 still honors explicit mode via fchmod
    let prev = unsafe { libc::umask(0o077) };
    let res = write_regular_file_atomic(
        &tmp.join("cfg/sub"),
        "config.json",
        b"{\"schema_version\":1}\n",
        0o644,
        0o755,
    );
    unsafe {
        libc::umask(prev);
    }
    res.expect("atomic write succeeds");
    let mode = fs::metadata(tmp.join("cfg/sub/config.json"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o644);

    let _ = fs::remove_dir_all(&tmp);
}

fn pump_glib_events() {
    let ctx = gtk4::glib::MainContext::default();
    for _ in 0..40 {
        if !ctx.iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

fn verify_gtk4_floating_launcher_ui() {
    gtk4::init().expect("GTK4 init under Xvfb");

    let css = banyux_quick_action::ui::load_css_provider();
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let seed = build_mock_seed_items();
    assert!(
        seed.len() >= 7,
        "mock seed must include items across launcher categories"
    );

    let launcher = LauncherWindow::new_with_items(seed);
    let win = launcher.window();
    assert!(win.has_css_class("banyux-launcher-window"));
    assert_eq!(win.default_width(), 680);

    win.present();
    pump_glib_events();

    assert!(launcher.visible_result_count() >= 5);
    assert_eq!(launcher.selected_index(), Some(0));
    assert_eq!(active_idle_timer_count(), 0, "zero idle recurring timers");

    // Strict horizontal column alignment check across all result rows (no zig-zag icons, titles, or badges!)
    let mut icon_xs: Vec<f32> = Vec::new();
    let mut text_xs: Vec<f32> = Vec::new();
    let mut meta_rights: Vec<f32> = Vec::new();
    let lb = launcher.list_box();
    let mut r_idx = 0;
    while let Some(row) = lb.row_at_index(r_idx) {
        if let Some(hbox) = row.child() {
            if let Some(icon_w) = hbox.first_child() {
                assert!(
                    !icon_w.compute_expand(gtk4::Orientation::Horizontal),
                    "Row {r_idx} icon badge must NOT expand horizontally (causes zig-zag indentation!)"
                );
                if let Some(ib) = icon_w.compute_bounds(lb) {
                    icon_xs.push(ib.x());
                }
                if let Some(text_col) = icon_w.next_sibling() {
                    if let Some(tb) = text_col.compute_bounds(lb) {
                        text_xs.push(tb.x());
                    }
                    if let Some(meta_box) = text_col.next_sibling() {
                        if let Some(mb) = meta_box.compute_bounds(lb) {
                            meta_rights.push(mb.x() + mb.width());
                        }
                    }
                }
            }
        }
        r_idx += 1;
    }
    assert!(icon_xs.len() >= 5, "must measure >= 5 rows");
    for (idx, &ix) in icon_xs.iter().enumerate() {
        assert!(
            (ix - icon_xs[0]).abs() < 0.5,
            "Row {idx} icon X={ix} drifted from Row 0 icon X={}",
            icon_xs[0]
        );
    }
    for (idx, &tx) in text_xs.iter().enumerate() {
        assert!(
            (tx - text_xs[0]).abs() < 0.5,
            "Row {idx} title column X={tx} drifted from Row 0 title column X={}",
            text_xs[0]
        );
    }
    for (idx, &mr) in meta_rights.iter().enumerate() {
        assert!(
            (mr - meta_rights[0]).abs() < 0.5,
            "Row {idx} right badge edge X={mr} drifted from Row 0 right badge edge X={}",
            meta_rights[0]
        );
    }

    // Keyboard Down / Up navigation
    let first_id = launcher.selected_action_id().expect("initial selection");
    launcher.select_next();
    assert_eq!(launcher.selected_index(), Some(1));
    assert_ne!(
        launcher.selected_action_id().as_deref(),
        Some(first_id.as_str())
    );
    launcher.select_prev();
    assert_eq!(launcher.selected_index(), Some(0));

    // Category cycling across All + 7 categories (8 steps wraps back to None / All)
    assert_eq!(launcher.active_category_filter(), None);
    launcher.cycle_category_next();
    assert_eq!(
        launcher.active_category_filter(),
        Some(ActionCategory::Application)
    );
    for _ in 0..7 {
        launcher.cycle_category_next();
    }
    assert_eq!(launcher.active_category_filter(), None);

    // Search filtering & Empty state
    launcher.set_query("zzzz_no_match_999");
    pump_glib_events();
    assert_eq!(launcher.visible_result_count(), 0);
    assert!(launcher.is_empty_state_visible());

    // Disruptive action triggers confirmation modal instead of blind execution,
    // AND navigating away (Down/Up/query change) MUST automatically cancel pending confirmation!
    launcher.set_query("");
    pump_glib_events();
    launcher.set_query("Reboot System");
    pump_glib_events();
    assert!(launcher.visible_result_count() >= 1);
    assert!(!launcher.is_confirm_dialog_open());
    launcher.trigger_activate_selected();
    pump_glib_events();
    assert!(
        launcher.is_confirm_dialog_open(),
        "disruptive Reboot action must open confirmation dialog"
    );
    // Navigating with Down or changing query must immediately cancel the open confirmation banner!
    launcher.select_next();
    pump_glib_events();
    assert!(
        !launcher.is_confirm_dialog_open(),
        "Important #4: arrow navigation must cancel pending confirmation so Enter never misfires Reboot"
    );

    // Execution feedback drawer visibility
    launcher.show_feedback("Running workflow…", "system_snapshot.mkti", true);
    pump_glib_events();
    assert!(launcher.is_feedback_visible());

    assert_eq!(active_idle_timer_count(), 0, "still zero idle timers");
    win.close();
    pump_glib_events();
}

fn main() {
    verify_root_guard_and_cli_parsing();
    verify_fs_safe_primitives();
    verify_gtk4_floating_launcher_ui();
    println!("gtk_ui_lifecycle_tests: all Milestone 1 checks passed");
}
