# BANYUX Quick Action — Milestones 0–8 Engineering, Security & Performance Report

- **Project:** BANYUX Quick Action (`banyux-quick-action`, `org.banyux.QuickAction`)
- **Repository:** `/home/mukti/Projects/SO/banyux-quick-action`
- **Feature Branch:** `feat/banyux-quick-action` (branched from `main` @ `694a425`; awaiting explicit user approval before merge/push)
- **Hardware Measured On:** `Intel(R) Celeron(R) N4020 CPU @ 1.10GHz` (2C/2T), Intel UHD Graphics 600, `7.57 GiB` RAM, Linux `7.3.6-arch1-2` (`x86_64`)
- **License:** `GPL-3.0-or-later` (`Copyright (C) 2026 Mukutist`; links `mukutistsh` `0.1.0` under MIT)
- **Date:** 2026-12-07

---

## 1. Per-Milestone Summary & Git Commit Ledger

| Milestone | Commit | Implemented Functionality & Architecture Decisions | Tests Executed & Results |
|---|---|---|---|
| **Milestone 0:** Audit, Spec & Plan | `694a425` | Audited BANYUX Control Center (`v0.2.0`) & MukutistSh (`v0.1.0`). Settled Option A (Rust/GTK4 Core + Embedded `mukutistsh` + Precompiled OS `.mkti` Pack), security boundaries, and TDD plan. | Builder specification review completed cleanly. |
| **Milestone 1:** Native GTK4 Launcher UI | `9817250` | Implemented `680×440 px` floating GTK4 command palette (`style.css` Stitch `#0B1220`/`#111827`/`#38BDF8`/`#2563EB`), 8 category pills, keyboard nav (`↑↓`, `PgUp/PgDn`, `Tab`, `Enter`, `Ctrl+D`, `Esc`), confirmation banner, feedback drawer, `O_NOFOLLOW` `fs_safe`, root guard, and `--toggle`/`--query` single-instance lifecycle. | `gtk_ui_lifecycle_tests` under Xvfb (`exit 0`, `0` idle timers); `clippy -D warnings`: `0` warnings. |
| **Milestone 2:** Application Provider & Search Engine | `1acbd0e` | Implemented prefix query parser (`app:`, `file:`, `dir:`, `sys:`, `set:`, `custom:`, `wf:`), deterministic multi-tier ranker, XDG `.desktop` discovery with `Hidden`/`NoDisplay` shadowing, shell-free `Exec=` field-code parser, and `--search-cli`. | `search_and_ranking_tests` (`3/3`), `desktop_and_providers_tests` (`2/2`), Xvfb UI regression (`exit 0`); `clippy`: `0` warnings. |
| **Milestone 3:** System Actions & Quick Settings | `e9d7b4e` | Implemented `probe_session_tools`, `system_actions.rs`, `quick_settings.rs` (`AppliedDirectly` vs `OpenedSettingsPage` vs `Unavailable`), and `Dispatcher` with mandatory confirmation gate on `Logout`/`Reboot`/`Shutdown`. | `desktop_and_providers_tests` (`3/3`), `search_and_ranking_tests` (`3/3`); `clippy`: `0` warnings. |
| **Milestone 4:** File & Folder Search | `e180d92` | Implemented bounded (`max_depth=4`, `max_entries=4,000`), cancellable, `O_NOFOLLOW` user directory scanner skipping symlinks, hidden dotdirs (`.ssh`), and build caches (`node_modules`, `target`). | `filesystem_search_tests` (`1/1`); `clippy`: `0` warnings. |
| **Milestone 5:** Config, Custom Actions, Favorites & History | `229acac` | Implemented atomic `0600` `config.json` (`schema_version=1`) with `.corrupt` auto-recovery, `history.json` recency/frequency boost, `Ctrl+D` favorite persistence, and `CustomActionSpec` blocking `sudo`/`pkexec`/`sh` and path traversal. | `config_and_custom_actions_tests` (`1/1`), `security_adversarial_tests` (`1/1`); `clippy`: `0` warnings. |
| **Milestone 6:** Desktop Shortcut & Installer | `ba35be6` | Implemented `shortcuts.rs` detecting GNOME `<Alt>space` window-menu conflicts + honest manual keybinding guides (`--doctor`) for Hyprland/Sway/KDE/XFCE, crisp PNG/SVG icon set (`16..512`), `.desktop` launcher, and `install.sh` / `uninstall.sh`. | `desktop_and_providers_tests` (`5/5`); `clippy`: `0` warnings. |
| **Milestone 7:** MukutistSh Engine & Precompiled OS `.mkti` Pack | `c75a561` | Embedded `mukutistsh` (`0.1.0`), authored 4 canonical polyglot OS `.mkti` workflows (`@c+@python`, `@go+@sh`, `@cpp+@sql`, `@sh+@rust`), implemented `precompile-workflows.sh` (runs without `gcc`/`g++`/`go`/`rustc` on target OS), world-writable & SHA-256 guards, and `setsid`/`libc::killpg` cancellation. | `workflow_mukutistsh_tests` (`2/2`); `clippy`: `0` warnings. |
| **Milestone 8:** Performance, Docs & `.deb` Packaging | `d19fc6e` | Optimized `SearchEngine` with `PrecomputedItem` (eliminating per-keystroke lowercasing & unnecessary clones), authored `docs/*.md`, `README.md`, `build-deb.sh`, `build-release-assets.sh`, and `.github/workflows/release.yml`, and verified `.deb`/`.tar.gz` integrity. | `performance_budget_tests` (`3/3`), full workspace & Xvfb test suite (`100%` pass), `clippy`: `0` warnings. |
| **Final Review Hardening:** Security & Lifecycle Audit Fixes | *(HEAD)* | Resolved all 6 Important findings from whole-branch security & architecture review: concurrent stdout/stderr pipe drainers (eliminating `> 64 KiB` pipe deadlock) + non-blocking `< 1 ms` `WorkflowCancelToken::cancel()` on UI thread; execution-time SHA-256 re-verification + user/built-in precompiled namespace isolation + `connect_close_request` process-group cleanup; `-- db: workflow_audit.db` SQLite routing + flat-dir `readdir` cap + resilient read-only `$HOME` runtime fallback; pending confirmation auto-cancel on arrow/filter/typing navigation; `Terminal=true` `.desktop` emulator wrapping; JSON escaping in `@sh`/`@c` workflows and `libstdc++6` `.deb` dependency. | `review_regressions_tests` (`3/3`), `gtk_ui_lifecycle_tests` (`exit 0`), `performance_budget_tests` (`3/3`), all integration/security tests (`100%` pass), `clippy`: `0` warnings. |

---

## 2. Measured Performance & Resource Footprint (Real Intel Celeron N4020)

| Metric | Measured Value | Budget / Target |
|---|---|---|
| `banyux-quick-action` release binary (`lto = "thin"`, path-remapped, stripped) | **`1.61 MiB`** (`1,692,432 B`) | Lightweight native binary |
| `banyux-quick-action_0.1.0_amd64.deb` (incl. 4 `.mkti` + 4 precompiled C/C++/Go/Rust ELFs + icons) | **`1.47 MiB`** (`1,546,282 B`) | Compact `.deb` package |
| `banyux-quick-action-linux-amd64.tar.gz` portable bundle | **`1.94 MiB`** (`2,032,667 B`) | Portable distro-agnostic bundle |
| In-memory `SearchEngine::search` over `600` items | **`< 1 ms`** (`PrecomputedItem` index) | `< 5 ms` |
| Cold `--doctor` CLI probe latency | **`91.19 ms`** | Fast on-demand CLI |
| Peak RSS (`ru_maxrss`, incl. shared GTK4/GIO/GLib) | **`25.00 MiB`** (`25,596 KiB`) | Low memory footprint |
| Background daemon / idle polling timers when open or closed | **`0` daemons / `0` timers** | Zero idle resource drain |
| Production `.unwrap()` / `.expect()` / hardcoded `"/home/"` strings | **`0` / `0` / `0`** | Strict safety invariant |

---

## 3. Independent Security & Architecture Review Summary

- **Critical findings:** `0`
- **Important findings fixed with RED → GREEN regression tests:** `6 / 6`
  1. Concurrent pipe draining (`spawn_pipe_drainer` up to `1 MiB` captured + continuous EOF drain) and non-blocking `WorkflowCancelToken::cancel()` (`SIGTERM` without UI-thread sleep).
  2. Execution-time SHA-256 verification (`--expected-sha256`), strict `builtin`-only `precompiled_dir` scoping, `mode & 0o002 == 0` guard on precompiled ELFs, and automatic `setsid` group cancellation on re-run or window close.
  3. Explicit `-- db: workflow_audit.db` directive in `home_storage_brief.mkti`, inner `readdir` `files >= 3000` short-circuit, and automatic `/tmp/banyux-qa-runtime-<euid>` fallback when `$XDG_DATA_HOME` is read-only.
  4. Automatic `cancel_confirm_dialog()` on search typing, `↑`/`↓`/`PgUp`/`PgDn` navigation, category switching, and favorite toggling so `Enter` never misfires a stale `Reboot`/`Shutdown` confirmation.
  5. `Terminal=true` `.desktop` launch wrapping via probed terminal emulator (`--` for `gnome-terminal`/`ptyxis`/`kgx`, `-e` for `kitty`/`alacritty`/`xfce4-terminal`/`konsole`/`foot`/`xterm`).
  6. JSON string escaping for `PATH` and `uts.release` in `banyux_ecosystem_bridge.mkti` and `system_snapshot.mkti`, unconditional `.block*` refresh in `build-deb.sh`, and `libstdc++6` in `Depends:`.
- **Deferred Minor Polish Items (Non-Blocking for v0.1.0):**
  - `M1`: Multi-key desktop localized `Name[id]` lookup and `%%` literal percent unescaping in exotic `.desktop` `Exec=` lines.
  - `M2`: Sharing a single `CancellationToken` with the one-shot Wave-2 filesystem scan on sub-100ms window close.
  - `M3`: Multi-token across-field query splitting (e.g., matching one token in `title` and a second token in `keywords`).
  - `M4`: Optional SHA-256 verification of `/usr/share/.../precompiled/*.block*` against `SHA256SUMS` at runtime (root-owned `0755` permissions and `0o002 == 0` checks already prevent unprivileged tampering).

---

## 4. Known Platform Limitations & Remaining Future Work

1. **Wayland Compositor Key Grabbing:** Per Wayland security architecture, client windows cannot grab global keys unilaterally; Quick Action registers automatically via `gsettings` on GNOME/BANYUX Desktop and provides exact `banyux-quick-action --toggle` binding snippets via `--doctor` on XFCE, Sway, Hyprland, and KDE Plasma.
2. **Optional Interpreters for Specific Workflows:** While `@go+@sh` and `@sh+@rust` workflows run on 100% of POSIX Linux installs with zero extra packages, `system_snapshot.mkti` uses `python3` and `home_storage_brief.mkti` uses `sqlite3` (both listed in `.deb` `Recommends:`, and surfaced honestly as `Unavailable` if absent).
