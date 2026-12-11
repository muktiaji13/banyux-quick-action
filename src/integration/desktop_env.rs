// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::providers::applications::PathExecutableIndex;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopEnvironment {
    BanyuxGnome,
    Gnome,
    Kde,
    Xfce,
    Sway,
    Hyprland,
    Other,
}

impl DesktopEnvironment {
    pub fn label(self) -> &'static str {
        match self {
            Self::BanyuxGnome => "BANYUX (GNOME)",
            Self::Gnome => "GNOME",
            Self::Kde => "KDE Plasma",
            Self::Xfce => "XFCE",
            Self::Sway => "Sway",
            Self::Hyprland => "Hyprland",
            Self::Other => "Generic Linux Desktop",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionProtocol {
    Wayland,
    X11,
    Unknown,
}

impl SessionProtocol {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wayland => "wayland",
            Self::X11 => "x11",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionProbe {
    pub desktop: DesktopEnvironment,
    pub protocol: SessionProtocol,
    pub loginctl: Option<PathBuf>,
    pub systemctl: Option<PathBuf>,
    pub xdg_open: Option<PathBuf>,
    pub gsettings: Option<PathBuf>,
    pub powerprofilesctl: Option<PathBuf>,
    pub banyux_control_center: Option<PathBuf>,
    pub banyux_tuner: Option<PathBuf>,
    pub gnome_control_center: Option<PathBuf>,
    pub kde_systemsettings: Option<PathBuf>,
    pub xfce_settings_manager: Option<PathBuf>,
    pub terminal_bin: Option<PathBuf>,
    pub file_manager_bin: Option<PathBuf>,
}

pub fn probe_live_session() -> SessionProbe {
    let path_os = std::env::var_os("PATH");
    let path_index = PathExecutableIndex::build(path_os.as_deref());
    probe_live_session_with_index(&path_index)
}

pub fn probe_live_session_with_index(path_index: &PathExecutableIndex) -> SessionProbe {
    let mut env_map = BTreeMap::new();
    for key in [
        "XDG_CURRENT_DESKTOP",
        "DESKTOP_SESSION",
        "XDG_SESSION_TYPE",
        "WAYLAND_DISPLAY",
        "DISPLAY",
    ] {
        if let Ok(val) = std::env::var(key) {
            env_map.insert(key.to_string(), val);
        }
    }
    probe_session_tools_with_index(path_index, &env_map)
}

pub fn probe_session_tools(
    path_env: Option<&OsStr>,
    env_map: &BTreeMap<String, String>,
) -> SessionProbe {
    let path_index = PathExecutableIndex::build(path_env);
    probe_session_tools_with_index(&path_index, env_map)
}

pub fn probe_session_tools_with_index(
    path_index: &PathExecutableIndex,
    env_map: &BTreeMap<String, String>,
) -> SessionProbe {
    let desk_raw = env_map
        .get("XDG_CURRENT_DESKTOP")
        .or_else(|| env_map.get("DESKTOP_SESSION"))
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_default();

    let desktop = if desk_raw.contains("BANYUX") && desk_raw.contains("GNOME") {
        DesktopEnvironment::BanyuxGnome
    } else if desk_raw.contains("GNOME") || desk_raw.contains("UBUNTU") {
        DesktopEnvironment::Gnome
    } else if desk_raw.contains("KDE") || desk_raw.contains("PLASMA") {
        DesktopEnvironment::Kde
    } else if desk_raw.contains("XFCE") {
        DesktopEnvironment::Xfce
    } else if desk_raw.contains("SWAY") {
        DesktopEnvironment::Sway
    } else if desk_raw.contains("HYPRLAND") {
        DesktopEnvironment::Hyprland
    } else {
        DesktopEnvironment::Other
    };

    let sess_type = env_map
        .get("XDG_SESSION_TYPE")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let protocol = if sess_type == "wayland"
        || env_map
            .get("WAYLAND_DISPLAY")
            .is_some_and(|v| !v.is_empty())
    {
        SessionProtocol::Wayland
    } else if sess_type == "x11" || env_map.get("DISPLAY").is_some_and(|v| !v.is_empty()) {
        SessionProtocol::X11
    } else {
        SessionProtocol::Unknown
    };

    let find = |bin: &str| path_index.resolve(bin);

    let terminal_bin = [
        "ptyxis",
        "kgx",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "kitty",
        "alacritty",
        "foot",
        "wezterm",
        "xterm",
    ]
    .into_iter()
    .find_map(find);

    let file_manager_bin = ["nautilus", "dolphin", "thunar", "nemo", "pcmanfm"]
        .into_iter()
        .find_map(find);

    SessionProbe {
        desktop,
        protocol,
        loginctl: find("loginctl"),
        systemctl: find("systemctl"),
        xdg_open: find("xdg-open"),
        gsettings: find("gsettings"),
        powerprofilesctl: find("powerprofilesctl"),
        banyux_control_center: find("banyux-control-center"),
        banyux_tuner: find("banyux-tuner"),
        gnome_control_center: find("gnome-control-center"),
        kde_systemsettings: find("systemsettings"),
        xfce_settings_manager: find("xfce4-settings-manager"),
        terminal_bin,
        file_manager_bin,
    }
}
