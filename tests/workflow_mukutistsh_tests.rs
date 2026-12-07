// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::config::{AppConfig, QaPaths, RegisteredWorkflowSpec};
use banyux_quick_action::error::QaError;
use banyux_quick_action::execution::mukutistsh_runner::execute_workflow_direct;
use banyux_quick_action::execution::process_runner::spawn_cancellable_workflow;
use banyux_quick_action::model::{Availability, ExecutionOutcome};
use banyux_quick_action::providers::workflows::{
    discover_approved_workflows, validate_registered_workflow,
};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn builtin_os_mkti_workflows_precompile_execute_without_compilers_and_gate_missing_sqlite() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let precompile_sh = repo_root.join("scripts/precompile-workflows.sh");
    assert!(
        precompile_sh.is_file(),
        "scripts/precompile-workflows.sh must exist"
    );

    let tmp = std::env::temp_dir().join(format!("banyux_qa_wf_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let mut paths = QaPaths::from_test_root(&tmp);
    paths.builtin_workflows_dir = repo_root.join("resources/workflows");
    let precomp_dir = tmp.join("precompiled");
    paths.precompiled_dir = Some(precomp_dir.clone());

    // 1. Precompile @c, @cpp, @go, @rust blocks into isolated precompiled dir
    let pre_out = Command::new("bash")
        .arg(&precompile_sh)
        .arg(&precomp_dir)
        .output()
        .expect("run precompile-workflows.sh");
    assert!(
        pre_out.status.success(),
        "precompile-workflows.sh failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&pre_out.stdout),
        String::from_utf8_lossy(&pre_out.stderr)
    );

    // 2. Construct a minimal synthetic PATH with ONLY sh, bash, python3 (NO gcc, g++, go, rustc, sqlite3!)
    let min_bin = tmp.join("minimal_bin");
    fs::create_dir_all(&min_bin).unwrap();
    for tool in ["sh", "bash", "python3", "uname", "hostname"] {
        for sys_dir in ["/usr/bin", "/bin"] {
            let src = PathBuf::from(sys_dir).join(tool);
            if src.is_file() {
                let _ = symlink(&src, min_bin.join(tool));
                break;
            }
        }
    }

    let cfg = AppConfig::default();
    let discovered =
        discover_approved_workflows(&paths, &cfg, Some(&OsString::from(min_bin.as_os_str())));
    assert_eq!(
        discovered.len(),
        4,
        "All 4 built-in OS workflows must be registered"
    );

    // Without sqlite3 in minimal_bin, home_storage_brief.mkti MUST be Unavailable (Missing runtime: sqlite3),
    // while listening_ports (@go+@sh), banyux_ecosystem_bridge (@sh+@rust), and system_snapshot (@c+@python) ARE Available even without gcc/go/rustc!
    let storage_wf = discovered
        .iter()
        .find(|w| w.id == "wf.os.storage-audit")
        .expect("storage-audit workflow");
    assert!(
        matches!(&storage_wf.availability, Availability::Unavailable { reason } if reason.contains("sqlite3")),
        "Missing sqlite3 must mark storage-audit Unavailable honestly, got {:?}",
        storage_wf.availability
    );

    for ready_id in [
        "wf.os.health-snapshot",
        "wf.os.port-inspector",
        "wf.os.tuner-status",
    ] {
        let wf = discovered.iter().find(|w| w.id == ready_id).unwrap();
        assert_eq!(
            wf.availability,
            Availability::Available,
            "{ready_id} must be Available using precompiled ELF blocks without gcc/go/rustc"
        );
    }

    // 3. Execute precompiled C+Python and Go+Sh workflows directly and verify real OS output!
    let snap_out = execute_workflow_direct(
        "wf.os.health-snapshot",
        &paths.builtin_workflows_dir.join("system_snapshot.mkti"),
        Some(&precomp_dir),
        &paths.data_dir,
        &[],
        20,
    )
    .expect("execute precompiled @c+@python workflow");
    assert!(
        snap_out.contains("RAM") && snap_out.contains("Root"),
        "Expected OS health snapshot summary, got:\n{snap_out}"
    );

    let ports_out = execute_workflow_direct(
        "wf.os.port-inspector",
        &paths.builtin_workflows_dir.join("listening_ports.mkti"),
        Some(&precomp_dir),
        &paths.data_dir,
        &[],
        20,
    )
    .expect("execute precompiled @go+@sh workflow");
    assert!(
        ports_out.contains("Listening") || ports_out.contains("TCP"),
        "Expected listening ports summary, got:\n{ports_out}"
    );

    // Also run C++ + SQLite storage audit with full host PATH (where sqlite3 is present)
    let storage_out = execute_workflow_direct(
        "wf.os.storage-audit",
        &paths.builtin_workflows_dir.join("home_storage_brief.mkti"),
        Some(&precomp_dir),
        &paths.data_dir,
        &[],
        20,
    )
    .expect("execute precompiled @cpp+@sql workflow");
    assert!(
        storage_out.contains("directory")
            || storage_out.contains("bytes")
            || storage_out.contains("Trash")
            || storage_out.contains("Downloads"),
        "Expected storage audit summary, got:\n{storage_out}"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn workflow_security_guards_and_process_group_killpg_cancellation_work_cleanly() {
    let tmp = std::env::temp_dir().join(format!("banyux_qa_wfcancel_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. World-writable .mkti script MUST be rejected!
    let ww_script = tmp.join("world_writable.mkti");
    fs::write(&ww_script, "@sh\necho hi\n@end\n").unwrap();
    let mut p = fs::metadata(&ww_script).unwrap().permissions();
    p.set_mode(0o666);
    fs::set_permissions(&ww_script, p).unwrap();

    let ww_spec = RegisteredWorkflowSpec {
        id: "ww".to_string(),
        name: "World Writable".to_string(),
        description: String::new(),
        script_path: ww_script.clone(),
        args: Vec::new(),
        timeout_secs: 10,
        expected_sha256: None,
        enabled: true,
    };
    assert!(matches!(
        validate_registered_workflow(&ww_spec),
        Err(QaError::SafetyViolation(_))
    ));

    // 2. SHA-256 mismatch MUST be rejected!
    let mut p_safe = fs::metadata(&ww_script).unwrap().permissions();
    p_safe.set_mode(0o600);
    fs::set_permissions(&ww_script, p_safe).unwrap();
    let mut bad_sha = ww_spec.clone();
    bad_sha.expected_sha256 =
        Some("0000000000000000000000000000000000000000000000000000000000000000".to_string());
    assert!(matches!(
        validate_registered_workflow(&bad_sha),
        Err(QaError::SafetyViolation(_))
    ));

    // 3. Review Focus #5: Cancellable workflow running a long-sleeping child terminates cleanly via killpg!
    let slow_script = tmp.join("slow_sleep.mkti");
    fs::write(&slow_script, "@sh\nsleep 30\n@end\n").unwrap();
    let mut p_slow = fs::metadata(&slow_script).unwrap().permissions();
    p_slow.set_mode(0o600);
    fs::set_permissions(&slow_script, p_slow).unwrap();

    let runner_bin = PathBuf::from(env!("CARGO_BIN_EXE_banyux-quick-action"));
    let t0 = Instant::now();
    let handle =
        spawn_cancellable_workflow(&runner_bin, "wf.test.slow", &slow_script, None, &[], 30)
            .expect("spawn cancellable workflow");
    let pgid = handle.pgid();
    assert!(pgid > 0);

    std::thread::sleep(Duration::from_millis(180));
    handle.cancel();
    let res = handle
        .wait()
        .expect("cancelled wait returns Cancelled outcome");
    assert!(matches!(res, ExecutionOutcome::Cancelled { .. }));
    assert!(
        t0.elapsed() < Duration::from_secs(3),
        "Cancellation must terminate sleeping workflow promptly, took {:?}",
        t0.elapsed()
    );

    // Verify zero surviving processes in that process group (`kill(-pgid, 0)` == -1 ESRCH)
    let alive = unsafe { libc::kill(-pgid, 0) };
    assert_eq!(
        alive, -1,
        "Process group {pgid} must have zero surviving children"
    );

    let _ = fs::remove_dir_all(&tmp);
}
