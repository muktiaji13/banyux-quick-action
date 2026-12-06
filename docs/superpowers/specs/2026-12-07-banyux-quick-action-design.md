# BANYUX Quick Action — Architecture, Security Model & MVP Design Specification

- **Project Name:** BANYUX Quick Action (`banyux-quick-action`, App ID `org.banyux.QuickAction`)
- **Target Repository:** `/home/mukti/Projects/SO/banyux-quick-action` (standalone repository in the BANYUX OS suite)
- **License:** `GPL-3.0-or-later` (`Copyright (C) 2026 Mukutist`; links `mukutistsh = "0.1.0"` from crates.io under MIT)
- **Primary Stack:** Native Rust (Edition 2021, stable toolchain, zero `.unwrap()`/`.expect()` in repository production code) + GTK4 (`v4_10`) + Embedded `mukutistsh = "0.1.0"` Polyglot Workflow Engine
- **Target Hardware Baseline:** Intel Celeron N4020 (2C/2T, Intel UHD Graphics 600, 4–8 GB RAM, Ubuntu 24.04 LTS / BANYUX OS & standard Linux desktops)

---

## 1. Intent & Why

BANYUX OS already provides deep system management via **BANYUX Control Center** (`banyux-control-center`) and hardware-aware tuning via **BANYUX System Tuner** (`banyux-tuner`). Users still need a single, instant, keyboard-first desktop entry point (`Alt+Space`) to launch applications, open user files/folders, trigger everyday OS/settings actions, run personal shortcuts, and execute multi-language OS automation workflows—without opening menus or terminals, and without running a permanent background daemon.

The owner chose **Option A (Integrated Hybrid Architecture)**: a native Rust + GTK4 launcher core for instant `< 5 ms` keystroke response and zero idle footprint, paired with the **`mukutistsh = "0.1.0"`** crate (published on crates.io) and a curated pack of OS-focused `.mkti` polyglot workflows (`@c`, `@cpp`, `@go`, `@rust`, `@sh`, `@python`, `@sql`) so the package installs cleanly onto any Linux distribution via `.deb` or `.tar.gz` without requiring a separate `mksh` installation.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
1. **Instant Keyboard-First UX:** Compact floating GTK4 command palette (`680×440 px`) styled in the exact BANYUX Control Center Stitch dark-slate & sky-cyan visual language (`#0B1220` / `#111827` / `#38BDF8` / `#2563EB`), full keyboard operation (`Up`/`Down`, `PageUp`/`PageDown`, `Tab` category filter, `Enter` execute, `Ctrl+D` toggle favorite, `Escape` dismiss).
2. **Zero Permanent Background Daemon:** Process runs on-demand when invoked (`banyux-quick-action`, `banyux-quick-action --toggle`, or `banyux-quick-action --query "<text>"`) and exits cleanly after launching a target action or upon `Escape`, consuming **`0 MB` RAM and `0%` CPU when closed**.
3. **Unified Deterministic Search Across 7 Action Categories:** `Application`, `File`, `Folder`, `System`, `Settings`, `Custom`, and `Workflow`, with prefix/keyword/category filtering (`app:`, `file:`, `dir:`, `sys:`, `set:`, `custom:`, `wf:`), favorites, and recent-usage boost.
4. **Standards-Compliant & Safe Execution:** Direct `Command::new(program).args(validated_args)` process spawning (strictly zero `sh -c` interpolation), XDG Desktop Entry Spec field-code handling (`%f`, `%F`, `%u`, `%U`, `%i`, `%c`, `%k`), `gio::AppInfo::launch_default_for_uri` / `xdg-open` for files & folders, explicit confirmation modal for disruptive actions (`Logout`, `Reboot`, `Shutdown`), and honest result states (`AppliedDirectly`, `OpenedSettingsPage`, `CompletedWithOutput`, `Cancelled`, `Unavailable`, `Failed`).
5. **OS-Focused Polyglot MukutistSh Workflows:** Built-in `.mkti` workflows combining OS-level languages (**C, C++, Go, Rust, POSIX Shell, Python 3, SQLite**) executed in an isolated POSIX process group (`setsid`/`killpg`) via embedded `mukutistsh`, with C/C++/Go/Rust blocks **precompiled during package build** so end-user Linux machines do not need `gcc`, `g++`, `go`, or `rustc` installed.
6. **Portable Multi-Distro Packaging:** Native `.deb` (`banyux-quick-action_0.1.0_amd64.deb`) for BANYUX OS / Ubuntu 24.04+ / Debian 13+ / Mint 22+ and portable `.tar.gz` (`install.sh` / `uninstall.sh` supporting `/usr` and `--user` `~/.local`) for Arch, Fedora, openSUSE, etc.

### Non-Goals (MVP)
- Permanent background file-indexing daemon or `inotify` watcher across `/home`.
- Machine-learning or fuzzy trigram database ranking.
- Replacing the window manager panel/dock or acting as a root privilege-escalation wrapper.
- Arbitrary inline shell command execution (`> rm -rf ...`) from the search bar.

### Anti-Goals (Failure Conditions Even If Technically Working)
- Introducing Electron, Tauri/WebView, or a browser runtime.
- Spawning subprocesses (`python3`, `sh`, `find`) on every keystroke on the GTK main thread.
- Auto-discovering and executing unapproved `.mkti` files from arbitrary folders (e.g., `~/Downloads`).
- Claiming `Alt+Space` global shortcut registration succeeded on desktop environments/Wayland compositors where registration is unsupported or unverified.
- Claiming an action "changed Wi-Fi/Bluetooth" when it actually only opened a settings panel.

---

## 3. Approaches Considered

| Approach | Description | Trade-offs | Decision |
|---|---|---|---|
| **Option A: Integrated Hybrid (Rust/GTK4 Core + Embedded `mukutistsh` Crate + Built-in Precompiled OS `.mkti` Pack)** | Core UI, search, XDG discovery, bounded `O_NOFOLLOW` file scan, and safe action dispatcher are 100% native Rust/GTK4. `mukutistsh = "0.1.0"` is linked from crates.io to validate and execute registered `.mkti` workflows, shipping precompiled `@c`/`@cpp`/`@go`/`@rust` binaries alongside `@sh`/`@python`/`@sql` blocks. | `+1.5–2 MiB` binary size vs pure Rust, in exchange for zero external `mksh` install requirement, genuine polyglot OS showcase, and `< 5 ms` native Rust search speed. | **Selected by Owner** |
| **Option B: Pure Rust/GTK4 + External `mksh` Subprocess Only** | Links only `gtk4` and `libc`; shells out to `mksh` only if separately installed on `PATH`. | Smallest binary (`~2.5 MiB`), but `.mkti` workflows do nothing on standard Linux installs without manually installing `mukutistsh`, making the project 99% single-language Rust. | Rejected |
| **Option C: Rust/GTK4 + Fixed `mksh bundle` Companion Executables Only** | Compiles fixed `.mkti` scripts into standalone companion ELF binaries at build time without embedding `mukutistsh`. | Works for fixed built-in scripts, but users cannot register or run their own `.mkti` workflows in `~/.config/banyux/quick-action/` without installing `mksh` separately. | Rejected |

---

## 4. OS-Focused Language Roles in BANYUX Quick Action

To keep the launcher genuinely multi-language around **OS & desktop systems work** without dragging in heavy web/enterprise runtimes (`node`, `php`, `pwsh`), Quick Action uses a deliberate 2-tier language split:

### Tier 1 — Always-Instant Native Core (Rust)
- **Rust (`gtk4`, `libc`, `serde`, `serde_json`, `sha2`, `mukutistsh`):** Window lifecycle, CSS styling, keyboard navigation, deterministic search & ranking, XDG `.desktop` parser & launcher, `O_NOFOLLOW` bounded file/folder scanner, system/settings/custom dispatchers, config & usage history persistence.

### Tier 2 — Built-in Approved OS `.mkti` Workflows (`/usr/share/banyux-quick-action/workflows/` or `~/.local/share/...`)
Each built-in workflow is a **single canonical `.mkti` file** validated via SHA-256 and gated honestly by `mukutistsh::runtime::resolver`:

1. **`wf.os.health-snapshot` (`system_snapshot.mkti` — `@c` + `@python`):**
   - `@c` block calls Linux `sysinfo(2)` and `statvfs(3)` directly for zero-overhead kernel uptime, load averages, RAM/swap free ratios, and `/` disk headroom, emitting JSON via `mukti_emit_raw(...)` (**precompiled ELF shipped in package — no `gcc` required on target OS**).
   - `@python` block formats a concise diagnostic summary + JSON payload displayed in Quick Action's execution feedback drawer (`python3` is preinstalled on Ubuntu/BANYUX/Debian/Fedora and listed in `.deb` `Recommends:`).
2. **`wf.os.port-inspector` (`listening_ports.mkti` — `@go` + `@sh`):**
   - `@go` block parses `/proc/net/tcp`, `/proc/net/tcp6`, and `/proc/net/udp` directly in native Go (**precompiled ELF shipped in package — no `go` toolchain required on target OS**) to list active local listening ports cleanly without root.
   - `@sh` block enriches desktop hostname/interface context and emits structured summary lines (requires only POSIX `/bin/sh` — runs on 100% of Linux installations).
3. **`wf.os.storage-audit` (`home_storage_brief.mkti` — `@cpp` + `@sql`):**
   - `@cpp` block scans top-level XDG user directories (`Downloads`, `.cache`, `.local/share/Trash`) safely with `lstat` (`O_NOFOLLOW` semantics, bounded depth, **precompiled ELF — no `g++` required on target OS**).
   - `@sql` block aggregates byte totals and records a lightweight timestamped snapshot in `~/.local/share/banyux/quick-action/workflow_audit.db` (`sqlite3` is listed in `.deb` `Recommends:`; if `sqlite3` is absent on a minimal system, `mukutistsh::runtime::resolver` marks this workflow `Unavailable (Missing runtime: sqlite3)` cleanly without failing the launcher).
4. **`wf.os.tuner-status` (`banyux_ecosystem_bridge.mkti` — `@sh` + `@rust`):**
   - `@sh` detects installed BANYUX ecosystem tools (`banyux-control-center`, `banyux-tuner`).
   - `@rust` (**precompiled ELF — no `rustc` required on target OS**) summarizes `banyux-tuner inspect --json` (or live `/sys/devices/system/cpu/cpufreq` state if `banyux-tuner` is absent; requires only `/bin/sh` — runs on 100% of Linux installations).

---

## 5. User Interface & Visual Identity (BANYUX Stitch Palette)

Matches **BANYUX Control Center** (`resources/style.css`):
- **Floating Command Palette Window:** `680 px` wide, dynamic height up to `460 px`, undecorated/compact headerless dark frame, centered on screen, closes on `Escape` or explicit action completion.
- **Color Tokens (Dark Default + Light Theme Support in Config):**
  - Window / Outer Frame: `#0B1220` with `1px solid #1E293B` border and subtle elevation shadow
  - Main Canvas / Search Input Surface: `#111827` (input box `#0F172A`, focused border `#38BDF8`)
  - Result Row Hover / Selected: Hover `#1F2937`; Selected/Keyboard-Focused `#273449` with `1px solid #38BDF8` accent
  - Primary Accent Buttons: `#2563EB` (hover `#1D4ED8`); Semantic Highlights / Icons: `#38BDF8` (cyan), `#10B981` (emerald success), `#F59E0B` (amber confirm/warning), `#EF4444` (red error/destructive)
  - Typography: `#F9FAFB` primary title, `#9CA3AF` description/path subtitle, `#64748B` keyboard hint badges

### Text Sketch of the Launcher Window
```text
┌──────────────────────────────────────────────────────────────────────┐
│  🔍  Search apps, files, settings, or workflows...        [All ▾]   │
├──────────────────────────────────────────────────────────────────────┤
│  [All] [Apps] [Files] [Folders] [System] [Settings] [Custom] [Flow]  │
├──────────────────────────────────────────────────────────────────────┤
│ ▸ 🖥  BANYUX Control Center                      [App]      ★  ↵    │
│       System health, storage, startup & backup utility               │
│   ⚡  Switch Power Profile: Balanced             [Settings]         │
│       Applies power-profiles-daemon 'balanced' directly              │
│   🧩  OS Health & Disk Snapshot (.mkti C+Py)     [Workflow]         │
│       Runs verified precompiled C sysinfo + Python summary           │
│   📁  Projects                                   [Folder]           │
│       ~/Projects                                                     │
├──────────────────────────────────────────────────────────────────────┤
│  ✓ Ready · 42 apps · 14 system actions · 4 workflows                 │
│  [↑↓] Select  [↵] Execute  [Tab] Category  [Ctrl+D] Favorite [Esc]  │
└──────────────────────────────────────────────────────────────────────┘
```

---

## 6. Module Architecture & Builder Calls Settled

Repository layout at `/home/mukti/Projects/SO/banyux-quick-action`:

```text
banyux-quick-action/
├── Cargo.toml                           # Links gtk4, libc, serde, serde_json, sha2, mukutistsh = "0.1.0"
├── LICENSE                              # GPL-3.0-or-later (+ MIT notice for crates.io mukutistsh)
├── README.md
├── resources/
│   ├── style.css                        # BANYUX Stitch dark/light launcher stylesheet
│   ├── desktop/org.banyux.QuickAction.desktop
│   ├── icons/hicolor/                   # 16..512 PNG + scalable SVG
│   └── workflows/                       # 4 canonical .mkti OS workflows + SHA-256 manifest
├── scripts/
│   ├── precompile-workflows.sh          # Precompiles @c/@cpp/@go/@rust blocks for packaging
│   ├── install.sh / uninstall.sh        # Atomic O_NOFOLLOW installer (/usr or --user ~/.local)
│   ├── build-deb.sh                     # Debian/Ubuntu .deb builder (Recommends: python3, sqlite3)
│   └── build-release-assets.sh          # Builds .deb, .tar.gz, INSTALL.md, SHA256SUMS
├── src/
│   ├── lib.rs
│   ├── main.rs                          # Root guard + CLI (--toggle, --query, --search-cli, --register-shortcut, --doctor, internal workflow worker)
│   ├── app.rs                           # gtk4::Application (HANDLES_COMMAND_LINE for --toggle & --query)
│   ├── error.rs                         # Structured QaError (zero unwrap/expect)
│   ├── fs_safe.rs                       # O_NOFOLLOW openat/renameat/fchmod atomic file I/O
│   ├── model.rs                         # ActionItem, ActionCategory, Availability, ConfirmationPolicy, ExecutionOutcome
│   ├── config/mod.rs                    # Schema v1 (~/.config/banyux/quick-action/config.json)
│   ├── history/mod.rs                   # Bounded recent & usage stats (~/.local/share/banyux/quick-action/history.json)
│   ├── search/{query,ranking,engine}.rs # Deterministic explainable scorer & prefix filter
│   ├── providers/{applications,files,system_actions,quick_settings,custom_actions,workflows}.rs
│   ├── execution/{mod,desktop_exec,process_runner,mukutistsh_runner}.rs
│   ├── integration/{shortcuts,desktop_env}.rs
│   └── ui/{mod,icons,launcher,result_row,confirm_dialog,feedback_drawer}.rs
└── tests/                               # Unit, integration, security, workflow, performance, & Xvfb GTK4 tests
```

### Explicit Engineering Calls Settled After Builder Review
1. **Standalone Dependency & True Process-Group Workflow Cancellation (Builder Call):**
   - `Cargo.toml` pulls `mukutistsh = "0.1.0"` directly from `crates.io` (pinned in `Cargo.lock` so offline local tests and GitHub Actions CI both work with zero relative-path dependencies).
   - Because `mukutistsh::runtime::executor::execute_script` runs synchronously, `process_runner.rs` executes workflows by spawning `current_exe()` with internal flag `--run-workflow-internal <id>` in a dedicated POSIX session/process group (`setsid`). Clicking `[Cancel]` or hitting timeout sends `SIGTERM` → `SIGKILL` via `libc::killpg(pgid, ...)` to cleanly terminate the entire multi-language child tree (`@c`, `@python`, `sqlite3`, `@sh`) without ever affecting the GTK4 UI process.
2. **Canonical `.mkti` Runtime Gating vs Fallback (Builder Call):**
   - Each built-in workflow is a single canonical `.mkti` file (no hidden block-swapping): `@go+@sh` (`listening_ports.mkti`) and `@sh+@rust` (`banyux_ecosystem_bridge.mkti`) require only `/bin/sh` and run on 100% of Linux installs; `@c+@python` and `@cpp+@sql` use `python3` / `sqlite3` (declared in `.deb` `Recommends:`) and otherwise surface an honest `Unavailable (Missing runtime: ...)` badge via `mukutistsh::runtime::resolver`.
3. **CLI Flag Semantics (`--query` vs `--search-cli`) (Builder Call):**
   - `banyux-quick-action --query "<TEXT>"` opens/focuses the GTK4 palette window with `<TEXT>` pre-filled in the search bar (forwarded via `ApplicationFlags::HANDLES_COMMAND_LINE`).
   - `banyux-quick-action --search-cli "<TEXT>" [--json]` runs the decoupled search & ranking engine headlessly to `stdout` without requiring X11/Wayland.

---

## 7. Security Boundaries, Shortcut Strategy & Milestones 0–8

- **Security Invariants:** Refuses `geteuid() == 0`; zero `sh -c` command interpolation anywhere; `O_NOFOLLOW` bounded user-dir file search (`max_depth = 4`, `max_entries = 4,000`, skips hidden dotdirs); explicit confirmation modal for `Logout`/`Reboot`/`Shutdown`; allowlisted `.mkti` workflows only (`O_NOFOLLOW` + non-world-writable + optional SHA-256 pin).
- **Honest Shortcut Registration (`Alt+Space`):** Single-instance D-Bus toggle (`banyux-quick-action --toggle`) + opt-in GNOME `gsettings` keybinding installer (`--register-shortcut`) that checks `activate-window-menu` `<Alt>space` conflicts first, plus copy-pasteable config guides (`--doctor`) for KDE, XFCE, Sway, and Hyprland.
- **Milestones (Strict RED → GREEN → REFACTOR TDD):**
  - **M0:** Repo init, audit report, architecture & security spec, MVP plan.
  - **M1:** Native GTK4 Floating Launcher UI (`style.css`, search bar, category pills, keyboard nav, `--toggle`/`--query`, Xvfb tests).
  - **M2:** Application Provider & Deterministic Search Engine (`.desktop` discovery, safe `Exec=` field-code parser, icons, ranking, `--search-cli`).
  - **M3:** System Action & Quick Settings Registry (`AppliedDirectly` vs `OpenedSettingsPage` vs `Unavailable`, Control Center & System Tuner links, confirmation modal, feedback drawer).
  - **M4:** Bounded `O_NOFOLLOW` File & Folder Search.
  - **M5:** Versioned Config (`config.json`), Custom Actions, Favorites (`Ctrl+D`), & Recent History.
  - **M6:** Desktop Shortcut Integration (`--register-shortcut`, `--doctor`), `.desktop` launcher, icons, `install.sh` / `uninstall.sh`.
  - **M7:** Embedded MukutistSh Workflow Engine, Precompiled OS `.mkti` Pack (`@c`, `@cpp`, `@go`, `@rust`, `@sh`, `@python`, `@sql`), & `killpg` Cancellation.
  - **M8:** Final Security, Performance (Celeron N4020 benchmarks), UI, Docs (`docs/*.md`), and `.deb` + `.tar.gz` Packaging Audit.
