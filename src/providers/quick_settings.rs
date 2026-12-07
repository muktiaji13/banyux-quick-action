// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::integration::desktop_env::SessionProbe;
use crate::model::{
    ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy, DirectOutcomeKind,
};

pub fn build_quick_settings_actions(probe: &SessionProbe) -> Vec<ActionItem> {
    let mut actions = Vec::new();

    // 1. Power Profile actions: direct ONLY when powerprofilesctl is installed;
    // otherwise honestly open System Tuner / Power Settings page if available!
    for (id, label, ppd_arg) in [
        ("set.power-balanced", "Balanced", "balanced"),
        ("set.power-saver", "Power Saver", "power-saver"),
        ("set.power-performance", "Performance", "performance"),
    ] {
        if let Some(ppd) = &probe.powerprofilesctl {
            actions.push(ActionItem {
                id: id.to_string(),
                title: format!("Switch Power Profile: {label}"),
                description: format!(
                    "Applies '{ppd_arg}' profile directly via power-profiles-daemon"
                ),
                category: ActionCategory::Settings,
                icon_name: Some("preferences-system-power".to_string()),
                keywords: vec![
                    "power".to_string(),
                    "battery".to_string(),
                    "governor".to_string(),
                    ppd_arg.to_string(),
                ],
                availability: Availability::Available,
                confirmation: ConfirmationPolicy::None,
                payload: ActionPayload::DirectCommand {
                    program: ppd.to_string_lossy().into_owned(),
                    args: vec!["set".to_string(), ppd_arg.to_string()],
                    working_dir: None,
                    outcome_kind: DirectOutcomeKind::AppliedDirectly,
                },
            });
        } else if let Some(bcc) = &probe.banyux_control_center {
            actions.push(ActionItem {
                id: id.to_string(),
                title: format!("Open Power & System Tuner ({label})"),
                description:
                    "powerprofilesctl not installed; opens BANYUX Control Center System Tuner"
                        .to_string(),
                category: ActionCategory::Settings,
                icon_name: Some("org.banyux.ControlCenter".to_string()),
                keywords: vec![
                    "power".to_string(),
                    "tuner".to_string(),
                    "governor".to_string(),
                    ppd_arg.to_string(),
                ],
                availability: Availability::Available,
                confirmation: ConfirmationPolicy::None,
                payload: ActionPayload::DirectCommand {
                    program: bcc.to_string_lossy().into_owned(),
                    args: Vec::new(),
                    working_dir: None,
                    outcome_kind: DirectOutcomeKind::OpenedSettingsPage,
                },
            });
        } else if let Some(gcc) = &probe.gnome_control_center {
            actions.push(ActionItem {
                id: id.to_string(),
                title: format!("Open Power Settings ({label})"),
                description: "Direct daemon unavailable; opens GNOME Power Settings panel"
                    .to_string(),
                category: ActionCategory::Settings,
                icon_name: Some("preferences-system-power".to_string()),
                keywords: vec!["power".to_string(), ppd_arg.to_string()],
                availability: Availability::Available,
                confirmation: ConfirmationPolicy::None,
                payload: ActionPayload::DirectCommand {
                    program: gcc.to_string_lossy().into_owned(),
                    args: vec!["power".to_string()],
                    working_dir: None,
                    outcome_kind: DirectOutcomeKind::OpenedSettingsPage,
                },
            });
        } else {
            actions.push(ActionItem {
                id: id.to_string(),
                title: format!("Switch Power Profile: {label}"),
                description: "Power profile switching interface".to_string(),
                category: ActionCategory::Settings,
                icon_name: Some("preferences-system-power".to_string()),
                keywords: vec!["power".to_string(), ppd_arg.to_string()],
                availability: Availability::Unavailable {
                    reason:
                        "Neither powerprofilesctl nor a supported Power Settings panel is installed"
                            .to_string(),
                },
                confirmation: ConfirmationPolicy::None,
                payload: ActionPayload::DirectCommand {
                    program: String::new(),
                    args: Vec::new(),
                    working_dir: None,
                    outcome_kind: DirectOutcomeKind::OpenedSettingsPage,
                },
            });
        }
    }

    // 2. Desktop Settings Panels (always honestly report OpenedSettingsPage, never claim direct mutation)
    let panels = [
        (
            "set.wifi",
            "Open Wi-Fi & Network Settings",
            "Open desktop wireless and network configuration page",
            "wifi",
            "kcm_networkmanagement",
            "preferences-system-network",
            &["wifi", "wireless", "network", "internet"][..],
        ),
        (
            "set.bluetooth",
            "Open Bluetooth Settings",
            "Open desktop Bluetooth device configuration page",
            "bluetooth",
            "kcm_bluetooth",
            "preferences-system-bluetooth",
            &["bluetooth", "audio", "pair"][..],
        ),
        (
            "set.sound",
            "Open Sound Settings",
            "Open desktop audio output and microphone settings page",
            "sound",
            "kcm_pulseaudio",
            "preferences-desktop-sound",
            &["audio", "volume", "speaker", "microphone"][..],
        ),
        (
            "set.display",
            "Open Display Settings",
            "Open desktop monitor resolution, scale, and refresh-rate page",
            "display",
            "kcm_kscreen",
            "preferences-desktop-display",
            &["monitor", "screen", "resolution", "scale"][..],
        ),
        (
            "set.appearance",
            "Open Desktop Appearance Settings",
            "Open desktop theme, dark mode, and wallpaper settings page",
            "background",
            "kcm_lookandfeel",
            "preferences-desktop-wallpaper",
            &["theme", "dark", "light", "wallpaper", "appearance"][..],
        ),
    ];

    for (id, title, desc, gnome_panel, kde_kcm, icon, kws) in panels {
        let resolved: Option<(String, Vec<String>)> = if let Some(gcc) = &probe.gnome_control_center
        {
            Some((
                gcc.to_string_lossy().into_owned(),
                vec![gnome_panel.to_string()],
            ))
        } else if let Some(kde) = &probe.kde_systemsettings {
            Some((
                kde.to_string_lossy().into_owned(),
                vec![kde_kcm.to_string()],
            ))
        } else if let Some(xfce) = &probe.xfce_settings_manager {
            Some((xfce.to_string_lossy().into_owned(), Vec::new()))
        } else if (id == "set.appearance" || id == "set.wifi")
            && probe.banyux_control_center.is_some()
        {
            probe
                .banyux_control_center
                .as_ref()
                .map(|p| (p.to_string_lossy().into_owned(), Vec::new()))
        } else {
            None
        };

        let (availability, program, args) = match resolved {
            Some((prog, a)) => (Availability::Available, prog, a),
            None => (
                Availability::Unavailable {
                    reason: "No supported desktop settings application found on PATH".to_string(),
                },
                String::new(),
                Vec::new(),
            ),
        };

        actions.push(ActionItem {
            id: id.to_string(),
            title: title.to_string(),
            description: desc.to_string(),
            category: ActionCategory::Settings,
            icon_name: Some(icon.to_string()),
            keywords: kws.iter().map(|s| (*s).to_string()).collect(),
            availability,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::DirectCommand {
                program,
                args,
                working_dir: None,
                outcome_kind: DirectOutcomeKind::OpenedSettingsPage,
            },
        });
    }

    actions
}
