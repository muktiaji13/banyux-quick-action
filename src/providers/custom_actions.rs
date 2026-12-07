// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::config::CustomActionSpec;
use crate::error::QaError;
use crate::fs_safe::{sanitize_text, strip_trailing_slashes_path};
use crate::model::{
    ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy, DirectOutcomeKind,
};
use crate::providers::applications::resolve_executable_in_path;
use std::ffi::OsStr;
use std::path::{Component, Path};

const FORBIDDEN_ELEVATION_OR_SHELL_BINS: [&str; 12] = [
    "sudo", "pkexec", "su", "doas", "dzdo", "run0", "sh", "bash", "dash", "zsh", "fish", "csh",
];

pub fn validate_custom_action(
    spec: &CustomActionSpec,
    _path_env: Option<&OsStr>,
) -> Result<(), QaError> {
    if spec.id.trim().is_empty() || spec.name.trim().is_empty() {
        return Err(QaError::Validation(
            "Custom action requires non-empty 'id' and 'name'".to_string(),
        ));
    }
    if spec.executable.trim().is_empty()
        || spec.executable.contains('\0')
        || spec.executable.chars().any(char::is_control)
    {
        return Err(QaError::SafetyViolation(
            "Custom action executable is empty or contains control characters".to_string(),
        ));
    }

    let exec_path = Path::new(&spec.executable);
    for comp in exec_path.components() {
        if matches!(comp, Component::ParentDir | Component::CurDir) {
            return Err(QaError::SafetyViolation(
                "Relative '.' or '..' segment rejected in custom action executable".to_string(),
            ));
        }
    }

    let base_name = exec_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&spec.executable)
        .to_ascii_lowercase();
    if FORBIDDEN_ELEVATION_OR_SHELL_BINS.contains(&base_name.as_str()) {
        return Err(QaError::SafetyViolation(format!(
            "Elevation or raw shell interpreter '{base_name}' is disallowed in custom actions"
        )));
    }

    for arg in &spec.args {
        if arg.contains('\0') || arg.chars().any(char::is_control) {
            return Err(QaError::SafetyViolation(
                "Custom action argument contains NUL or control characters".to_string(),
            ));
        }
    }

    if let Some(wd) = &spec.working_dir {
        let _ = strip_trailing_slashes_path(wd)?;
    }

    Ok(())
}

pub fn build_custom_actions(
    specs: &[CustomActionSpec],
    path_env: Option<&OsStr>,
) -> Vec<ActionItem> {
    let mut out = Vec::new();
    for spec in specs {
        if !spec.enabled {
            continue;
        }
        if validate_custom_action(spec, path_env).is_err() {
            continue;
        }
        let resolved = resolve_executable_in_path(&spec.executable, path_env);
        let (availability, prog) = match resolved {
            Some(p) => (Availability::Available, p.to_string_lossy().into_owned()),
            None => (
                Availability::Unavailable {
                    reason: format!("Executable '{}' not found", sanitize_text(&spec.executable)),
                },
                sanitize_text(&spec.executable),
            ),
        };

        let mut kws: Vec<String> = spec.keywords.iter().map(|k| sanitize_text(k)).collect();
        if let Some(hint) = &spec.shortcut_hint {
            let h = sanitize_text(hint);
            if !h.is_empty() {
                kws.push(h);
            }
        }

        let desc = if spec.description.trim().is_empty() {
            format!("Custom action ({})", sanitize_text(&spec.executable))
        } else {
            sanitize_text(&spec.description)
        };

        out.push(ActionItem {
            id: format!("custom.{}", sanitize_text(&spec.id)),
            title: sanitize_text(&spec.name),
            description: desc,
            category: ActionCategory::Custom,
            icon_name: Some("system-run".to_string()),
            keywords: kws,
            availability,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::DirectCommand {
                program: prog,
                args: spec.args.clone(),
                working_dir: spec.working_dir.clone(),
                outcome_kind: DirectOutcomeKind::LaunchedDetached,
            },
        });
    }
    out
}
