// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::execution::desktop_exec::parse_desktop_exec;
use crate::fs_safe::sanitize_text;
use crate::model::{ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct PathExecutableIndex {
    first: HashMap<String, PathBuf>,
    overflow: HashMap<String, Vec<PathBuf>>,
}

impl PathExecutableIndex {
    pub fn build(path_env: Option<&OsStr>) -> Self {
        let mut idx = Self::default();
        let effective_path = path_env
            .map(OsStrExt::as_bytes)
            .map(|b| OsStr::from_bytes(b).to_os_string())
            .or_else(|| std::env::var_os("PATH"));
        let Some(path_os) = effective_path else {
            return idx;
        };
        for dir in std::env::split_paths(&path_os) {
            let Ok(rd) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.is_empty() {
                    continue;
                }
                let p = entry.path();
                if let std::collections::hash_map::Entry::Vacant(v) = idx.first.entry(name.clone())
                {
                    v.insert(p);
                } else {
                    idx.overflow.entry(name).or_default().push(p);
                }
            }
        }
        idx
    }

    pub fn resolve(&self, program: &str) -> Option<PathBuf> {
        if program.is_empty() || program.contains('\0') {
            return None;
        }
        let p = Path::new(program);
        if p.components().count() > 1 || p.is_absolute() {
            return is_executable_file(p).then(|| p.to_path_buf());
        }
        if let Some(cand) = self.first.get(program) {
            if is_executable_file(cand) {
                return Some(cand.clone());
            }
        }
        if let Some(more) = self.overflow.get(program) {
            for cand in more {
                if is_executable_file(cand) {
                    return Some(cand.clone());
                }
            }
        }
        None
    }
}

pub fn default_xdg_application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = BTreeSet::new();

    let mut push_unique = |p: PathBuf| {
        if seen.insert(p.clone()) {
            dirs.push(p);
        }
    };

    if let Some(xdg_data_home) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        push_unique(PathBuf::from(xdg_data_home).join("applications"));
    } else if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        push_unique(PathBuf::from(home).join(".local/share/applications"));
    }

    if let Some(xdg_data_dirs) = std::env::var_os("XDG_DATA_DIRS").filter(|v| !v.is_empty()) {
        for part in std::env::split_paths(&xdg_data_dirs) {
            if !part.as_os_str().is_empty() {
                push_unique(part.join("applications"));
            }
        }
    } else {
        push_unique(PathBuf::from("/usr/local/share/applications"));
        push_unique(PathBuf::from("/usr/share/applications"));
    }

    push_unique(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    push_unique(PathBuf::from("/var/lib/snapd/desktop/applications"));
    dirs
}

pub fn discover_applications(
    xdg_dirs: &[PathBuf],
    current_desktop: Option<&str>,
    path_env: Option<&OsStr>,
) -> Vec<ActionItem> {
    let path_index = PathExecutableIndex::build(path_env);
    discover_applications_with_index(xdg_dirs, current_desktop, &path_index)
}

pub fn discover_applications_with_index(
    xdg_dirs: &[PathBuf],
    current_desktop: Option<&str>,
    path_index: &PathExecutableIndex,
) -> Vec<ActionItem> {
    let desktop_tokens: Vec<String> = current_desktop
        .unwrap_or_default()
        .split(':')
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut seen_desktop_ids: BTreeSet<String> = BTreeSet::new();
    let mut items = Vec::new();

    for root in xdg_dirs {
        if !root.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_desktop_files_bounded(root, root, 0, &mut files);
        files.sort_by(|a, b| a.0.cmp(&b.0));

        for (desktop_id, path) in files {
            // Record Desktop File ID immediately so user Hidden/NoDisplay overrides shadow lower-priority dirs!
            if !seen_desktop_ids.insert(desktop_id.clone()) {
                continue;
            }
            if let Some(item) =
                parse_desktop_entry(&desktop_id, &path, &desktop_tokens, path_index)
            {
                items.push(item);
            }
        }
    }

    items.sort_by(|a, b| a.title.cmp(&b.title).then_with(|| a.id.cmp(&b.id)));
    items
}

fn collect_desktop_files_bounded(
    base: &Path,
    cur: &Path,
    depth: usize,
    out: &mut Vec<(String, PathBuf)>,
) {
    if depth > 3 || out.len() >= 2_000 {
        return;
    }
    let Ok(rd) = fs::read_dir(cur) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() && !ft.is_symlink() {
            collect_desktop_files_bounded(base, &p, depth + 1, out);
        } else if (ft.is_file() || ft.is_symlink())
            && p.extension().and_then(|e| e.to_str()) == Some("desktop")
            && p.is_file()
        {
            if let Ok(rel) = p.strip_prefix(base) {
                let id = rel.to_string_lossy().replace('/', "-");
                out.push((id, p));
            }
        }
    }
}

fn parse_desktop_entry(
    desktop_id: &str,
    path: &Path,
    desktop_tokens: &[String],
    path_index: &PathExecutableIndex,
) -> Option<ActionItem> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() > 262_144 {
        return None;
    }
    let raw = String::from_utf8_lossy(&bytes);

    let mut in_main_group = false;
    let mut saw_main_group = false;
    let mut fields: BTreeMap<String, String> = BTreeMap::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if trimmed == "[Desktop Entry]" {
                in_main_group = true;
                saw_main_group = true;
            } else {
                in_main_group = false;
            }
            continue;
        }
        if !in_main_group {
            continue;
        }
        let Some((k_raw, v_raw)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k_raw.trim();
        // Keep unlocalized keys as authoritative baseline (skip localized [xx] variants unless base missing)
        if key.contains('[') {
            continue;
        }
        fields.insert(key.to_string(), v_raw.trim().to_string());
    }

    if !saw_main_group {
        return None;
    }
    if fields.get("Type").map(String::as_str) != Some("Application") {
        return None;
    }
    if is_true(fields.get("Hidden")) || is_true(fields.get("NoDisplay")) {
        return None;
    }

    if !desktop_tokens.is_empty() {
        if let Some(only_show) = fields.get("OnlyShowIn") {
            let allowed: Vec<String> = only_show
                .split(';')
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| !s.is_empty())
                .collect();
            if !allowed.is_empty() && !desktop_tokens.iter().any(|d| allowed.contains(d)) {
                return None;
            }
        }
        if let Some(not_show) = fields.get("NotShowIn") {
            let blocked: Vec<String> = not_show
                .split(';')
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| !s.is_empty())
                .collect();
            if desktop_tokens.iter().any(|d| blocked.contains(d)) {
                return None;
            }
        }
    }

    if let Some(try_exec) = fields.get("TryExec").filter(|s| !s.is_empty()) {
        path_index.resolve(try_exec)?;
    }

    let name = sanitize_text(fields.get("Name")?);
    if name.is_empty() {
        return None;
    }
    // Skip Quick Action itself to avoid self-recursion in app list
    if desktop_id == "org.banyux.QuickAction.desktop" {
        return None;
    }

    let exec_raw = fields.get("Exec")?;
    let icon = fields
        .get("Icon")
        .map(|s| sanitize_text(s))
        .filter(|s| !s.is_empty());

    let (program, args) = parse_desktop_exec(exec_raw, &name, icon.as_deref(), path).ok()?;
    path_index.resolve(&program)?;

    let comment = fields
        .get("Comment")
        .or_else(|| fields.get("GenericName"))
        .map(|s| sanitize_text(s))
        .unwrap_or_default();

    let mut keywords: Vec<String> = Vec::new();
    if let Some(prog_base) = Path::new(&program).file_name().and_then(|n| n.to_str()) {
        keywords.push(sanitize_text(prog_base));
    }
    if let Some(generic) = fields.get("GenericName") {
        let g = sanitize_text(generic);
        if !g.is_empty() {
            keywords.push(g);
        }
    }
    if let Some(kw_raw) = fields.get("Keywords") {
        for kw in kw_raw.split(';') {
            let cleaned = sanitize_text(kw);
            if !cleaned.is_empty() {
                keywords.push(cleaned);
            }
        }
    }
    if let Some(cats_raw) = fields.get("Categories") {
        for cat in cats_raw.split(';') {
            let cleaned = sanitize_text(cat);
            if cleaned.is_empty() {
                continue;
            }
            let lc = cleaned.to_ascii_lowercase();
            match lc.as_str() {
                "webbrowser" => {
                    for alias in ["browser", "web browser", "internet"] {
                        keywords.push(alias.to_string());
                    }
                }
                "filemanager" => {
                    for alias in ["file manager", "files", "folders"] {
                        keywords.push(alias.to_string());
                    }
                }
                "terminalemulator" => {
                    for alias in ["terminal", "shell", "console"] {
                        keywords.push(alias.to_string());
                    }
                }
                "texteditor" => {
                    keywords.push("editor".to_string());
                }
                "audiovideo" => {
                    for alias in ["media", "audio", "video"] {
                        keywords.push(alias.to_string());
                    }
                }
                _ => {}
            }
            keywords.push(lc);
        }
    }

    let working_dir = fields
        .get("Path")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let terminal = is_true(fields.get("Terminal"));

    Some(ActionItem {
        id: format!("app.{desktop_id}"),
        title: name,
        description: if comment.is_empty() {
            format!("Desktop application ({program})")
        } else {
            comment
        },
        category: ActionCategory::Application,
        icon_name: icon,
        keywords,
        availability: Availability::Available,
        confirmation: ConfirmationPolicy::None,
        payload: ActionPayload::DesktopApp {
            desktop_id: desktop_id.to_string(),
            program,
            args,
            working_dir,
            terminal,
        },
    })
}

fn is_true(val: Option<&String>) -> bool {
    val.is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

pub fn resolve_executable_in_path(program: &str, path_env: Option<&OsStr>) -> Option<PathBuf> {
    if program.is_empty() || program.contains('\0') {
        return None;
    }
    let p = Path::new(program);
    if p.components().count() > 1 || p.is_absolute() {
        return is_executable_file(p).then(|| p.to_path_buf());
    }
    let effective_path = path_env
        .map(std::os::unix::ffi::OsStrExt::as_bytes)
        .map(|b| OsStr::from_bytes(b).to_os_string())
        .or_else(|| std::env::var_os("PATH"))?;
    for dir in std::env::split_paths(&effective_path) {
        let cand = dir.join(program);
        if is_executable_file(&cand) {
            return Some(cand);
        }
    }
    None
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
}
