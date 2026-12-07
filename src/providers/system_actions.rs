// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::integration::desktop_env::SessionProbe;
use crate::model::{
    ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy, DirectOutcomeKind,
};
use std::path::Path;

pub fn build_system_actions(probe: &SessionProbe) -> Vec<ActionItem> {
    let mut actions = Vec::new();

    // 1. BANYUX Control Center
    actions.push(make_bin_action(
        "sys.banyux-control-center",
        "Open BANYUX Control Center",
        "Launch native BANYUX OS health, storage, network, and backup center",
        Some("org.banyux.ControlCenter"),
        &["control", "dashboard", "health", "settings", "banyux"],
        probe.banyux_control_center.as_deref(),
        &[],
        ConfirmationPolicy::None,
        DirectOutcomeKind::LaunchedDetached,
        "banyux-control-center is not installed on PATH",
    ));

    // 2. Open Terminal
    actions.push(make_bin_action(
        "sys.open-terminal",
        "Open Terminal",
        "Launch the desktop terminal emulator",
        Some("utilities-terminal"),
        &["shell", "console", "bash", "cli"],
        probe.terminal_bin.as_deref(),
        &[],
        ConfirmationPolicy::None,
        DirectOutcomeKind::LaunchedDetached,
        "No supported terminal emulator found on PATH",
    ));

    // 3. Open File Manager
    let fm_bin = probe
        .file_manager_bin
        .as_deref()
        .or(probe.xdg_open.as_deref());
    let home_arg = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let fm_args: Vec<String> = if probe.file_manager_bin.is_some() {
        Vec::new()
    } else {
        vec![home_arg]
    };
    actions.push(make_bin_action_owned_args(
        "sys.open-file-manager",
        "Open File Manager",
        "Browse user home directory in the default file manager",
        Some("system-file-manager"),
        &["files", "nautilus", "dolphin", "thunar", "browse"],
        fm_bin,
        fm_args,
        ConfirmationPolicy::None,
        DirectOutcomeKind::LaunchedDetached,
        "No file manager or xdg-open utility found",
    ));

    // 4. Lock Screen
    actions.push(make_bin_action(
        "sys.lock-screen",
        "Lock Screen",
        "Lock the active user desktop session via systemd-logind",
        Some("system-lock-screen"),
        &["lock", "security", "screen"],
        probe.loginctl.as_deref(),
        &["lock-session"],
        ConfirmationPolicy::None,
        DirectOutcomeKind::AppliedDirectly,
        "loginctl is not available on this system",
    ));

    // 5. Logout (Confirmation required)
    let current_user = std::env::var("USER").unwrap_or_default();
    let logout_bin = if current_user.is_empty() {
        None
    } else {
        probe.loginctl.as_deref()
    };
    actions.push(make_bin_action_owned_args(
        "sys.logout",
        "Log Out Session",
        "Terminate the current desktop user session",
        Some("system-log-out"),
        &["logout", "signout", "session"],
        logout_bin,
        vec!["terminate-user".to_string(), current_user],
        ConfirmationPolicy::Required {
            warning: "Logging out will close all open applications in your current session."
                .to_string(),
        },
        DirectOutcomeKind::AppliedDirectly,
        "loginctl or USER environment variable is unavailable",
    ));

    // 6. Reboot (Confirmation required)
    actions.push(make_bin_action(
        "sys.reboot",
        "Reboot System",
        "Safely restart the computer via systemd",
        Some("system-reboot"),
        &["restart", "reboot", "power"],
        probe.systemctl.as_deref(),
        &["reboot"],
        ConfirmationPolicy::Required {
            warning: "Rebooting will close running applications. Save your work before confirming."
                .to_string(),
        },
        DirectOutcomeKind::AppliedDirectly,
        "systemctl is not available on this system",
    ));

    // 7. Shutdown (Confirmation required)
    actions.push(make_bin_action(
        "sys.shutdown",
        "Shut Down System",
        "Safely power off the computer via systemd",
        Some("system-shutdown"),
        &["poweroff", "shutdown", "halt", "turn off"],
        probe.systemctl.as_deref(),
        &["poweroff"],
        ConfirmationPolicy::Required {
            warning:
                "Shutting down will power off the machine immediately. Save any open documents first."
                    .to_string(),
        },
        DirectOutcomeKind::AppliedDirectly,
        "systemctl is not available on this system",
    ));

    actions
}

#[allow(clippy::too_many_arguments)]
fn make_bin_action(
    id: &str,
    title: &str,
    desc: &str,
    icon: Option<&str>,
    keywords: &[&str],
    bin: Option<&Path>,
    args: &[&str],
    confirmation: ConfirmationPolicy,
    outcome_kind: DirectOutcomeKind,
    missing_reason: &str,
) -> ActionItem {
    make_bin_action_owned_args(
        id,
        title,
        desc,
        icon,
        keywords,
        bin,
        args.iter().map(|s| (*s).to_string()).collect(),
        confirmation,
        outcome_kind,
        missing_reason,
    )
}

#[allow(clippy::too_many_arguments)]
fn make_bin_action_owned_args(
    id: &str,
    title: &str,
    desc: &str,
    icon: Option<&str>,
    keywords: &[&str],
    bin: Option<&Path>,
    args: Vec<String>,
    confirmation: ConfirmationPolicy,
    outcome_kind: DirectOutcomeKind,
    missing_reason: &str,
) -> ActionItem {
    let (availability, program) = match bin {
        Some(p) => (Availability::Available, p.to_string_lossy().into_owned()),
        None => (
            Availability::Unavailable {
                reason: missing_reason.to_string(),
            },
            String::new(),
        ),
    };

    ActionItem {
        id: id.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        category: ActionCategory::System,
        icon_name: icon.map(ToString::to_string),
        keywords: keywords.iter().map(|s| (*s).to_string()).collect(),
        availability,
        confirmation,
        payload: ActionPayload::DirectCommand {
            program,
            args,
            working_dir: None,
            outcome_kind,
        },
    }
}
