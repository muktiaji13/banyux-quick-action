// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use crate::fs_safe::sanitize_text;
use crate::model::ExecutionOutcome;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_CAPTURED_STREAM_BYTES: usize = 1_048_576;

#[derive(Clone)]
pub struct WorkflowCancelToken {
    pgid: i32,
    cancelled: Arc<AtomicBool>,
}

impl WorkflowCancelToken {
    /// Non-blocking cancellation safe to call directly on the GTK4 main thread.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if self.pgid > 1 {
            // SAFETY: Sends SIGTERM immediately to our isolated `setsid()` workflow process group.
            unsafe {
                let _ = libc::kill(-self.pgid, libc::SIGTERM);
            }
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn pgid(&self) -> i32 {
        self.pgid
    }
}

pub struct WorkflowHandle {
    child: Child,
    pgid: i32,
    workflow_id: String,
    timeout: Duration,
    started_at: Instant,
    token: WorkflowCancelToken,
    stdout_reader: Option<JoinHandle<Vec<u8>>>,
    stderr_reader: Option<JoinHandle<Vec<u8>>>,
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
                terminate_and_reap_group(&mut self.child, self.pgid);
                let _ = collect_reader(&mut self.stdout_reader);
                let _ = collect_reader(&mut self.stderr_reader);
                return Ok(ExecutionOutcome::Cancelled {
                    summary: format!("Cancelled workflow '{}'", self.workflow_id),
                });
            }

            if self.started_at.elapsed() >= self.timeout {
                terminate_and_reap_group(&mut self.child, self.pgid);
                let _ = collect_reader(&mut self.stdout_reader);
                let _ = collect_reader(&mut self.stderr_reader);
                return Err(QaError::ExecutionFailed(format!(
                    "Workflow '{}' timed out after {}s",
                    self.workflow_id,
                    self.timeout.as_secs()
                )));
            }

            match self.child.try_wait() {
                Ok(Some(status)) => {
                    let stdout_bytes = collect_reader(&mut self.stdout_reader);
                    let stderr_bytes = collect_reader(&mut self.stderr_reader);
                    if self.token.is_cancelled() {
                        terminate_remaining_pgid(self.pgid);
                        return Ok(ExecutionOutcome::Cancelled {
                            summary: format!("Cancelled workflow '{}'", self.workflow_id),
                        });
                    }
                    if status.success() {
                        let stdout = String::from_utf8_lossy(&stdout_bytes).trim().to_string();
                        return Ok(ExecutionOutcome::CompletedWithOutput {
                            summary: format!("Completed '{}'", self.workflow_id),
                            output: stdout,
                        });
                    }
                    let stderr = sanitize_text(&String::from_utf8_lossy(&stderr_bytes));
                    return Err(QaError::ExecutionFailed(if stderr.is_empty() {
                        format!(
                            "Workflow '{}' exited with status {status}",
                            self.workflow_id
                        )
                    } else {
                        stderr
                    }));
                }
                Ok(None) => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(e) => {
                    terminate_and_reap_group(&mut self.child, self.pgid);
                    let _ = collect_reader(&mut self.stdout_reader);
                    let _ = collect_reader(&mut self.stderr_reader);
                    return Err(QaError::Io(format!("Error polling workflow child: {e}")));
                }
            }
        }
    }
}

fn spawn_pipe_drainer<R: Read + Send + 'static>(mut stream: R) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut captured = Vec::new();
        let mut scratch = [0u8; 8192];
        loop {
            match stream.read(&mut scratch) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if captured.len() < MAX_CAPTURED_STREAM_BYTES {
                        let remain = MAX_CAPTURED_STREAM_BYTES - captured.len();
                        captured.extend_from_slice(&scratch[..n.min(remain)]);
                    }
                    // Continue draining beyond MAX_CAPTURED_STREAM_BYTES so child never blocks on SIGPIPE/full buffer
                }
            }
        }
        captured
    })
}

fn collect_reader(slot: &mut Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    slot.take().and_then(|h| h.join().ok()).unwrap_or_default()
}

pub fn spawn_cancellable_workflow(
    runner_bin: &Path,
    workflow_id: &str,
    script_path: &Path,
    precompiled_dir: Option<&Path>,
    args: &[String],
    timeout_secs: u64,
) -> Result<WorkflowHandle, QaError> {
    spawn_cancellable_workflow_verified(
        runner_bin,
        workflow_id,
        script_path,
        precompiled_dir,
        None,
        args,
        timeout_secs,
    )
}

pub fn spawn_cancellable_workflow_verified(
    runner_bin: &Path,
    workflow_id: &str,
    script_path: &Path,
    precompiled_dir: Option<&Path>,
    expected_sha256: Option<&str>,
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
    if let Some(sha) = expected_sha256 {
        cmd.arg("--expected-sha256").arg(sha);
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

    let mut child = cmd.spawn().map_err(|e| {
        QaError::ExecutionFailed(format!(
            "Failed spawning isolated workflow runner '{}': {e}",
            runner_bin.display()
        ))
    })?;
    let pgid = child.id() as i32;
    let stdout_reader = child.stdout.take().map(spawn_pipe_drainer);
    let stderr_reader = child.stderr.take().map(spawn_pipe_drainer);
    let cancelled = Arc::new(AtomicBool::new(false));
    let token = WorkflowCancelToken { pgid, cancelled };

    Ok(WorkflowHandle {
        child,
        pgid,
        workflow_id: workflow_id.to_string(),
        timeout: Duration::from_secs(timeout_secs.clamp(1, 300)),
        started_at: Instant::now(),
        token,
        stdout_reader,
        stderr_reader,
    })
}

fn terminate_and_reap_group(child: &mut Child, pgid: i32) {
    if pgid > 1 {
        unsafe {
            let _ = libc::kill(-pgid, libc::SIGTERM);
        }
    }
    for _ in 0..8 {
        let _ = child.try_wait();
        if pgid <= 1 || unsafe { libc::kill(-pgid, 0) } != 0 {
            let _ = child.wait();
            return;
        }
        thread::sleep(Duration::from_millis(12));
    }
    if pgid > 1 {
        unsafe {
            let _ = libc::kill(-pgid, libc::SIGKILL);
        }
    }
    let _ = child.wait();
    terminate_remaining_pgid(pgid);
}

fn terminate_remaining_pgid(pgid: i32) {
    if pgid <= 1 {
        return;
    }
    if unsafe { libc::kill(-pgid, 0) } == 0 {
        unsafe {
            let _ = libc::kill(-pgid, libc::SIGKILL);
        }
        for _ in 0..8 {
            if unsafe { libc::kill(-pgid, 0) } != 0 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
