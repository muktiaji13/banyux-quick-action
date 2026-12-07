# BANYUX Quick Action (`org.banyux.QuickAction`)

Lightweight, keyboard-first native **Rust + GTK4** Desktop Action Launcher & Command Palette for **BANYUX OS** and standard Linux desktops—featuring an embedded **MukutistSh (`mukutistsh` / `.mkti`)** polyglot workflow engine with precompiled OS workflows.

---

## Highlights

- **Instant Floating Command Palette (`680×440 px`):** Unified BANYUX Control Center dark-slate (`#0B1220` / `#111827`) & sky-cyan (`#38BDF8`) visual identity, zero permanent background daemon (`0 MB` RAM when closed, `0` idle recurring timers when open).
- **7 Searchable Action Categories:**
  - `Apps` (`app:`): Standards-compliant XDG `.desktop` discovery (`Hidden`/`NoDisplay` override shadowing, `OnlyShowIn`/`NotShowIn`, `TryExec`, shell-free field-code expansion).
  - `Files` (`file:`) & `Folders` (`dir:`): Bounded (`max_depth = 4`, `max_entries = 4,000`), `O_NOFOLLOW` symlink-safe user directory scanner.
  - `System` (`sys:`): Lock Screen, Open Terminal, Open File Manager, BANYUX Control Center, and confirmation-gated Logout, Reboot, and Shutdown.
  - `Settings` (`set:`): Direct `powerprofilesctl` profile switching (`AppliedDirectly`) and honest desktop settings panel launchers (`OpenedSettingsPage`).
  - `Custom` (`custom:`): User-defined structured `argv` shortcuts (`~/.config/banyux/quick-action/config.json`) with favorites (`Ctrl+D`) and recent-usage boost.
  - `Workflows` (`wf:`): Built-in & allowlisted **MukutistSh (`.mkti`)** polyglot OS workflows (`@c + @python`, `@go + @sh`, `@cpp + @sql`, `@sh + @rust`) with precompiled native ELF blocks (no `gcc`, `g++`, `go`, or `rustc` required on target Linux machines!) and `setsid`/`killpg` process-group cancellation.

---

## Quick Start

```bash
# Build & launch GUI
cargo run --release

# Toggle active launcher window (ideal for Alt+Space / Ctrl+Alt+Space keybinding)
banyux-quick-action --toggle

# Headless CLI search
banyux-quick-action --search-cli "port"
banyux-quick-action --search-cli "wf:" --json

# Environment & shortcut integration doctor
banyux-quick-action --doctor
banyux-quick-action --register-shortcut "<Ctrl><Alt>space"
```

---

## Documentation

- [Architecture](docs/architecture.md)
- [Action Registry & MukutistSh Workflows](docs/action_registry.md)
- [Security Model](docs/security.md)
- [Configuration Guide](docs/configuration.md)
- [Installation & Packaging](docs/installation.md)

---

## License

Licensed under **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** (`Copyright (C) 2026 Mukutist`). Links `mukutistsh` (`0.1.0`, MIT License).
