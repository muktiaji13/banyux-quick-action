// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use crate::fs_safe::{
    open_dir_nofollow, read_regular_file_nofollow, sanitize_text, strip_trailing_slashes_path,
};
use crate::providers::workflows::compute_sha256_hex;
use mukutistsh::languages::{build_or_get_compiled_binary, PreparedEnv};
use mukutistsh::runtime::executor::{execute_script, ExecutionOptions};
use mukutistsh::runtime::ipc::IpcContext;
use mukutistsh::runtime::resolver::resolve_runtime;
use mukutistsh::script::block::Language;
use mukutistsh::script::parser::parse_script;
use mukutistsh::script::validator::validate_script;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn ensure_owned_runtime_dir(dir: &Path, expected_uid: u32) -> Result<PathBuf, QaError> {
    match fs::symlink_metadata(dir) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(QaError::SafetyViolation(format!(
                    "Refusing unsafe runtime directory (symlink or non-dir): {}",
                    sanitize_text(&dir.display().to_string())
                )));
            }
            if meta.uid() != expected_uid {
                return Err(QaError::SafetyViolation(format!(
                    "Refusing runtime directory owned by uid {} (expected {})",
                    meta.uid(),
                    expected_uid
                )));
            }
            if (meta.permissions().mode() & 0o777) != 0o700 {
                fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
                    .map_err(|e| QaError::Io(format!("Failed securing runtime dir: {e}")))?;
            }
            Ok(dir.to_path_buf())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(parent) = dir.parent() {
                if !parent.as_os_str().is_empty() && !parent.exists() {
                    fs::DirBuilder::new()
                        .mode(0o700)
                        .recursive(true)
                        .create(parent)
                        .map_err(|err| {
                            QaError::Io(format!("Failed creating runtime parent dir: {err}"))
                        })?;
                }
            }
            match fs::DirBuilder::new().mode(0o700).create(dir) {
                Ok(()) => {}
                Err(ce) if ce.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(ce) => {
                    return Err(QaError::Io(format!("Failed creating runtime dir: {ce}")));
                }
            }
            let meta = fs::symlink_metadata(dir)
                .map_err(|err| QaError::Io(format!("Failed inspecting runtime dir: {err}")))?;
            if meta.file_type().is_symlink() || !meta.is_dir() || meta.uid() != expected_uid {
                return Err(QaError::SafetyViolation(
                    "Runtime directory failed ownership verification".to_string(),
                ));
            }
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
                .map_err(|err| QaError::Io(format!("Failed setting 0700 on runtime dir: {err}")))?;
            Ok(dir.to_path_buf())
        }
        Err(e) => Err(QaError::Io(format!("Failed inspecting runtime dir: {e}"))),
    }
}

pub fn execute_workflow_direct(
    workflow_id: &str,
    script_path: &Path,
    precompiled_dir: Option<&Path>,
    data_dir: &Path,
    args: &[String],
    timeout_secs: u64,
) -> Result<String, QaError> {
    execute_workflow_direct_verified(
        workflow_id,
        script_path,
        precompiled_dir,
        None,
        data_dir,
        args,
        timeout_secs,
    )
}

pub fn execute_workflow_direct_verified(
    workflow_id: &str,
    script_path: &Path,
    precompiled_dir: Option<&Path>,
    expected_sha256: Option<&str>,
    data_dir: &Path,
    args: &[String],
    timeout_secs: u64,
) -> Result<String, QaError> {
    let clean_path = strip_trailing_slashes_path(script_path)?;
    let Some(parent) = clean_path.parent() else {
        return Err(QaError::SafetyViolation(
            "Invalid workflow script parent".to_string(),
        ));
    };
    let Some(fname) = clean_path.file_name().and_then(|n| n.to_str()) else {
        return Err(QaError::SafetyViolation(
            "Invalid workflow filename".to_string(),
        ));
    };

    let Some((bytes, mode)) = read_regular_file_nofollow(parent, fname, 524_288)? else {
        return Err(QaError::NotFound(format!(
            "Workflow '{}' not found",
            sanitize_text(&clean_path.display().to_string())
        )));
    };
    if mode & 0o002 != 0 {
        return Err(QaError::SafetyViolation(
            "Refusing to execute world-writable .mkti script".to_string(),
        ));
    }

    if let Some(exp_sha) = expected_sha256.filter(|s| !s.trim().is_empty()) {
        let actual_sha = compute_sha256_hex(&bytes);
        if !actual_sha.eq_ignore_ascii_case(exp_sha.trim()) {
            return Err(QaError::SafetyViolation(format!(
                "Execution-time SHA-256 mismatch for '{workflow_id}'"
            )));
        }
    }

    let source = String::from_utf8(bytes)
        .map_err(|_| QaError::Validation("Workflow script is not valid UTF-8".to_string()))?;
    let blocks = parse_script(&source)
        .map_err(|e| QaError::Validation(format!("Failed parsing .mkti workflow: {e}")))?;
    let _ = validate_script(&blocks)
        .map_err(|e| QaError::Validation(format!("Failed validating .mkti workflow: {e}")))?;

    let euid = unsafe { libc::geteuid() };
    let effective_data_dir: PathBuf = if ensure_owned_runtime_dir(data_dir, euid).is_ok() {
        data_dir.to_path_buf()
    } else {
        let fallback = std::env::temp_dir().join(format!("banyux-qa-runtime-{euid}"));
        ensure_owned_runtime_dir(&fallback, euid)?
    };
    let cache_dir = ensure_owned_runtime_dir(&effective_data_dir.join("mukti_cache"), euid)?;
    let sqlite_db = effective_data_dir.join("workflow_audit.db");

    let mut precompiled_binaries: HashMap<usize, PathBuf> = HashMap::new();
    let stem = fname.trim_end_matches(".mkti");
    if let Some(pdir) = precompiled_dir {
        if open_dir_nofollow(pdir).is_ok() {
            for blk in &blocks {
                let cand = pdir.join(format!("{stem}.block{}", blk.index));
                if let Ok(meta) = fs::symlink_metadata(&cand) {
                    let m = meta.permissions().mode();
                    if meta.file_type().is_file() && (m & 0o111 != 0) && (m & 0o002 == 0) {
                        precompiled_binaries.insert(blk.index, cand);
                    }
                }
            }
        }
    }

    let opts = ExecutionOptions {
        timeout_secs: Some(timeout_secs.clamp(1, 300)),
        max_output_bytes: 1_048_576,
        args: args.to_vec(),
        stop_on_error: true,
        quiet: true,
        working_dir: effective_data_dir.is_dir().then_some(effective_data_dir),
        cache_dir: cache_dir.is_dir().then_some(cache_dir),
        parallel: false,
        max_jobs: None,
        extra_env: vec![(
            "MUKTI_SQLITE_DB".to_string(),
            sqlite_db.to_string_lossy().into_owned(),
        )],
        precompiled_binaries,
        stream_live: false,
    };

    let summary = execute_script(&clean_path, &blocks, &opts)
        .map_err(|e| QaError::ExecutionFailed(format!("MukutistSh execution failed: {e}")))?;

    if summary.had_failures {
        let err_detail = summary
            .results
            .iter()
            .find_map(|r| {
                r.error
                    .clone()
                    .or_else(|| (!r.stderr.trim().is_empty()).then(|| r.stderr.trim().to_string()))
            })
            .unwrap_or_else(|| "Workflow block exited with non-zero status".to_string());
        return Err(QaError::ExecutionFailed(err_detail));
    }

    let mut rendered_lines: Vec<String> = Vec::new();
    for res in &summary.results {
        let trimmed = res.stdout.trim();
        if !trimmed.is_empty() {
            rendered_lines.push(trimmed.to_string());
        }
    }
    if rendered_lines.is_empty() {
        if let Some(val) = &summary.final_output {
            if let Ok(pretty) = serde_json::to_string_pretty(val) {
                rendered_lines.push(pretty);
            }
        }
    }
    if rendered_lines.is_empty() {
        rendered_lines.push("Workflow completed cleanly.".to_string());
    }
    Ok(rendered_lines.join("\n"))
}

pub fn precompile_workflows_dir(workflows_dir: &Path, out_dir: &Path) -> Result<usize, QaError> {
    fs::create_dir_all(out_dir)
        .map_err(|e| QaError::Io(format!("Failed creating precompiled output dir: {e}")))?;
    let rd = fs::read_dir(workflows_dir)
        .map_err(|e| QaError::Io(format!("Failed reading workflows dir: {e}")))?;

    let mut compiled_count = 0usize;
    let ipc = IpcContext::new(Vec::new())
        .map_err(|e| QaError::Io(format!("Failed initializing MukutistSh IPC dir: {e}")))?;

    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("mkti") {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let stem = fname.trim_end_matches(".mkti");
        let src = fs::read_to_string(&path)
            .map_err(|e| QaError::Io(format!("Failed reading '{fname}': {e}")))?;
        let blocks = parse_script(&src)
            .map_err(|e| QaError::Validation(format!("Parse error in '{fname}': {e}")))?;
        let _ = validate_script(&blocks)
            .map_err(|e| QaError::Validation(format!("Validation error in '{fname}': {e}")))?;

        for blk in &blocks {
            if !matches!(
                blk.language,
                Language::C | Language::Cpp | Language::Rust | Language::Go | Language::Nim
            ) {
                continue;
            }
            let rt = resolve_runtime(blk.language).map_err(|e| {
                QaError::ExecutionFailed(format!(
                    "Compiler required at package build time for '{fname}' block {}: {e}",
                    blk.index
                ))
            })?;
            let ipc_paths = ipc
                .prepare_block_files(blk.index)
                .map_err(|e| QaError::Io(format!("IPC prep failed: {e}")))?;
            let env_ctx = PreparedEnv {
                script_path: &path,
                block: blk,
                runtime: &rt,
                work_dir: ipc.work_dir(),
                cache_dir: None,
                ipc_paths: &ipc_paths,
                args_json: ipc.args_json(),
                timeout: Some(Duration::from_secs(120)),
                max_output_bytes: 1_048_576,
                working_dir: Some(ipc.work_dir()),
                extra_env: &[],
                stream_live: false,
            };
            let (built_bin, _) = build_or_get_compiled_binary(&env_ctx).map_err(|e| {
                QaError::ExecutionFailed(format!(
                    "Failed precompiling '{fname}' block {}: {e}",
                    blk.index
                ))
            })?;
            let dst = out_dir.join(format!("{stem}.block{}", blk.index));
            fs::copy(&built_bin, &dst)
                .map_err(|e| QaError::Io(format!("Failed copying precompiled binary: {e}")))?;
            let mut perms = fs::metadata(&dst)
                .map_err(|e| QaError::Io(format!("Metadata failed: {e}")))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&dst, perms)
                .map_err(|e| QaError::Io(format!("chmod failed: {e}")))?;
            compiled_count += 1;
        }
    }
    Ok(compiled_count)
}
