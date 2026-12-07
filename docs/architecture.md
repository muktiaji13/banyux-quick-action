# BANYUX Quick Action — Architecture

## 1. Component Overview

`banyux-quick-action` separates UI presentation, deterministic search/ranking, action discovery providers, and validated execution:

1. **UI Layer (`src/ui/`):** Compact `680×440 px` floating GTK4 command palette (`launcher.rs`, `result_row.rs`, `confirm_dialog.rs`, `feedback_drawer.rs`, `icons.rs`) styled via `resources/style.css`. Runs zero recurring timers when idle.
2. **Search & Ranking (`src/search/`):**
   - `query.rs`: Parses category prefixes (`app:`, `file:`, `dir:`, `sys:`, `set:`, `custom:`, `wf:`) and normalizes whitespace-separated lowercase tokens.
   - `ranking.rs` & `engine.rs`: Pre-lowercases indexed items once on load (`PrecomputedItem`) and ranks matches deterministically (`ExactTitle > PrefixTitle > WordBoundaryTitle > SubstringTitle > KeywordMatch > DescriptionMatch`) with bounded Favorite (`+500`) and Recent (`+1..+280`) bonuses in `< 1 ms` for `600` items.
3. **Providers (`src/providers/`):**
   - `applications.rs`: XDG Desktop Entry Spec discovery across `$XDG_DATA_HOME` and `$XDG_DATA_DIRS` with Desktop File ID shadowing.
   - `files.rs`: Off-thread bounded `O_NOFOLLOW` user directory scanner.
   - `system_actions.rs` & `quick_settings.rs`: Explicit system & settings actions probed via `integration/desktop_env.rs`.
   - `custom_actions.rs`: Validated user-defined `argv` entries from `config.json`.
   - `workflows.rs`: Built-in and allowlisted `.mkti` workflows gated by `mukutistsh` runtime availability and precompiled ELF block checks.
4. **Execution (`src/execution/`):**
   - `Dispatcher`: Enforces `Availability::Available` and `ConfirmationPolicy::Required` before spawning structured `Command::new(program).args(args)` processes (zero shell interpolation).
   - `mukutistsh_runner.rs` & `process_runner.rs`: Runs `.mkti` workflows inside an isolated `setsid()` POSIX session (`--run-workflow-internal`) so `[Cancel]` or timeout cleanly terminates the entire multi-language child process tree via `libc::killpg`.
