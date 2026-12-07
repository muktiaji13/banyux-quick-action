// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::config::{AppConfig, QaPaths, RegisteredWorkflowSpec};
use crate::error::QaError;
use crate::fs_safe::{read_regular_file_nofollow, sanitize_text, strip_trailing_slashes_path};
use crate::model::{ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy};
use crate::providers::applications::resolve_executable_in_path;
use mukutistsh::runtime::resolver::candidate_executables;
use mukutistsh::script::parser::parse_script;
use mukutistsh::script::validator::validate_script;
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

struct BuiltinWorkflowDef {
    id: &'static str,
    filename: &'static str,
    title: &'static str,
    description: &'static str,
    keywords: &'static [&'static str],
}

const BUILTIN_WORKFLOWS: [BuiltinWorkflowDef; 4] = [
    BuiltinWorkflowDef {
        id: "wf.os.health-snapshot",
        filename: "system_snapshot.mkti",
        title: "OS Health & Disk Snapshot (.mkti C + Python)",
        description: "Runs precompiled C sysinfo/statvfs probe + Python diagnostic summary",
        keywords: &[
            "health",
            "ram",
            "disk",
            "uptime",
            "mukutistsh",
            "mkti",
            "c",
            "python",
        ],
    },
    BuiltinWorkflowDef {
        id: "wf.os.port-inspector",
        filename: "listening_ports.mkti",
        title: "Inspect Local Listening Ports (.mkti Go + Sh)",
        description: "Scans active TCPv4/TCPv6 listening sockets via precompiled Go + POSIX Shell",
        keywords: &[
            "ports",
            "network",
            "tcp",
            "socket",
            "listen",
            "mukutistsh",
            "go",
        ],
    },
    BuiltinWorkflowDef {
        id: "wf.os.storage-audit",
        filename: "home_storage_brief.mkti",
        title: "Home Storage & Cache Brief (.mkti C++ + SQLite)",
        description: "Scans Downloads, .cache, and Trash via precompiled C++ + SQLite audit log",
        keywords: &[
            "storage",
            "cache",
            "trash",
            "downloads",
            "sqlite",
            "cpp",
            "mukutistsh",
        ],
    },
    BuiltinWorkflowDef {
        id: "wf.os.tuner-status",
        filename: "banyux_ecosystem_bridge.mkti",
        title: "BANYUX Ecosystem & Kernel Policy (.mkti Sh + Rust)",
        description: "Checks Control Center, System Tuner, CPU governor & swappiness via Sh + Rust",
        keywords: &[
            "banyux",
            "tuner",
            "governor",
            "swappiness",
            "rust",
            "mukutistsh",
        ],
    },
];

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn validate_registered_workflow(spec: &RegisteredWorkflowSpec) -> Result<Vec<u8>, QaError> {
    if spec.id.trim().is_empty() || spec.name.trim().is_empty() {
        return Err(QaError::Validation(
            "Registered workflow requires non-empty 'id' and 'name'".to_string(),
        ));
    }
    for a in &spec.args {
        if a.contains('\0') || a.chars().any(char::is_control) {
            return Err(QaError::SafetyViolation(
                "Workflow argument contains NUL or control characters".to_string(),
            ));
        }
    }

    let clean_path = strip_trailing_slashes_path(&spec.script_path)?;
    if clean_path.extension().and_then(|e| e.to_str()) != Some("mkti") {
        return Err(QaError::SafetyViolation(
            "Registered workflow must have a '.mkti' extension".to_string(),
        ));
    }
    let Some(parent) = clean_path.parent() else {
        return Err(QaError::SafetyViolation(
            "Invalid workflow parent directory".to_string(),
        ));
    };
    let Some(fname) = clean_path.file_name().and_then(|n| n.to_str()) else {
        return Err(QaError::SafetyViolation(
            "Invalid workflow filename".to_string(),
        ));
    };

    let Some((bytes, mode)) = read_regular_file_nofollow(parent, fname, 524_288)? else {
        return Err(QaError::NotFound(format!(
            "Workflow script '{}' does not exist",
            sanitize_text(&clean_path.display().to_string())
        )));
    };

    // World-writable scripts are strictly forbidden to prevent local tampering
    if mode & 0o002 != 0 {
        return Err(QaError::SafetyViolation(format!(
            "Refusing world-writable workflow script '{}'",
            sanitize_text(&clean_path.display().to_string())
        )));
    }

    if let Some(expected) = &spec.expected_sha256 {
        let actual = compute_sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err(QaError::SafetyViolation(format!(
                "SHA-256 mismatch for workflow '{}': expected {}, got {actual}",
                sanitize_text(&spec.id),
                sanitize_text(expected)
            )));
        }
    }

    let src = String::from_utf8(bytes.clone())
        .map_err(|_| QaError::Validation("Workflow script must be valid UTF-8".to_string()))?;
    let blocks = parse_script(&src)
        .map_err(|e| QaError::Validation(format!("Invalid .mkti syntax: {e}")))?;
    let _ = validate_script(&blocks)
        .map_err(|e| QaError::Validation(format!("Invalid .mkti structure: {e}")))?;

    Ok(bytes)
}

pub fn discover_approved_workflows(
    paths: &QaPaths,
    cfg: &AppConfig,
    path_env: Option<&OsStr>,
) -> Vec<ActionItem> {
    let mut out = Vec::new();

    // 1. Built-in OS polyglot workflows from read-only package / repo directory
    for def in BUILTIN_WORKFLOWS {
        let wf_path = paths.builtin_workflows_dir.join(def.filename);
        let Ok(Some((bytes, mode))) =
            read_regular_file_nofollow(&paths.builtin_workflows_dir, def.filename, 524_288)
        else {
            continue;
        };
        if mode & 0o002 != 0 {
            continue;
        }
        let expected_sha = compute_sha256_hex(&bytes);
        let Ok(src) = String::from_utf8(bytes) else {
            continue;
        };
        let stem = def.filename.trim_end_matches(".mkti");
        let availability = evaluate_script_runtime_availability(
            &src,
            Some((stem, paths.precompiled_dir.as_deref())),
            path_env,
        );

        out.push(ActionItem {
            id: def.id.to_string(),
            title: def.title.to_string(),
            description: def.description.to_string(),
            category: ActionCategory::Workflow,
            icon_name: Some("applications-engineering".to_string()),
            keywords: def.keywords.iter().map(|s| (*s).to_string()).collect(),
            availability,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::Workflow {
                workflow_id: def.id.to_string(),
                script_path: wf_path,
                args: Vec::new(),
                timeout_secs: 25,
                builtin: true,
                expected_sha256: Some(expected_sha),
            },
        });
    }

    // 2. Explicitly registered user workflows from config.json
    for spec in &cfg.registered_workflows {
        if !spec.enabled {
            continue;
        }
        let availability = match validate_registered_workflow(spec) {
            Ok(bytes) => {
                let src = String::from_utf8_lossy(&bytes);
                evaluate_script_runtime_availability(&src, None, path_env)
            }
            Err(err) => Availability::Unavailable {
                reason: err.to_string(),
            },
        };

        let desc = if spec.description.trim().is_empty() {
            format!(
                "Registered MukutistSh workflow ({})",
                sanitize_text(&spec.script_path.display().to_string())
            )
        } else {
            sanitize_text(&spec.description)
        };

        out.push(ActionItem {
            id: format!("wf.user.{}", sanitize_text(&spec.id)),
            title: sanitize_text(&spec.name),
            description: desc,
            category: ActionCategory::Workflow,
            icon_name: Some("applications-engineering".to_string()),
            keywords: vec![
                "workflow".to_string(),
                "mkti".to_string(),
                "mukutistsh".to_string(),
            ],
            availability,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::Workflow {
                workflow_id: format!("wf.user.{}", sanitize_text(&spec.id)),
                script_path: spec.script_path.clone(),
                args: spec.args.clone(),
                timeout_secs: spec.timeout_secs.clamp(1, 300),
                builtin: false,
                expected_sha256: spec.expected_sha256.clone(),
            },
        });
    }

    out
}

fn evaluate_script_runtime_availability(
    source: &str,
    precompiled_lookup: Option<(&str, Option<&Path>)>,
    path_env: Option<&OsStr>,
) -> Availability {
    let blocks = match parse_script(source) {
        Ok(b) => b,
        Err(e) => {
            return Availability::Unavailable {
                reason: format!("Parse error: {e}"),
            }
        }
    };
    if let Err(e) = validate_script(&blocks) {
        return Availability::Unavailable {
            reason: format!("Validation error: {e}"),
        };
    }

    for blk in &blocks {
        if let Some((stem, Some(pdir))) = precompiled_lookup {
            let pre_bin = pdir.join(format!("{stem}.block{}", blk.index));
            if is_executable_regular(&pre_bin) {
                continue;
            }
        }
        let cands = candidate_executables(blk.language);
        let found = cands
            .iter()
            .any(|cand| resolve_executable_in_path(cand, path_env).is_some());
        if !found {
            let primary = cands.first().copied().unwrap_or("runtime");
            return Availability::Unavailable {
                reason: format!("Missing runtime: {primary}"),
            };
        }
    }

    Availability::Available
}

fn is_executable_regular(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let mode = meta.permissions().mode();
    meta.file_type().is_file() && (mode & 0o111 != 0) && (mode & 0o002 == 0)
}
