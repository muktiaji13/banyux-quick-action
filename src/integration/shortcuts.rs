// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use crate::fs_safe::sanitize_text;
use crate::integration::desktop_env::{probe_live_session, DesktopEnvironment, SessionProbe};
use std::process::Command;

const CUSTOM_SLOT_PATH: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/banyux-quick-action/";
const MEDIA_KEYS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const CUSTOM_KEYBINDING_SCHEMA: &str =
    "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/banyux-quick-action/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutStatus {
    SupportedViaGSettings {
        accelerator: String,
    },
    ConflictDetected {
        accelerator: String,
        conflicting_binding: String,
        remediation: String,
    },
    ManualSetupRequired {
        desktop: DesktopEnvironment,
        instructions: String,
    },
    Registered {
        accelerator: String,
        slot_path: String,
    },
}

pub fn evaluate_shortcut_registration(
    accelerator: &str,
    probe: &SessionProbe,
    wm_menu_binding: Option<&str>,
    force: bool,
) -> ShortcutStatus {
    let accel = if accelerator.trim().is_empty() {
        "<Alt>space"
    } else {
        accelerator.trim()
    };

    let supports_gnome_gsettings = matches!(
        probe.desktop,
        DesktopEnvironment::Gnome | DesktopEnvironment::BanyuxGnome
    ) && probe.gsettings.is_some();

    if !supports_gnome_gsettings {
        return ShortcutStatus::ManualSetupRequired {
            desktop: probe.desktop,
            instructions: render_manual_shortcut_guide(accel, probe.desktop),
        };
    }

    if !force {
        if let Some(wm_val) = wm_menu_binding {
            if wm_val
                .to_ascii_lowercase()
                .contains(&accel.to_ascii_lowercase())
            {
                return ShortcutStatus::ConflictDetected {
                    accelerator: accel.to_string(),
                    conflicting_binding:
                        "org.gnome.desktop.wm.keybindings activate-window-menu".to_string(),
                    remediation: format!(
                        "'{accel}' is currently bound to GNOME's window menu. Run 'banyux-quick-action --register-shortcut \"<Ctrl><Alt>space\"' (recommended) or pass '--force' to override '{accel}'."
                    ),
                };
            }
        }
    }

    ShortcutStatus::SupportedViaGSettings {
        accelerator: accel.to_string(),
    }
}

pub fn render_manual_shortcut_guide(accelerator: &str, desktop: DesktopEnvironment) -> String {
    let accel = sanitize_text(accelerator);
    match desktop {
        DesktopEnvironment::Hyprland => format!(
            "Hyprland (Wayland): Add to ~/.config/hypr/hyprland.conf:\n  bind = ALT, SPACE, exec, banyux-quick-action --toggle\n  (Requested accelerator: {accel})"
        ),
        DesktopEnvironment::Sway => format!(
            "Sway (Wayland): Add to ~/.config/sway/config:\n  bindsym Mod1+space exec banyux-quick-action --toggle\n  (Requested accelerator: {accel})"
        ),
        DesktopEnvironment::Kde => format!(
            "KDE Plasma: Open System Settings -> Keyboard -> Shortcuts -> Add New -> Command, set command to:\n  banyux-quick-action --toggle\n  and assign shortcut '{accel}'."
        ),
        DesktopEnvironment::Xfce => format!(
            "XFCE: Open Settings -> Keyboard -> Application Shortcuts -> Add:\n  Command: banyux-quick-action --toggle\n  Shortcut: {accel}"
        ),
        DesktopEnvironment::Gnome | DesktopEnvironment::BanyuxGnome => format!(
            "GNOME: Open Settings -> Keyboard -> View and Customize Shortcuts -> Custom Shortcuts:\n  Command: banyux-quick-action --toggle\n  Shortcut: {accel}"
        ),
        DesktopEnvironment::Other => format!(
            "Desktop Environment ({}) does not expose verified automatic global keybinding registration.\nBind '{accel}' in your window manager / desktop settings to:\n  banyux-quick-action --toggle",
            desktop.label()
        ),
    }
}

pub fn register_gnome_shortcut(
    accelerator: &str,
    command: &str,
    force: bool,
) -> Result<ShortcutStatus, QaError> {
    let probe = probe_live_session();
    let wm_binding = probe
        .gsettings
        .as_ref()
        .and_then(|gs| {
            Command::new(gs)
                .args([
                    "get",
                    "org.gnome.desktop.wm.keybindings",
                    "activate-window-menu",
                ])
                .output()
                .ok()
        })
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

    let eval = evaluate_shortcut_registration(accelerator, &probe, wm_binding.as_deref(), force);
    let ShortcutStatus::SupportedViaGSettings { accelerator: accel } = eval else {
        return Ok(eval);
    };

    let Some(gs) = &probe.gsettings else {
        return Ok(ShortcutStatus::ManualSetupRequired {
            desktop: probe.desktop,
            instructions: render_manual_shortcut_guide(&accel, probe.desktop),
        });
    };

    // Verify media-keys schema exists before writing
    let list_out = Command::new(gs)
        .args(["get", MEDIA_KEYS_SCHEMA, "custom-keybindings"])
        .output()
        .map_err(|e| QaError::ExecutionFailed(format!("Failed running gsettings: {e}")))?;
    if !list_out.status.success() {
        return Ok(ShortcutStatus::ManualSetupRequired {
            desktop: probe.desktop,
            instructions: render_manual_shortcut_guide(&accel, probe.desktop),
        });
    }

    if force
        && wm_binding
            .as_deref()
            .is_some_and(|w| w.to_ascii_lowercase().contains(&accel.to_ascii_lowercase()))
    {
        let _ = Command::new(gs)
            .args([
                "set",
                "org.gnome.desktop.wm.keybindings",
                "activate-window-menu",
                "[]",
            ])
            .status();
    }

    let cur_list = String::from_utf8_lossy(&list_out.stdout).trim().to_string();
    let updated_list = append_gvariant_path_list(&cur_list, CUSTOM_SLOT_PATH);

    for args in [
        vec![
            "set",
            MEDIA_KEYS_SCHEMA,
            "custom-keybindings",
            &updated_list,
        ],
        vec![
            "set",
            CUSTOM_KEYBINDING_SCHEMA,
            "name",
            "BANYUX Quick Action",
        ],
        vec!["set", CUSTOM_KEYBINDING_SCHEMA, "command", command],
        vec!["set", CUSTOM_KEYBINDING_SCHEMA, "binding", &accel],
    ] {
        let out = Command::new(gs)
            .args(&args)
            .output()
            .map_err(|e| QaError::ExecutionFailed(format!("gsettings set failed: {e}")))?;
        if !out.status.success() {
            return Err(QaError::ExecutionFailed(format!(
                "gsettings rejected shortcut registration: {}",
                sanitize_text(&String::from_utf8_lossy(&out.stderr))
            )));
        }
    }

    Ok(ShortcutStatus::Registered {
        accelerator: accel,
        slot_path: CUSTOM_SLOT_PATH.to_string(),
    })
}

fn append_gvariant_path_list(current: &str, slot: &str) -> String {
    if current.contains(slot) {
        return current.to_string();
    }
    let trimmed = current.trim();
    if trimmed == "@as []" || trimmed == "[]" || trimmed.is_empty() {
        return format!("['{slot}']");
    }
    if let Some(stripped) = trimmed.strip_suffix(']') {
        return format!("{stripped}, '{slot}']");
    }
    format!("['{slot}']")
}
