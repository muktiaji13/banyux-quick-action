// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use crate::fs_safe::{read_regular_file_nofollow, sanitize_text, write_regular_file_atomic};
use crate::model::ActionCategory;
use crate::providers::files::FileSearchConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const CONFIG_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone)]
pub struct QaPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub builtin_workflows_dir: PathBuf,
    pub precompiled_dir: Option<PathBuf>,
}

impl QaPaths {
    pub fn live_default() -> Self {
        let home = resolve_user_home().unwrap_or_else(|| PathBuf::from("/tmp"));

        let config_dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"))
            .join("banyux/quick-action");

        let data_dir = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"))
            .join("banyux/quick-action");

        let cache_dir = std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".cache"))
            .join("banyux/quick-action");

        let builtin_workflows_dir = [
            PathBuf::from("/usr/share/banyux-quick-action/workflows"),
            home.join(".local/share/banyux-quick-action/workflows"),
            resolve_repo_workflows_fallback(),
        ]
        .into_iter()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("/usr/share/banyux-quick-action/workflows"));

        let precompiled_dir = [
            PathBuf::from("/usr/lib/banyux-quick-action/precompiled"),
            home.join(".local/lib/banyux-quick-action/precompiled"),
            resolve_repo_workflows_fallback().join("precompiled"),
        ]
        .into_iter()
        .find(|p| p.is_dir());

        Self {
            config_dir,
            data_dir,
            cache_dir,
            builtin_workflows_dir,
            precompiled_dir,
        }
    }

    pub fn from_test_root(root: &Path) -> Self {
        Self {
            config_dir: root.join("config/banyux/quick-action"),
            data_dir: root.join("data/banyux/quick-action"),
            cache_dir: root.join("cache/banyux/quick-action"),
            builtin_workflows_dir: root.join("share/banyux-quick-action/workflows"),
            precompiled_dir: Some(root.join("lib/banyux-quick-action/precompiled")),
        }
    }
}

fn resolve_repo_workflows_fallback() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().take(4) {
            let cand = anc.join("resources/workflows");
            if cand.is_dir() {
                return cand;
            }
        }
    }
    PathBuf::from("/usr/share/banyux-quick-action/workflows")
}

fn resolve_user_home() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(h);
        if p.is_absolute() {
            return Some(p);
        }
    }
    // SAFETY: Query passwd entry via thread-safe `getpwuid_r`.
    unsafe {
        let uid = libc::getuid();
        let mut pwd = std::mem::MaybeUninit::<libc::passwd>::zeroed();
        let mut buf = vec![0u8; 4096];
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let rc = libc::getpwuid_r(
            uid,
            pwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        );
        if rc == 0 && !result.is_null() {
            let pwd = pwd.assume_init();
            if !pwd.pw_dir.is_null() {
                let cstr = std::ffi::CStr::from_ptr(pwd.pw_dir);
                if let Ok(s) = cstr.to_str() {
                    let p = PathBuf::from(s);
                    if p.is_absolute() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomActionSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub shortcut_hint: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredWorkflowSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub script_path: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub expected_sha256: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

fn default_timeout_secs() -> u64 {
    30
}

fn default_shortcut_accel() -> String {
    "<Alt>space".to_string()
}

fn default_enabled_categories() -> Vec<ActionCategory> {
    ActionCategory::ALL.to_vec()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default = "default_shortcut_accel")]
    pub shortcut_accelerator: String,
    #[serde(default = "default_enabled_categories")]
    pub enabled_categories: Vec<ActionCategory>,
    #[serde(default)]
    pub file_search: FileSearchConfig,
    #[serde(default)]
    pub favorites: BTreeSet<String>,
    #[serde(default)]
    pub custom_actions: Vec<CustomActionSpec>,
    #[serde(default)]
    pub registered_workflows: Vec<RegisteredWorkflowSpec>,
}

fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            theme: ThemePreference::Dark,
            shortcut_accelerator: default_shortcut_accel(),
            enabled_categories: default_enabled_categories(),
            file_search: FileSearchConfig::default(),
            favorites: BTreeSet::new(),
            custom_actions: Vec::new(),
            registered_workflows: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn normalized(mut self) -> Self {
        self.schema_version = CONFIG_SCHEMA_VERSION;
        self.shortcut_accelerator = sanitize_text(&self.shortcut_accelerator);
        if self.shortcut_accelerator.is_empty() {
            self.shortcut_accelerator = default_shortcut_accel();
        }
        self.file_search.max_depth = self.file_search.max_depth.clamp(1, 8);
        self.file_search.max_entries = self.file_search.max_entries.clamp(50, 20_000);
        if self.enabled_categories.is_empty() {
            self.enabled_categories = default_enabled_categories();
        }
        self
    }
}

pub fn load_config(paths: &QaPaths) -> Result<AppConfig, QaError> {
    let Some((bytes, _)) = read_regular_file_nofollow(&paths.config_dir, "config.json", 524_288)?
    else {
        return Ok(AppConfig::default());
    };

    match serde_json::from_slice::<AppConfig>(&bytes) {
        Ok(cfg) => Ok(cfg.normalized()),
        Err(_) => {
            // Preserve corrupt user file for inspection and recover clean defaults
            let _ = write_regular_file_atomic(
                &paths.config_dir,
                "config.json.corrupt",
                &bytes,
                0o600,
                0o700,
            );
            Ok(AppConfig::default())
        }
    }
}

pub fn save_config(paths: &QaPaths, cfg: &AppConfig) -> Result<(), QaError> {
    let clean = cfg.clone().normalized();
    let mut payload = serde_json::to_vec_pretty(&clean)
        .map_err(|e| QaError::Validation(format!("Failed serializing config.json: {e}")))?;
    payload.push(b'\n');
    write_regular_file_atomic(&paths.config_dir, "config.json", &payload, 0o600, 0o700)
}
