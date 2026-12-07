// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::fs_safe::{open_dir_nofollow, sanitize_text, strip_trailing_slashes_path};
use crate::model::{ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const SKIPPED_HEAVY_DIRS: [&str; 9] = [
    "node_modules",
    "target",
    "__pycache__",
    "venv",
    ".venv",
    ".git",
    ".mukti",
    "dist",
    "build",
];

const FORBIDDEN_SYSTEM_ROOTS: [&str; 10] = [
    "/", "/etc", "/proc", "/sys", "/dev", "/run", "/boot", "/root", "/var", "/usr",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSearchConfig {
    pub roots: Vec<PathBuf>,
    pub max_depth: usize,
    pub max_entries: usize,
    pub include_hidden: bool,
}

impl Default for FileSearchConfig {
    fn default() -> Self {
        Self {
            roots: default_user_search_roots(),
            max_depth: 4,
            max_entries: 4_000,
            include_hidden: false,
        }
    }
}

pub fn default_user_search_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    let mut roots = Vec::new();
    for sub in ["Desktop", "Documents", "Downloads", "Projects", "Pictures"] {
        let p = home.join(sub);
        if p.is_dir() {
            roots.push(p);
        }
    }
    roots
}

pub fn is_allowed_search_root(root: &Path) -> bool {
    let Ok(cleaned) = strip_trailing_slashes_path(root) else {
        return false;
    };
    let s = cleaned.to_string_lossy();
    if FORBIDDEN_SYSTEM_ROOTS.contains(&s.as_ref()) {
        return false;
    }
    for sys_prefix in ["/etc/", "/proc/", "/sys/", "/dev/", "/boot/", "/root/"] {
        if s.starts_with(sys_prefix) {
            return false;
        }
    }
    open_dir_nofollow(&cleaned).is_ok()
}

pub fn scan_user_files_and_folders(
    cfg: &FileSearchConfig,
    cancel_flag: Option<&AtomicBool>,
) -> Vec<ActionItem> {
    if cfg.max_entries == 0 || is_cancelled(cancel_flag) {
        return Vec::new();
    }

    let home_prefix = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);

    let mut out = Vec::new();
    let mut seen_paths = BTreeSet::new();

    for root in &cfg.roots {
        if is_cancelled(cancel_flag) || out.len() >= cfg.max_entries {
            break;
        }
        let Ok(clean_root) = strip_trailing_slashes_path(root) else {
            continue;
        };
        if !is_allowed_search_root(&clean_root) {
            continue;
        }

        // Include the top-level search root folder itself so e.g. "Documents" or "Projects" is directly openable
        if seen_paths.insert(clean_root.clone()) {
            if let Some(root_item) = make_folder_item(&clean_root, home_prefix.as_deref()) {
                out.push(root_item);
            }
        }

        walk_dir_nofollow(
            &clean_root,
            1,
            cfg,
            home_prefix.as_deref(),
            cancel_flag,
            &mut seen_paths,
            &mut out,
        );
    }

    out
}

fn walk_dir_nofollow(
    dir: &Path,
    depth: usize,
    cfg: &FileSearchConfig,
    home_prefix: Option<&Path>,
    cancel_flag: Option<&AtomicBool>,
    seen_paths: &mut BTreeSet<PathBuf>,
    out: &mut Vec<ActionItem>,
) {
    if depth > cfg.max_depth || out.len() >= cfg.max_entries || is_cancelled(cancel_flag) {
        return;
    }

    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };

    let mut entries: Vec<fs::DirEntry> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        if out.len() >= cfg.max_entries || is_cancelled(cancel_flag) {
            break;
        }
        let fname_os = entry.file_name();
        let fname = fname_os.to_string_lossy();
        if fname.is_empty() {
            continue;
        }
        if !cfg.include_hidden && fname.starts_with('.') {
            continue;
        }
        if SKIPPED_HEAVY_DIRS.contains(&fname.as_ref()) {
            continue;
        }

        let Ok(ft) = entry.file_type() else {
            continue;
        };
        // Strictly ignore all symlinks (both symlinked dirs and symlinked files)
        if ft.is_symlink() {
            continue;
        }

        let full_path = entry.path();
        if !seen_paths.insert(full_path.clone()) {
            continue;
        }

        if ft.is_dir() {
            if let Some(folder_item) = make_folder_item(&full_path, home_prefix) {
                out.push(folder_item);
            }
            if depth < cfg.max_depth && out.len() < cfg.max_entries {
                walk_dir_nofollow(
                    &full_path,
                    depth + 1,
                    cfg,
                    home_prefix,
                    cancel_flag,
                    seen_paths,
                    out,
                );
            }
        } else if ft.is_file() {
            if let Some(file_item) = make_file_item(&full_path, home_prefix) {
                out.push(file_item);
            }
        }
    }
}

fn make_folder_item(path: &Path, home_prefix: Option<&Path>) -> Option<ActionItem> {
    let name = sanitize_text(&path.file_name()?.to_string_lossy());
    if name.is_empty() {
        return None;
    }
    let display_loc = format_friendly_path(path, home_prefix);
    Some(ActionItem {
        id: format!("dir.{}", display_loc),
        title: name,
        description: format!("Folder · {display_loc}"),
        category: ActionCategory::Folder,
        icon_name: Some("folder".to_string()),
        keywords: vec!["folder".to_string(), "directory".to_string()],
        availability: Availability::Available,
        confirmation: ConfirmationPolicy::None,
        payload: ActionPayload::OpenFolder {
            path: path.to_path_buf(),
        },
    })
}

fn make_file_item(path: &Path, home_prefix: Option<&Path>) -> Option<ActionItem> {
    let name = sanitize_text(&path.file_name()?.to_string_lossy());
    if name.is_empty() {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let kind_label = classify_extension(&ext);
    let display_loc = format_friendly_path(path, home_prefix);
    let mut kws = vec![kind_label.to_ascii_lowercase()];
    if !ext.is_empty() {
        kws.push(ext);
    }

    Some(ActionItem {
        id: format!("file.{}", display_loc),
        title: name,
        description: format!("{kind_label} · {display_loc}"),
        category: ActionCategory::File,
        icon_name: Some("text-x-generic".to_string()),
        keywords: kws,
        availability: Availability::Available,
        confirmation: ConfirmationPolicy::None,
        payload: ActionPayload::OpenFile {
            path: path.to_path_buf(),
        },
    })
}

fn format_friendly_path(path: &Path, home_prefix: Option<&Path>) -> String {
    if let Some(home) = home_prefix {
        if let Ok(rel) = path.strip_prefix(home) {
            if rel.as_os_str().is_empty() {
                return "~".to_string();
            }
            return sanitize_text(&format!("~/{}", rel.display()));
        }
    }
    sanitize_text(&path.display().to_string())
}

fn classify_extension(ext: &str) -> &'static str {
    match ext {
        "pdf" => "PDF Document",
        "md" | "txt" | "rst" => "Text Document",
        "doc" | "docx" | "odt" => "Office Document",
        "xls" | "xlsx" | "ods" | "csv" => "Spreadsheet",
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "gif" => "Image",
        "zip" | "tar" | "gz" | "xz" | "zst" | "deb" => "Archive",
        "rs" | "c" | "cpp" | "h" | "go" | "py" | "sh" | "js" | "ts" | "mkti" | "json" | "toml" => {
            "Source / Config"
        }
        _ => "File",
    }
}

fn is_cancelled(flag: Option<&AtomicBool>) -> bool {
    flag.is_some_and(|f| f.load(Ordering::Relaxed))
}
