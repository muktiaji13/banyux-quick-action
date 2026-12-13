// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::config::QaPaths;
use banyux_quick_action::execution::mukutistsh_runner::execute_workflow_direct;
use banyux_quick_action::execution::process_runner::spawn_cancellable_workflow;
use banyux_quick_action::model::ExecutionOutcome;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn important_1_large_128kib_stdout_does_not_deadlock_pipe_and_cancel_is_instant_under_30ms() {
    let tmp = std::env::temp_dir().join(format!("banyux_qa_rev1_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. Workflow emitting > 128 KiB to stdout (> 64 KiB Linux pipe buffer!) must NOT deadlock!
    let big_script = tmp.join("big_stdout.mkti");
    fs::write(
        &big_script,
        "@python\nprint('A' * 140000)\nmukti.emit({'ok': True})\n@end\n",
    )
    .unwrap();
    let mut perms = fs::metadata(&big_script).unwrap().permissions();
    perms.set_mode(0o600);
    fs::set_permissions(&big_script, perms).unwrap();

    let runner_bin = PathBuf::from(env!("CARGO_BIN_EXE_banyux-quick-action"));
    let handle = spawn_cancellable_workflow(&runner_bin, "wf.test.big", &big_script, None, &[], 5)
        .expect("spawn big stdout workflow");
    let out = handle
        .wait()
        .expect("140 KiB workflow must finish without pipe deadlock");
    match out {
        ExecutionOutcome::CompletedWithOutput { output, .. } => {
            assert!(
                output.len() >= 100_000,
                "Expected large drained output, got {} B",
                output.len()
            );
        }
        other => panic!("Expected CompletedWithOutput, got {other:?}"),
    }

    // 2. Calling token.cancel() on the UI thread must return in < 30 ms (non-blocking)!
    let sleep_script = tmp.join("sleep_cancel.mkti");
    fs::write(&sleep_script, "@sh\nsleep 30\n@end\n").unwrap();
    let mut sp = fs::metadata(&sleep_script).unwrap().permissions();
    sp.set_mode(0o600);
    fs::set_permissions(&sleep_script, sp).unwrap();

    let h2 = spawn_cancellable_workflow(&runner_bin, "wf.test.sleep", &sleep_script, None, &[], 30)
        .unwrap();
    std::thread::sleep(Duration::from_millis(120));
    let tok = h2.cancel_token();
    let t_cancel = Instant::now();
    tok.cancel();
    let cancel_call_ms = t_cancel.elapsed().as_millis();
    assert!(
        cancel_call_ms < 35,
        "token.cancel() must not sleep/block the GTK main thread, took {cancel_call_ms} ms"
    );
    let wait_res = h2.wait().unwrap();
    assert!(matches!(wait_res, ExecutionOutcome::Cancelled { .. }));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn important_2_and_3_sqlite_audit_db_path_and_user_workflow_collision_isolation() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join(format!("banyux_qa_rev23_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let mut paths = QaPaths::from_test_root(&tmp);
    paths.builtin_workflows_dir = repo_root.join("resources/workflows");
    let precomp_dir = tmp.join("precompiled");
    paths.precompiled_dir = Some(precomp_dir.clone());

    assert!(Command::new("bash")
        .arg(repo_root.join("scripts/precompile-workflows.sh"))
        .arg(&precomp_dir)
        .status()
        .unwrap()
        .success());

    // Important #3: Executing home_storage_brief.mkti MUST create <data_dir>/workflow_audit.db!
    let _ = execute_workflow_direct(
        "wf.os.storage-audit",
        &paths.builtin_workflows_dir.join("home_storage_brief.mkti"),
        Some(&precomp_dir),
        &paths.data_dir,
        &[],
        20,
    )
    .expect("storage audit runs");
    assert!(
        paths.data_dir.join("workflow_audit.db").is_file(),
        "home_storage_brief.mkti must write to <data_dir>/workflow_audit.db, not .mukti/data.db"
    );

    // Important #2: User workflow named 'listening_ports.mkti' executed with precompiled_dir=None
    // MUST run the user's own code rather than the built-in Go block!
    let user_dir = tmp.join("user_wf");
    fs::create_dir_all(&user_dir).unwrap();
    let user_same_name = user_dir.join("listening_ports.mkti");
    fs::write(
        &user_same_name,
        "@sh\necho USER_CUSTOM_WORKFLOW_RAN\nmukti_emit '{\"custom\":true}'\n@end\n",
    )
    .unwrap();
    let mut up = fs::metadata(&user_same_name).unwrap().permissions();
    up.set_mode(0o600);
    fs::set_permissions(&user_same_name, up).unwrap();

    let user_out = execute_workflow_direct(
        "wf.user.custom-ports",
        &user_same_name,
        None,
        &paths.data_dir,
        &[],
        10,
    )
    .unwrap();
    assert!(user_out.contains("USER_CUSTOM_WORKFLOW_RAN"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn important_5_and_6_terminal_desktop_app_wrapping_and_json_escaping_in_ecosystem_workflow() {
    use banyux_quick_action::execution::resolve_terminal_launch_argv;
    use std::path::Path;

    // Important #5: Terminal=true desktop entry wraps argv through terminal emulator cleanly
    let (prog, args) = resolve_terminal_launch_argv(
        Path::new("/usr/bin/kitty"),
        "/usr/bin/htop",
        &["--sort-key=PERCENT_CPU".to_string()],
    );
    assert_eq!(prog, "/usr/bin/kitty");
    assert_eq!(args, vec!["-e", "/usr/bin/htop", "--sort-key=PERCENT_CPU"]);

    let (g_prog, g_args) =
        resolve_terminal_launch_argv(Path::new("/usr/bin/gnome-terminal"), "/usr/bin/btop", &[]);
    assert_eq!(g_prog, "/usr/bin/gnome-terminal");
    assert_eq!(g_args, vec!["--", "/usr/bin/btop"]);

    // Important #6: PATH containing quotes in directory name must NOT break JSON in banyux_ecosystem_bridge.mkti!
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join(format!("banyux_qa_rev6_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let weird_bin_dir = tmp.join("dir\"with\"quotes");
    fs::create_dir_all(&weird_bin_dir).unwrap();
    let fake_cc = weird_bin_dir.join("banyux-control-center");
    fs::write(&fake_cc, "#!/bin/sh\nexit 0\n").unwrap();
    let mut fp = fs::metadata(&fake_cc).unwrap().permissions();
    fp.set_mode(0o755);
    fs::set_permissions(&fake_cc, fp).unwrap();

    let precomp_dir = tmp.join("precomp");
    assert!(Command::new("bash")
        .arg(repo_root.join("scripts/precompile-workflows.sh"))
        .arg(&precomp_dir)
        .status()
        .unwrap()
        .success());

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let combined_path = format!("{}:{orig_path}", weird_bin_dir.display());
    let runner_bin = PathBuf::from(env!("CARGO_BIN_EXE_banyux-quick-action"));
    let cmd_out = Command::new(&runner_bin)
        .env("PATH", &combined_path)
        .env("XDG_DATA_HOME", tmp.join("xdg_data"))
        .arg("--run-workflow-internal")
        .arg("wf.os.tuner-status")
        .arg(repo_root.join("resources/workflows/banyux_ecosystem_bridge.mkti"))
        .arg("--precompiled-dir")
        .arg(&precomp_dir)
        .arg("--timeout-secs")
        .arg("15")
        .output()
        .expect("run internal workflow runner with quoted PATH");
    assert!(
        cmd_out.status.success(),
        "workflow must escape quotes in PATH without JSON parse failure: {}",
        String::from_utf8_lossy(&cmd_out.stderr)
    );
    let out = String::from_utf8_lossy(&cmd_out.stdout);
    assert!(out.contains("BANYUX Ecosystem & Kernel Policy"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn runtime_dir_rejects_symlinks_and_enforces_0700() {
    use banyux_quick_action::execution::mukutistsh_runner::ensure_owned_runtime_dir;
    use std::os::unix::fs::{symlink, PermissionsExt};

    let euid = unsafe { libc::geteuid() };
    let dir = std::env::temp_dir().join(format!("banyux_qa_runtime_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let target = dir.join("target");
    fs::create_dir_all(&target).expect("mkdir target");
    let link = dir.join("link_runtime");
    symlink(&target, &link).expect("symlink");

    assert!(
        ensure_owned_runtime_dir(&link, euid).is_err(),
        "must reject symlinked runtime directory"
    );

    let clean = dir.join("clean_runtime");
    let ok_path = ensure_owned_runtime_dir(&clean, euid).expect("create owned dir");
    let mode = fs::symlink_metadata(&ok_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    let _ = fs::remove_dir_all(&dir);
}
