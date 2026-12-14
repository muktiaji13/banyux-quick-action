# BANYUX Quick Action Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build **BANYUX Quick Action** (`banyux-quick-action`, `org.banyux.QuickAction`), a fast, keyboard-first native Rust + GTK4 desktop action launcher and command palette for BANYUX OS and standard Linux desktops with an embedded `mukutistsh` (`0.1.0`) polyglot workflow engine and precompiled OS `.mkti` workflows.

**Architecture:** A single-instance, zero-daemon GTK4 floating command palette (`680×440 px`, BANYUX Stitch dark-slate & sky-cyan styling) backed by a decoupled Rust search/ranking engine, standards-compliant XDG `.desktop` / `O_NOFOLLOW` bounded file & folder / system / quick-settings / custom providers, a shell-free argv action dispatcher, and an isolated POSIX process-group (`setsid`/`killpg`) MukutistSh workflow runner shipping precompiled `@c`, `@cpp`, `@go`, and `@rust` blocks alongside `@sh`, `@python`, and `@sql`.

**Tech Stack:** Rust (Edition 2021, stable toolchain), `gtk4 = { version = "0.9", features = ["v4_10"] }`, `libc = "0.2"`, `serde = { version = "1.0", features = ["derive"] }`, `serde_json = "1.0"`, `sha2 = "0.10"`, `mukutistsh = "0.1.0"`.

**Spec:** `docs/superpowers/specs/2026-12-07-banyux-quick-action-design.md`

## Global Constraints

- Application ID: `org.banyux.QuickAction`; main binary: `banyux-quick-action`; license: `GPL-3.0-or-later` (`Copyright (C) 2026 Mukutist`, plus MIT notice for `mukutistsh`).
- Zero `.unwrap()` and zero `.expect()` across all repository production code (`src/**/*.rs`), enforced by automated static scan test.
- Refuse execution when `geteuid() == 0` (`main.rs` root guard).
- Zero permanent background daemons and `0` active recurring GLib polling timers when the launcher window is idle or closed.
- Zero `sh -c` or shell command interpolation from `.desktop` `Exec=` lines, search queries, custom actions, or workflow arguments.
- Symlink-safe `O_NOFOLLOW` component-by-component directory traversal (`openat` + `fchmod` + `fdatasync` + `renameat`), rejecting `/.`, `..`, and symlinked config/search escapes; locale-independent `ENOENT` handling (`QaError::NotFound`).
- Search + ranking latency `< 5 ms` over `500` items on Intel Celeron N4020; bounded file scan defaults `max_depth = 4`, `max_entries = 4_000`, skipping hidden dotdirs.
- Palette colors: outer `#0B1220`, border `#1E293B` / `#334155`, surface `#111827`, input `#0F172A`, selected row `#273449` + `#38BDF8`, primary `#2563EB`.
- Do not merge into `main` or push to remote without explicit user permission.

## Review Focus

1. **XDG `.desktop` Override Shadowing & Complex `Exec=` Quoting:** When `~/.local/share/applications/foo.desktop` has `Hidden=true` or `NoDisplay=true`, `/usr/share/applications/foo.desktop` with the same Desktop File ID MUST stay hidden (not resurface from lower-priority dirs), and `Exec=` lines with quoted paths containing spaces, `%%` escapes, and `%u`/`%F`/`%i`/`%c`/`%k` codes must tokenize cleanly without shell splitting bugs (pinned in **Task 2**).
2. **Symlink Escape, `/.` Dot-Segment Bypass & Locale-Dependent `ENOENT`:** Symlinked subtrees inside `~/Documents` (e.g. symlink to `/etc`) or symlinked `~/.config/banyux/quick-action/.` paths must never be traversed or overwritten, and missing XDG dirs in non-English (`id_ID`) GTK4 locales must map via `errno == ENOENT` to `QaError::NotFound` rather than English string matching (pinned in **Task 4** & **Task 5**).
3. **Honest Quick-Settings vs Settings-Page Reporting & Disruptive Action Confirmation:** Actions that open a settings app when `powerprofilesctl` is missing must report `ExecutionOutcome::OpenedSettingsPage` (never `AppliedDirectly`), and `sys.reboot`/`sys.shutdown`/`sys.logout` must fail closed (`QaError::ConfirmationRequired`) if dispatched with `confirmed == false` (pinned in **Task 3**).
4. **GNOME `<Alt>space` Window-Menu Conflict Detection:** `--register-shortcut` must detect when `<Alt>space` is bound in `org.gnome.desktop.wm.keybindings activate-window-menu` and refuse silent clobbering unless `--force` or a non-conflicting accelerator (e.g. `<Ctrl><Alt>space`) is chosen, and must never claim automatic global keybinding succeeded on unsupported compositors (pinned in **Task 6**).
5. **Orphan Multi-Language Child Processes on Workflow Cancel/Timeout:** Cancelling or timing out a running `.mkti` workflow (`@sh` sleeping child / `@python` loop) must terminate the entire spawned POSIX process group via `libc::killpg(pgid, SIGTERM)` → `SIGKILL` without killing the GTK4 parent process or leaving `<defunct>` zombies (pinned in **Task 7**).

---

### Task 1 (Milestone 1): Core Model, Safe I/O & Native GTK4 Floating Launcher UI

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/error.rs`, `src/fs_safe.rs`, `src/model.rs`, `src/app.rs`, `src/ui/mod.rs`, `src/ui/icons.rs`, `src/ui/result_row.rs`, `src/ui/confirm_dialog.rs`, `src/ui/feedback_drawer.rs`, `src/ui/launcher.rs`, `resources/style.css`
- Test: `tests/gtk_ui_lifecycle_tests.rs`

**Interfaces:**
- Produces:
  - `QaError` (`Io`, `NotFound`, `PermissionDenied`, `SafetyViolation`, `Validation`, `ConfirmationRequired`, `Unsupported`, `ExecutionFailed`, `Cancelled`)
  - `fs_safe::{sanitize_text, open_dir_nofollow, read_regular_file_nofollow, write_regular_file_atomic}`
  - `model::{ActionId, ActionCategory, Availability, ConfirmationPolicy, ActionPayload, ActionItem, ExecutionOutcome}`
  - `ui::launcher::{LauncherWindow, build_mock_seed_items, active_idle_timer_count}`
  - `app::{run_cli_or_gui, CliCommand, parse_cli_args, is_running_as_root}`

- [ ] **Step 1: Write `Cargo.toml`, stub types, and failing Xvfb UI & CLI flag tests in `tests/gtk_ui_lifecycle_tests.rs`**
  - Assert `is_running_as_root(0) == true` and `is_running_as_root(1000) == false`.
  - Assert `parse_cli_args` parses `--toggle`, `--query "fire"`, `--search-cli "term" --json`, `--register-shortcut`, and `--doctor`.
  - Under Xvfb (`harness = false` or GTK test init), instantiate `LauncherWindow` with mock items, verify `680` width class `.banyux-launcher-window`, verify search entry focus, arrow-key `Down`/`Up` selection index transitions, `Tab` category cycling across all `8` filter pills (`All` + `7` `ActionCategory` variants), empty-state visibility on unmatched query `"zzzz_no_match_999"`, confirmation modal trigger on `ConfirmationPolicy::Required`, and `active_idle_timer_count() == 0`.
- [ ] **Step 2: Run test to verify RED**
  - Run: `xvfb-run -a cargo test --test gtk_ui_lifecycle_tests`
  - Expected: FAIL (unimplemented UI / CLI functions).
- [ ] **Step 3: Implement `error.rs`, `fs_safe.rs`, `model.rs`, `resources/style.css`, `ui/*`, `app.rs`, and `main.rs`**
  - Use `ApplicationFlags::HANDLES_COMMAND_LINE` in `app.rs` so `--toggle` hides an already-visible window (or presents it) and `--query <TEXT>` populates the search entry.
  - Embed BANYUX Stitch colors (`#0B1220`, `#111827`, `#0F172A`, `#273449`, `#38BDF8`, `#2563EB`) in `resources/style.css`.
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `xvfb-run -a cargo test --test gtk_ui_lifecycle_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 1**
  - `git commit -m "feat(ui): implement Milestone 1 native GTK4 floating launcher, keyboard nav, and CLI lifecycle"`

---

### Task 2 (Milestone 2): Deterministic Search Engine & XDG Application Provider

**Files:**
- Create: `src/search/mod.rs`, `src/search/query.rs`, `src/search/ranking.rs`, `src/search/engine.rs`, `src/providers/mod.rs`, `src/providers/applications.rs`, `src/execution/mod.rs`, `src/execution/desktop_exec.rs`
- Modify: `src/lib.rs`, `src/app.rs`, `src/ui/launcher.rs`
- Test: `tests/search_and_ranking_tests.rs`, `tests/desktop_and_providers_tests.rs`

**Interfaces:**
- Consumes: `ActionItem`, `ActionCategory`, `Availability`, `ActionPayload`, `QaError`, `fs_safe::sanitize_text`
- Produces:
  - `search::query::{ParsedQuery, parse_query(raw: &str) -> ParsedQuery}` (parses `app:`, `file:`, `dir:`, `sys:`, `set:`, `custom:`, `wf:` prefixes + normalized tokens)
  - `search::ranking::{MatchTier, ScoredItem, score_item(item: &ActionItem, query: &ParsedQuery, favs: &BTreeSet<String>, recents: &RecentBoostMap) -> Option<ScoredItem>}`
  - `search::engine::SearchEngine` (`set_items`, `search(&self, raw_query: &str, category_override: Option<ActionCategory>, limit: usize) -> Vec<ScoredItem>`)
  - `providers::applications::discover_applications(xdg_dirs: &[PathBuf], current_desktop: Option<&str>, path_env: Option<&OsStr>) -> Vec<ActionItem>`
  - `execution::desktop_exec::parse_desktop_exec(exec_raw: &str, name: &str, icon: Option<&str>, desktop_path: &Path) -> Result<(String, Vec<String>), QaError>`

- [ ] **Step 1: Write failing unit & integration tests in `tests/search_and_ranking_tests.rs` and `tests/desktop_and_providers_tests.rs`**
  - Verify deterministic tier order: `ExactTitle > PrefixTitle > StrongTitleWordBoundary > KeywordMatch > DescriptionMatch`, plus favorite & recent tie-breakers, and category prefix filtering (`app:fire`, `wf:port`).
  - **Review Focus #1 test:** Verify user override `~/.local/share/applications/org.mozilla.firefox.desktop` with `Hidden=true` or `NoDisplay=true` shadows `/usr/share/applications/org.mozilla.firefox.desktop` completely; verify `OnlyShowIn=KDE;` hides on `GNOME`; verify `TryExec=/nonexistent/bin` marks or filters missing executables; verify `parse_desktop_exec` handles `"\"/opt/My App/run\" --title %c %i %u %F %% --flag"` into exact `(program, args)` with zero shell invocation and rejects unbalanced quotes or control chars.
  - Verify `--search-cli` outputs deterministic headless results in plain text and `--json`.
- [ ] **Step 2: Run tests to verify RED**
  - Run: `cargo test --test search_and_ranking_tests --test desktop_and_providers_tests`
  - Expected: FAIL.
- [ ] **Step 3: Implement `search/*`, `providers/applications.rs`, `execution/desktop_exec.rs`, and wire async off-thread app discovery + `--search-cli` into `app.rs` & `launcher.rs`**
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `cargo test --test search_and_ranking_tests --test desktop_and_providers_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 2**
  - `git commit -m "feat(apps): implement Milestone 2 deterministic search engine, XDG app discovery, and safe Exec parser"`

---

### Task 3 (Milestone 3): System Action Registry, Quick Settings & Validated Dispatcher

**Files:**
- Create: `src/providers/system_actions.rs`, `src/providers/quick_settings.rs`, `src/integration/mod.rs`, `src/integration/desktop_env.rs`
- Modify: `src/providers/mod.rs`, `src/execution/mod.rs`, `src/ui/launcher.rs`
- Test: `tests/desktop_and_providers_tests.rs` (expand with system & quick-settings tests)

**Interfaces:**
- Consumes: `ActionItem`, `ActionPayload`, `ConfirmationPolicy`, `ExecutionOutcome`, `QaError`
- Produces:
  - `integration::desktop_env::{DesktopEnvironment, SessionProbe, probe_session_tools(path_env: Option<&OsStr>, env_map: &BTreeMap<String, String>) -> SessionProbe}`
  - `providers::system_actions::build_system_actions(probe: &SessionProbe) -> Vec<ActionItem>` (`sys.lock-screen`, `sys.logout`, `sys.reboot`, `sys.shutdown`, `sys.open-terminal`, `sys.open-file-manager`, `sys.banyux-control-center`, `sys.banyux-system-tuner`)
  - `providers::quick_settings::build_quick_settings_actions(probe: &SessionProbe) -> Vec<ActionItem>` (`set.power-balanced`, `set.power-saver`, `set.power-performance`, `set.wifi`, `set.bluetooth`, `set.sound`, `set.display`, `set.appearance`)
  - `execution::Dispatcher::execute_item(item: &ActionItem, confirmed: bool, dry_run: bool) -> Result<ExecutionOutcome, QaError>`

- [ ] **Step 1: Write failing tests for System Actions, Quick Settings & Confirmation Gate**
  - **Review Focus #3 test:** Assert `sys.reboot`, `sys.shutdown`, and `sys.logout` return `Err(QaError::ConfirmationRequired(_))` when `confirmed == false`, and succeed in `dry_run == true` when `confirmed == true`.
  - Assert that when `powerprofilesctl` is absent from synthetic `PATH`, `set.power-balanced` is either `Unavailable` or clearly marked `OpenedSettingsPage` (when `banyux-control-center` / `gnome-control-center` is present), NEVER claiming `AppliedDirectly`; and `set.wifi` / `set.bluetooth` / `set.sound` / `set.display` return `OpenedSettingsPage` when backed by a settings app or `Unavailable` when none exists.
- [ ] **Step 2: Run tests to verify RED**
  - Run: `cargo test --test desktop_and_providers_tests`
  - Expected: FAIL.
- [ ] **Step 3: Implement `desktop_env.rs`, `system_actions.rs`, `quick_settings.rs`, and `execution::Dispatcher` + wire confirmation modal & feedback drawer in `launcher.rs`**
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `cargo test --test desktop_and_providers_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 3**
  - `git commit -m "feat(actions): implement Milestone 3 system action registry, honest quick settings, and confirmation dispatcher"`

---

### Task 4 (Milestone 4): Bounded `O_NOFOLLOW` File & Folder Search Provider

**Files:**
- Create: `src/providers/files.rs`
- Modify: `src/providers/mod.rs`, `src/execution/mod.rs`, `src/ui/launcher.rs`
- Test: `tests/filesystem_search_tests.rs`

**Interfaces:**
- Consumes: `ActionItem`, `ActionCategory`, `ActionPayload`, `fs_safe::sanitize_text`
- Produces:
  - `providers::files::{FileSearchConfig, scan_user_files_and_folders(cfg: &FileSearchConfig, cancel_flag: Option<&AtomicBool>) -> Vec<ActionItem>}`
  - Default roots resolver (`Desktop`, `Documents`, `Downloads`, `Projects` under user home), `max_depth = 4`, `max_entries = 4_000`, `include_hidden = false`.

- [ ] **Step 1: Write failing filesystem search & containment tests in `tests/filesystem_search_tests.rs`**
  - Verify files (`report.pdf` -> `ActionCategory::File`) and directories (`Projects/banyux` -> `ActionCategory::Folder`) are discovered within `max_depth` and `max_entries`.
  - **Review Focus #2 test:** Plant a symlink directory `Documents/escape_link -> /etc` and a symlink file `Documents/passwd_link -> /etc/passwd`, plus hidden directory `Documents/.ssh/id_ed25519` and unreadable `0o000` directory; assert symlinks and hidden dotdirs are NEVER traversed or indexed, and permission errors do not abort the scan.
- [ ] **Step 2: Run test to verify RED**
  - Run: `cargo test --test filesystem_search_tests`
  - Expected: FAIL.
- [ ] **Step 3: Implement `providers/files.rs` and `File`/`Folder` URI/path open handlers in `execution/mod.rs` (`gio::AppInfo::launch_default_for_uri` / `xdg-open` argv without shell) + off-thread background scan in `launcher.rs`**
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `cargo test --test filesystem_search_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 4**
  - `git commit -m "feat(files): implement Milestone 4 bounded symlink-safe file and folder search"`

---

### Task 5 (Milestone 5): Versioned Configuration, Custom Actions, Favorites & Recent History

**Files:**
- Create: `src/config/mod.rs`, `src/history/mod.rs`, `src/providers/custom_actions.rs`
- Modify: `src/lib.rs`, `src/providers/mod.rs`, `src/execution/mod.rs`, `src/ui/launcher.rs`
- Test: `tests/config_and_custom_actions_tests.rs`, `tests/security_adversarial_tests.rs`

**Interfaces:**
- Consumes: `fs_safe::{open_dir_nofollow, read_regular_file_nofollow, write_regular_file_atomic}`, `QaError`, `ActionItem`
- Produces:
  - `config::{QaPaths, AppConfig, CustomActionSpec, RegisteredWorkflowSpec, ThemePreference, load_config(paths: &QaPaths) -> Result<AppConfig, QaError>, save_config(paths: &QaPaths, cfg: &AppConfig) -> Result<(), QaError>}`
  - `history::{UsageHistory, load_history(paths: &QaPaths) -> UsageHistory, record_execution(paths: &QaPaths, action_id: &str) -> Result<UsageHistory, QaError>}`
  - `providers::custom_actions::{validate_custom_action(spec: &CustomActionSpec, path_env: Option<&OsStr>) -> Result<(), QaError>, build_custom_actions(specs: &[CustomActionSpec], path_env: Option<&OsStr>) -> Vec<ActionItem>}`

- [ ] **Step 1: Write failing config, history, custom-action & adversarial security tests**
  - Verify round-trip atomic `0600` persistence of `config.json` (`schema_version = 1`), graceful fallback to defaults with `.corrupt` backup on malformed JSON, favorites toggle (`Ctrl+D`), and bounded `history.json` (`max 50` entries) boosting recent items in `SearchEngine`.
  - **Review Focus #2 & Security tests (`tests/security_adversarial_tests.rs`):** Reject `CustomActionSpec` with `sudo`/`pkexec`/`su`/`sh -c`, relative `..` `working_dir`, NUL bytes, or empty executable; verify symlinked `~/.config/banyux/quick-action` and `/tmp/.../sym/.` dot-segment paths raise `QaError::SafetyViolation`; verify missing config dir returns clean defaults via `QaError::NotFound` (`ENOENT`).
- [ ] **Step 2: Run tests to verify RED**
  - Run: `cargo test --test config_and_custom_actions_tests --test security_adversarial_tests`
  - Expected: FAIL.
- [ ] **Step 3: Implement `config/mod.rs`, `history/mod.rs`, `providers/custom_actions.rs`, and wire `Ctrl+D` favorite toggling + history recording into `launcher.rs`**
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `cargo test --test config_and_custom_actions_tests --test security_adversarial_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 5**
  - `git commit -m "feat(config): implement Milestone 5 atomic config, validated custom actions, favorites, and history"`

---

### Task 6 (Milestone 6): Desktop Shortcut Integration, Icons, Launcher & Native Installer

**Files:**
- Create: `src/integration/shortcuts.rs`, `resources/desktop/org.banyux.QuickAction.desktop`, `resources/icons/hicolor/scalable/apps/org.banyux.QuickAction.svg` (+ `16..512` PNGs), `scripts/install.sh`, `scripts/uninstall.sh`
- Modify: `src/integration/mod.rs`, `src/app.rs`
- Test: `tests/desktop_and_providers_tests.rs` (shortcut conflict & installer tests)

**Interfaces:**
- Consumes: `SessionProbe`, `AppConfig`, `QaError`
- Produces:
  - `integration::shortcuts::{ShortcutRegistrationPlan, ShortcutStatus, evaluate_shortcut_registration(accelerator: &str, probe: &SessionProbe, wm_menu_binding: Option<&str>, force: bool) -> ShortcutStatus, render_manual_shortcut_guide(accelerator: &str, desktop: DesktopEnvironment) -> String, register_gnome_shortcut(accelerator: &str, command: &str, force: bool) -> Result<ShortcutStatus, QaError>}`

- [ ] **Step 1: Write failing shortcut conflict, fallback guide & installer tests**
  - **Review Focus #4 test:** Assert that when `accelerator == "<Alt>space"` and `wm_menu_binding == Some("['<Alt>space']")` with `force == false`, `evaluate_shortcut_registration` returns `ShortcutStatus::ConflictDetected { conflicting_key: ... }` instead of overwriting window-manager shortcuts; assert unsupported compositors (`Hyprland`, `Sway`, `KDE`, `Unknown`) return `ShortcutStatus::ManualSetupRequired { instructions }` with copy-pasteable config lines and NEVER claim automatic registration succeeded.
  - Verify `scripts/install.sh --prefix <temp>` installs binary, `.desktop`, and all `8` PNG + SVG icons cleanly and `scripts/uninstall.sh --prefix <temp>` removes them while preserving `~/.config/banyux/quick-action`.
- [ ] **Step 2: Run tests to verify RED**
  - Run: `cargo test --test desktop_and_providers_tests`
  - Expected: FAIL.
- [ ] **Step 3: Implement `integration/shortcuts.rs`, generate crisp BANYUX cyan/blue icon assets (`16x16`..`512x512` PNG + SVG), `.desktop` template, `scripts/install.sh`, `scripts/uninstall.sh`, and wire `--register-shortcut` / `--doctor`**
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `cargo test --test desktop_and_providers_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 6**
  - `git commit -m "feat(desktop): implement Milestone 6 honest shortcut integration, desktop assets, and installer"`

---

### Task 7 (Milestone 7): Embedded MukutistSh Workflow Engine, Precompiled OS `.mkti` Pack & `killpg` Cancellation

**Files:**
- Create: `src/providers/workflows.rs`, `src/execution/process_runner.rs`, `src/execution/mukutistsh_runner.rs`, `resources/workflows/system_snapshot.mkti`, `resources/workflows/listening_ports.mkti`, `resources/workflows/home_storage_brief.mkti`, `resources/workflows/banyux_ecosystem_bridge.mkti`, `scripts/precompile-workflows.sh`
- Modify: `src/providers/mod.rs`, `src/execution/mod.rs`, `src/app.rs`, `src/ui/launcher.rs`, `scripts/install.sh`, `scripts/uninstall.sh`
- Test: `tests/workflow_mukutistsh_tests.rs`

**Interfaces:**
- Consumes: `mukutistsh::{script, runtime}`, `RegisteredWorkflowSpec`, `QaPaths`, `QaError`
- Produces:
  - `providers::workflows::{discover_approved_workflows(paths: &QaPaths, cfg: &AppConfig, path_env: Option<&OsStr>) -> Vec<ActionItem>}`
  - `execution::mukutistsh_runner::{execute_workflow_isolated_entry(workflow_path: &Path, precompiled_dir: Option<&Path>, args: &[String], timeout_secs: u64) -> Result<String, QaError>}`
  - `execution::process_runner::{WorkflowHandle, spawn_cancellable_workflow(workflow_id: &str, workflow_path: &Path, precompiled_dir: Option<&Path>, args: &[String], timeout_secs: u64) -> Result<WorkflowHandle, QaError>}` (`WorkflowHandle::cancel(&self)` sends `libc::killpg(pgid, libc::SIGTERM)` then `SIGKILL` if needed and reaps child).

- [ ] **Step 1: Write failing MukutistSh workflow discovery, execution, precompiled binary, security & cancellation tests in `tests/workflow_mukutistsh_tests.rs`**
  - Verify all 4 built-in OS `.mkti` workflows (`system_snapshot.mkti` `@c+@python`, `listening_ports.mkti` `@go+@sh`, `home_storage_brief.mkti` `@cpp+@sql`, `banyux_ecosystem_bridge.mkti` `@sh+@rust`) parse, validate, precompile via `scripts/precompile-workflows.sh`, and execute end-to-end, even when `PATH` has `gcc`, `g++`, `go`, and `rustc` stripped (proving target Linux portability without compilers!).
  - Verify that when `sqlite3` is absent from synthetic `PATH`, `home_storage_brief.mkti` is honestly marked `Availability::Unavailable { reason: "Missing runtime: sqlite3" }` while `listening_ports.mkti` and `banyux_ecosystem_bridge.mkti` remain `Availability::Available`.
  - Verify world-writable (`0o666`), symlinked, unapproved directory, or SHA-256-mismatched `.mkti` files are rejected with `QaError::SafetyViolation`.
  - **Review Focus #5 test:** Launch a test `.mkti` workflow whose `@sh` block spawns a `sleep 30` child, call `handle.cancel()` after `150 ms`, and assert the workflow terminates within `< 1 s` with `ExecutionOutcome::Cancelled` and leaves `0` surviving child processes in that process group.
- [ ] **Step 2: Run test to verify RED**
  - Run: `cargo test --test workflow_mukutistsh_tests`
  - Expected: FAIL.
- [ ] **Step 3: Implement `workflows.rs`, `mukutistsh_runner.rs`, `process_runner.rs` (`setsid` + `killpg`), the 4 OS `.mkti` workflows, `scripts/precompile-workflows.sh`, and wire live cancellable execution into `launcher.rs` & `feedback_drawer.rs`**
- [ ] **Step 4: Run tests & clippy to verify GREEN**
  - Run: `cargo test --test workflow_mukutistsh_tests` and `cargo clippy --all-targets -- -D warnings`
  - Expected: PASS with `0` warnings.
- [ ] **Step 5: Commit Milestone 7**
  - `git commit -m "feat(workflows): implement Milestone 7 embedded MukutistSh runner, precompiled OS .mkti pack, and killpg cancellation"`

---

### Task 8 (Milestone 8): Performance Benchmarks, Documentation, `.deb` / `.tar.gz` Packaging & Final Security Audit

**Files:**
- Create: `scripts/build-deb.sh`, `scripts/build-release-assets.sh`, `packaging/debian/copyright`, `packaging/release/INSTALL.md`, `packaging/release/RELEASE_NOTES_v0.1.0.md`, `.github/workflows/release.yml`, `docs/architecture.md`, `docs/action_registry.md`, `docs/security.md`, `docs/configuration.md`, `docs/installation.md`, `README.md`, `docs/superpowers/reports/2026-12-07-banyux-quick-action-final-report.md`
- Test: `tests/performance_budget_tests.rs`

**Interfaces:**
- Consumes: Complete `banyux-quick-action` crate, `scripts/precompile-workflows.sh`, `scripts/install.sh`, `scripts/uninstall.sh`
- Produces: Verified `.deb` (`banyux-quick-action_0.1.0_amd64.deb`), `.tar.gz` (`banyux-quick-action-linux-amd64.tar.gz`), `SHA256SUMS`, complete user/developer documentation, and Celeron N4020 benchmark report.

- [ ] **Step 1: Write failing static quality, overhead & `.deb` packaging tests in `tests/performance_budget_tests.rs`**
  - Statically scan every `src/**/*.rs` file asserting `0` `.unwrap()`, `0` `.expect()`, and `0` hardcoded `"/home/"` literals.
  - Benchmark `SearchEngine::search` across `600` synthetic actions asserting `< 5 ms` median latency on host Celeron N4020, bounded `500`-file scan `< 80 ms`, and `active_idle_timer_count() == 0`.
  - Run `scripts/build-release-assets.sh` into a temp dir and assert `banyux-quick-action_0.1.0_amd64.deb` passes `ar`/`tar` `root:root` ownership, `md5sums`, zero `/home/` strings in ELF binaries, bundles all 4 `.mkti` workflows + precompiled ELF blocks, and `SHA256SUMS` verifies `OK`.
- [ ] **Step 2: Run test to verify RED**
  - Run: `cargo test --test performance_budget_tests`
  - Expected: FAIL (packaging scripts & docs not yet created).
- [ ] **Step 3: Implement `scripts/build-deb.sh`, `scripts/build-release-assets.sh`, `.github/workflows/release.yml`, `packaging/*`, `docs/*.md`, `README.md`, and measure real `--release` performance on Celeron N4020**
- [ ] **Step 4: Run full workspace test suite, Xvfb GTK4 tests, `cargo fmt --check`, and `cargo clippy -- -D warnings`, then run independent `pro` security & code review**
  - Run: `cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test` and `xvfb-run -a cargo test --test gtk_ui_lifecycle_tests`
  - Expected: `100%` PASS, `0` warnings.
- [ ] **Step 5: Commit Milestone 8 & Final Report**
  - `git commit -m "feat(release): complete Milestone 8 benchmarks, docs, deb packaging, and final audit"`
