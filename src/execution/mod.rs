// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

pub mod desktop_exec;

use crate::error::QaError;
use crate::fs_safe::sanitize_text;
use crate::model::{
    ActionItem, ActionPayload, Availability, ConfirmationPolicy, DirectOutcomeKind,
    ExecutionOutcome,
};
use gtk4::gio::prelude::FileExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct Dispatcher;

impl Dispatcher {
    pub fn execute_item(
        item: &ActionItem,
        confirmed: bool,
        dry_run: bool,
    ) -> Result<ExecutionOutcome, QaError> {
        if let Availability::Unavailable { reason } = &item.availability {
            return Err(QaError::Unsupported(reason.clone()));
        }
        if let ConfirmationPolicy::Required { warning } = &item.confirmation {
            if !confirmed {
                return Err(QaError::ConfirmationRequired(warning.clone()));
            }
        }

        match &item.payload {
            ActionPayload::DesktopApp {
                program,
                args,
                working_dir,
                ..
            } => {
                validate_argv(program, args)?;
                if !dry_run {
                    spawn_detached_process(program, args, working_dir.as_deref())?;
                }
                Ok(ExecutionOutcome::Launched {
                    summary: format!("Launched '{}'", item.title),
                })
            }
            ActionPayload::OpenFile { path } | ActionPayload::OpenFolder { path } => {
                if !path.is_absolute() || path.as_os_str().is_empty() {
                    return Err(QaError::SafetyViolation(
                        "Target path must be absolute".to_string(),
                    ));
                }
                if !dry_run {
                    open_path_with_default_handler(path)?;
                }
                Ok(ExecutionOutcome::Launched {
                    summary: format!("Opened '{}'", sanitize_text(&path.display().to_string())),
                })
            }
            ActionPayload::DirectCommand {
                program,
                args,
                working_dir,
                outcome_kind,
            } => {
                validate_argv(program, args)?;
                match outcome_kind {
                    DirectOutcomeKind::LaunchedDetached => {
                        if !dry_run {
                            spawn_detached_process(program, args, working_dir.as_deref())?;
                        }
                        Ok(ExecutionOutcome::Launched {
                            summary: format!("Launched '{}'", item.title),
                        })
                    }
                    DirectOutcomeKind::OpenedSettingsPage => {
                        if !dry_run {
                            spawn_detached_process(program, args, working_dir.as_deref())?;
                        }
                        Ok(ExecutionOutcome::OpenedSettingsPage {
                            summary: format!("Opened settings page for '{}'", item.title),
                        })
                    }
                    DirectOutcomeKind::AppliedDirectly => {
                        if !dry_run {
                            run_checked_short_command(program, args, working_dir.as_deref())?;
                        }
                        Ok(ExecutionOutcome::AppliedDirectly {
                            summary: format!("Applied '{}'", item.title),
                        })
                    }
                }
            }
            ActionPayload::Workflow { workflow_id, .. } => {
                if dry_run {
                    return Ok(ExecutionOutcome::CompletedWithOutput {
                        summary: format!("Validated workflow '{workflow_id}'"),
                        output: String::new(),
                    });
                }
                Err(QaError::Validation(
                    "Workflow actions execute asynchronously via WorkflowHandle".to_string(),
                ))
            }
            ActionPayload::MockNoop { summary } => Ok(ExecutionOutcome::Launched {
                summary: summary.clone(),
            }),
        }
    }
}

pub fn validate_argv(program: &str, args: &[String]) -> Result<(), QaError> {
    if program.trim().is_empty() || program.contains('\0') {
        return Err(QaError::SafetyViolation(
            "Empty or NUL-containing executable rejected".to_string(),
        ));
    }
    for a in args {
        if a.contains('\0') {
            return Err(QaError::SafetyViolation(
                "Argument contains forbidden NUL byte".to_string(),
            ));
        }
    }
    Ok(())
}

fn spawn_detached_process(
    program: &str,
    args: &[String],
    working_dir: Option<&Path>,
) -> Result<(), QaError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(wd) = working_dir {
        if wd.is_dir() {
            cmd.current_dir(wd);
        }
    }
    cmd.spawn()
        .map_err(|e| QaError::ExecutionFailed(format!("Failed starting '{program}': {e}")))?;
    Ok(())
}

fn run_checked_short_command(
    program: &str,
    args: &[String],
    working_dir: Option<&Path>,
) -> Result<(), QaError> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null());
    if let Some(wd) = working_dir {
        if wd.is_dir() {
            cmd.current_dir(wd);
        }
    }
    let out = cmd
        .output()
        .map_err(|e| QaError::ExecutionFailed(format!("Failed running '{program}': {e}")))?;
    if !out.status.success() {
        let stderr = sanitize_text(&String::from_utf8_lossy(&out.stderr));
        return Err(QaError::ExecutionFailed(if stderr.is_empty() {
            format!("'{program}' exited with status {}", out.status)
        } else {
            stderr
        }));
    }
    Ok(())
}

fn open_path_with_default_handler(path: &Path) -> Result<(), QaError> {
    if !path.exists() {
        return Err(QaError::NotFound(format!(
            "Path does not exist: '{}'",
            sanitize_text(&path.display().to_string())
        )));
    }
    let file = gtk4::gio::File::for_path(path);
    let uri = file.uri();
    if gtk4::gio::AppInfo::launch_default_for_uri(uri.as_str(), gtk4::gio::AppLaunchContext::NONE)
        .is_ok()
    {
        return Ok(());
    }
    // Fallback to xdg-open argv (never via shell)
    spawn_detached_process("xdg-open", &[path.to_string_lossy().into_owned()], None)
}
