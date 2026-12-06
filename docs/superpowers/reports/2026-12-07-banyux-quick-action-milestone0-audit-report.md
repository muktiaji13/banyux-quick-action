# BANYUX Quick Action — Milestone 0 Ecosystem & Technical Feasibility Audit

- **Date:** 2026-12-07
- **Target Repository:** `/home/mukti/Projects/SO/banyux-quick-action`
- **Sibling Ecosystem Audited:**
  - `/home/mukti/Projects/SO/banyux-control-center` (`v0.2.0`, `org.banyux.ControlCenter` + `banyux-tuner`)
  - `/home/mukti/Projects/MukutistSh` (`v0.1.0`, `mukutistsh` / `mksh` on crates.io)
- **Host Hardware Audited:** `Intel(R) Celeron(R) N4020 CPU @ 1.10GHz` (2C/2T), Intel UHD Graphics 600, `7.57 GiB` RAM, Linux `7.3.6-arch1-2` (`x86_64`)

---

## 1. Existing Ecosystem Audit & Reusable Architecture Patterns

### From `banyux-control-center` & `banyux-tuner`
- **Visual Design System (`resources/style.css`):** Stitch Dark Slate palette (`#0B1220` chrome, `#111827` surface, `#0F172A` input field, `#1E293B`/`#334155` crisp 1px borders, `#273449` active row, `#38BDF8` sky-cyan semantic accent, `#2563EB` primary button, `#F9FAFB`/`#9CA3AF` text). Adopted directly for Quick Action's `680×440 px` floating command palette.
- **Safety & Code Standards:**
  - Refuses execution as `root` (`geteuid() == 0`) in `main.rs`.
  - Zero `.unwrap()` and zero `.expect()` across all repository production source files (`src/**/*.rs`), enforced by automated static tests.
  - Symlink-proof `O_NOFOLLOW` component-by-component directory traversal (`openat(..., O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)`), `fchmod` before `renameat`, and Unicode bidi/control-character sanitization (`sanitize_text`).
  - Non-blocking GTK4 main thread: background workers deliver snapshots over `std::sync::mpsc` + `glib::MainContext::default().invoke(...)` with zero idle recurring timers (`0` background daemons).
- **Packaging Pipeline:** Deterministic `scripts/install.sh` (`/usr` & `--user` `~/.local`), `scripts/uninstall.sh`, `scripts/build-deb.sh` (`dpkg-deb` + spec-compliant `ar`/`tar` v2.0 fallback with `--remap-path-prefix` zero-`/home/` verification), and `scripts/build-release-assets.sh` (`SHA256SUMS` + portable `.tar.gz`).

### From `MukutistSh` (`mukutistsh = "0.1.0"`)
- Published on `crates.io` (`MIT` license, compatible with `GPL-3.0-or-later`), exposing `mukutistsh::script::{parser, validator}`, `mukutistsh::runtime::resolver::resolve_all_required`, and `mukutistsh::runtime::executor::{execute_script, ExecutionOptions}`.
- Supports `precompiled_binaries: HashMap<usize, PathBuf>` in `ExecutionOptions`, enabling `@c`, `@cpp`, `@go`, and `@rust` blocks in built-in `.mkti` workflows to be precompiled at package build time so end-user Linux machines require **zero compilers (`gcc`, `g++`, `go`, `rustc`)**.
- Because `execute_script` runs synchronously in the calling process group, Quick Action isolates workflow execution by spawning `banyux-quick-action --run-workflow-internal <id>` inside a dedicated POSIX session/process group (`setsid`), allowing `[Cancel]` and timeouts to send `SIGTERM`/`SIGKILL` via `libc::killpg` cleanly.

---

## 2. Linux Desktop & Global Shortcut Feasibility Audit

1. **Application Discovery (XDG Desktop Entry Spec):**
   - Standard search order: `$XDG_DATA_HOME/applications` (`~/.local/share/applications`) overriding `$XDG_DATA_DIRS/applications` (`/usr/local/share/applications`, `/usr/share/applications`, `/var/lib/flatpak/exports/share/applications`, `/var/lib/snapd/desktop/applications`).
   - Respects `Hidden=true`, `NoDisplay=true`, `OnlyShowIn` / `NotShowIn` against `$XDG_CURRENT_DESKTOP`, and `TryExec`.
   - Expands/strips `Exec=` field codes (`%f`, `%F`, `%u`, `%U`, `%i`, `%c`, `%k`, `%%`) into a structured `Vec<String>` argv without `sh -c`.
2. **Global Shortcut (`Alt+Space`) Reality Across Linux Desktops:**
   - Wayland compositors prohibit arbitrary client windows from grabbing global keys directly (`XGrabKey` only works on X11 and fails silently on Wayland).
   - Furthermore, GNOME/Mutter binds `<Alt>space` by default to `org.gnome.desktop.wm.keybindings activate-window-menu`.
   - **Honest Strategy:** Quick Action implements single-instance toggle activation (`banyux-quick-action --toggle` via `gtk4::Application` D-Bus) plus an explicit `banyux-quick-action --register-shortcut` & `--doctor` tool that:
     - Detects GNOME `gsettings` custom keybinding support and warns before touching `<Alt>space` if `activate-window-menu` owns it (supporting configurable accelerator such as `<Ctrl><Alt>space` or `<Super>space` or `<Alt>space`).
     - Prints exact copy-pasteable keybinding configuration instructions for KDE Plasma, XFCE, Sway, Hyprland, and i3 when automatic registration is unsupported.
3. **System & Quick Settings Interfaces:**
   - Session actions (`Lock`, `Logout`, `Reboot`, `Shutdown`): `loginctl lock-session`, `loginctl terminate-user`, `systemctl reboot`, `systemctl poweroff` (with mandatory confirmation modal for Logout/Reboot/Shutdown).
   - Direct Power Profile switching: supported directly when `powerprofilesctl` is installed (`AppliedDirectly`), or opens `banyux-control-center` System Tuner when available (`OpenedSettingsPage`), never faking direct changes.
   - Network / Bluetooth / Sound / Display settings: launches `gnome-control-center <panel>`, `systemsettings`, `xfce4-settings-manager`, or `banyux-control-center` with explicit `OpenedSettingsPage` feedback.
