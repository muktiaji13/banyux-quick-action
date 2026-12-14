# Security Model

1. **Root Execution Refused:** `banyux-quick-action` exits immediately if `geteuid() == 0`, preventing accidental privileged execution from a desktop launcher.
2. **Zero Shell Command Construction:** `.desktop` `Exec=` lines are tokenized and field-code expanded in Rust (`src/execution/desktop_exec.rs`) and spawned directly with `std::process::Command::new(program).args(args)`, never passed to `sh -c`.
3. **Custom Action Privilege & Traversal Guards:** Custom actions reject privilege-escalation wrappers (`sudo`, `pkexec`, `su`, `doas`, `run0`), raw shell interpreters (`sh`, `bash`, `zsh`, `dash`), NUL/control bytes, and relative `.`/`..` path segments.
4. **Symlink-Proof `O_NOFOLLOW` I/O & Search Containment:**
   - Configuration and history files use component-by-component `openat(..., O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)` + `fchmod(0600)` + `fdatasync` + `renameat`, rejecting symlinked directories and `/.` dot-segment bypasses.
   - Filesystem search scans only configured user folders (`max_depth = 4`, `max_entries = 4,000`), never follows symlinks (`FileType::is_symlink()` skipped), and skips hidden dot-directories (`.ssh`, `.gnupg`, etc.) by default.
5. **Allowlisted Workflow Execution & `killpg` Isolation:**
   - Arbitrary `.mkti` scripts on disk are never auto-discovered or executed.
   - User-registered workflows must reside on regular non-world-writable paths (`mode & 0o002 == 0`) with optional `expected_sha256` pinning, and execute inside a dedicated `setsid()` process group with bounded timeouts and `libc::killpg` cancellation.
