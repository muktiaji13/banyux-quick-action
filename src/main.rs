// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::app::{is_running_as_root, run};
use std::process::ExitCode;

fn main() -> ExitCode {
    // SAFETY: `geteuid` is an async-signal-safe POSIX syscall taking no arguments.
    let euid = unsafe { libc::geteuid() };
    if is_running_as_root(euid) {
        eprintln!(
            "Error: BANYUX Quick Action must not be run as root. Launch as a standard desktop user."
        );
        return ExitCode::FAILURE;
    }

    if run() == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
