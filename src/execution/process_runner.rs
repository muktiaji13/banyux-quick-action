// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use crate::fs_safe::sanitize_text;
use crate::model::ExecutionOutcome;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct WorkflowCancelToken {
    pgid: i32,
    cancelled: Arc<AtomicBool>,
}

impl WorkflowCancelToken {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        terminate_process_group(self.pgid);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

pub struct WorkflowHandle {
    child: Child,
    pgid: i32,
    workflow_id: String,
    timeout: Duration,
    started_at: Instant,
    token: WorkflowCancelToken,
}

impl WorkflowHandle {
    pub fn cancel_token(&self) -> WorkflowCancelToken {
        self.token.clone()
    }

    pub fn cancel(&self) {
        self.token.cancel();
    }

    pub fn pgid(&self) -> i32 {
        self.pgid
    }

    pub fn wait(mut self) -> Result<ExecutionOutcome, QaError> {
        loop {
            if self.token.is_cancelled() {
                terminate_process_group(self.pgid);
                let _ = self.child.wait();
                return Ok(ExecutionOutcome::Cancelled {
                    summary: format!("Cancelled workflow '{}'", self.workflow_id),
                });
            }

            if self.started_at.elapsed() >= self.timeout {
                terminate_process_group(self.pgid);
                let _ = self.child.wait();
                return Err(QaError::ExecutionFailed(format!(
                    "Workflow '{}' timed out after {}s",
                    self.workflow_id,
                    self.timeout.as_secs()
                )));
            }

            match self.child.try_wait() {
                Ok(Some(_status)) => {
                    let out = self.child.wait_with_output().map_err(|e| {
                        QaError::Io(format!("Failed collecting workflow output: {e}"))
                    })?;
                    if self.token.is_cancelled() {
                        return Ok(ExecutionOutcome::Cancelled {
                            summary: format!("Cancelled workflow '{}'", self.workflow_id),
                        });
                    }
                    if out.status.success() {
                        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        return Ok(ExecutionOutcome::CompletedWithOutput {
                            summary: format!("Completed '{}'", self.workflow_id),
                            output: stdout,
                        });
                    }
                    let stderr = sanitize_text(&String::from_utf8_lossy(&out.stderr));
                    return Err(QaError::ExecutionFailed(if stderr.is_empty() {
                        format!(
                            "Workflow '{}' exited with status {}",
                            self.workflow_id, out.status
                        )
                    } else {
                        stderr
                    }));
                }
                Ok(None) => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(e) => {
                    terminate_process_group(self.pgid);
                    return Err(QaError::Io(format!("Error polling workflow child: {e}")));
                }
            }
        }
    }
}

pub fn spawn_cancellable_workflow(
    runner_bin: &Path,
    workflow_id: &str,
    script_path: &Path,
    precompiled_dir: Option<&Path>,
    args: &[String],
    timeout_secs: u64,
) -> Result<WorkflowHandle, QaError> {
    let mut cmd = Command::new(runner_bin);
    cmd.arg("--run-workflow-internal")
        .arg(workflow_id)
        .arg(script_path);
    if let Some(pdir) = precompiled_dir {
        cmd.arg("--precompiled-dir").arg(pdir);
    }
    cmd.arg("--timeout-secs")
        .arg(timeout_secs.clamp(1, 300).to_string());
    if !args.is_empty() {
        cmd.arg("--").args(args);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // SAFETY: `setsid()` is async-signal-safe and isolates the workflow runner + all descendant
    // language processes (@c, @python, sqlite3, @sh) in a dedicated POSIX session/process group.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let child = cmd.spawn().map_err(|e| {
        QaError::ExecutionFailed(format!(
            "Failed spawning isolated workflow runner '{}': {e}",
            runner_bin.display()
        ))
    })?;
    let pgid = child.id() as i32;
    let cancelled = Arc::new(AtomicBool::new(false));
    let token = WorkflowCancelToken { pgid, cancelled };

    Ok(WorkflowHandle {
        child,
        pgid,
        workflow_id: workflow_id.to_string(),
        timeout: Duration::from_secs(timeout_secs.clamp(1, 300)),
        started_at: Instant::now(),
        token,
    })
}

fn terminate_process_group(pgid: i32) {
    if pgid <= 1 {
        return;
    }
    // SAFETY: Sending SIGTERM then SIGKILL (if still alive) to negative `pgid` targets only our
    // isolated workflow session created via `setsid()`.
    unsafe {
        let _ = libc::kill(-pgid, libc::SIGTERM);
    }
    for _ in 0..8 {
        let alive = unsafe { libc::kill(-pgid, 0) };
        if alive != 0 {
            return;
        }
        thread::sleep(Duration::from_millis(15));
    }
    unsafe {
        let _ = libc::kill(-pgid, libc::SIGKILL);
    }
    for _ in 0..8 {
        let alive = unsafe { libc::kill(-pgid, 0) };
        if alive != 0 {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
}
