# BANYUX Quick Action (`org.banyux.QuickAction`)

Lightweight, keyboard-first native **Rust + GTK4** Desktop Action Launcher & Command Palette (`v0.1.1`) for **BANYUX OS**, **Ubuntu/Debian**, **Arch Linux**, and standard Linux desktops—featuring an embedded **MukutistSh (`mukutistsh` / `.mkti`)** polyglot workflow engine with precompiled OS workflows.

---

# ⚠️ REQUIREMENTS (WAJIB ADA SEBELUM PASANG!)

> [!IMPORTANT]
> **PASTIKAN PAKET & RUNTIME WAJIB DI BAWAH INI SUDAH TERPASANG DI LINUX KAMU:**

| No | Komponen / Aplikasi | Status | Keterangan & Fungsi |
| :-: | :--- | :---: | :--- |
| **1** | **GTK 4 Runtime (`libgtk-4-1 >= 4.10` & `librsvg2-common`)** | **WAJIB** | Library grafis utama jendela Command Palette (`x86_64`, berjalan di X11 maupun Wayland). |
| **2** | **Python 3 (`python3`) & SQLite 3 (`sqlite3`)** | **WAJIB** *(untuk Workflow `.mkti`)* | Dipakai oleh blok `@python` & `@sql` pada workflow diagnostik bawaan *(blok `@c`, `@cpp`, `@go`, `@rust` sudah **precompiled** ke native ELF jadi **TIDAK butuh** compiler `gcc`/`go`/`rustc`!)*. |
| **3** | **`xdg-utils` (`xdg-open`)** | **Disarankan** | Untuk membuka file, folder, dan URL langsung dari hasil pencarian. |
| **4** | **`power-profiles-daemon` (`powerprofilesctl`) & `banyux-control-center`** | **Opsional** | Untuk mengganti mode daya (*Balanced / Power Saver / Performance*) & membuka **BANYUX Control Center** langsung dari palet aksi. |

### Perintah Pasang Paket Wajib per Distro:

- **Ubuntu 24.04 / BANYUX OS / Debian / Linux Mint** *(otomatis ditarik jika pasang lewat `.deb`!)*:
  ```bash
  sudo apt update
  sudo apt install -y libgtk-4-1 librsvg2-common python3 sqlite3 xdg-utils
  ```
- **Arch Linux**:
  ```bash
  sudo pacman -Sy gtk4 librsvg python sqlite xdg-utils
  ```

---

# 📦 TUTORIAL PASANG & SETUP SHORTCUT

Unduh file rilis dari halaman **[GitHub Releases](https://github.com/muktiaji13/banyux-quick-action/releases/latest)**:
- **`banyux-quick-action_0.1.1_amd64.deb`** -> Ubuntu / BANYUX OS / Debian / Mint
- **`install.sh`** atau **`banyux-quick-action-linux-amd64.tar.gz`** -> Arch Linux / Fedora / semua distro `x86_64`

### 1. Cara Pasang

- **Cara A: Pakai File `.deb` (Ubuntu / BANYUX OS / Debian / Mint — Direkomendasikan)**
  ```bash
  sudo apt update
  sudo apt install -y ./banyux-quick-action_0.1.1_amd64.deb
  ```

- **Cara B: Pakai Script `install.sh` Otomatis (Arch Linux / Ubuntu / Semua Distro)**
  ```bash
  curl -fsSLO https://github.com/muktiaji13/banyux-quick-action/releases/latest/download/install.sh
  chmod +x install.sh
  sudo ./install.sh
  ```

- **Cara C: Pakai Bundle `.tar.gz` Portable (System-wide `/usr` atau Tanpa Root `~/.local`)**
  ```bash
  tar -xzf banyux-quick-action-linux-amd64.tar.gz
  cd banyux-quick-action-0.1.1-linux-amd64
  sudo ./install.sh          # Pasang ke /usr
  # atau tanpa sudo:
  ./install.sh --user        # Pasang ke ~/.local
  ```

### 2. Daftarkan Shortcut Keyboard (`Ctrl+Alt+Space`) & Jalankan

```bash
# Daftarkan shortcut global Ctrl+Alt+Space otomatis di desktop kamu:
banyux-quick-action --register-shortcut "<Ctrl><Alt>space"

# Buka / tutup jendela Quick Action:
banyux-quick-action --toggle

# Cek kesehatan integrasi desktop & runtime workflow:
banyux-quick-action --doctor
```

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

## CLI & Development Usage

```bash
# Headless CLI search
banyux-quick-action --search-cli "port"
banyux-quick-action --search-cli "wf:" --json

# Build from source
cargo build --release --locked
./scripts/precompile-workflows.sh
```

---

## Documentation

- [End-User Release Install Guide](packaging/release/INSTALL.md)
- [Architecture](docs/architecture.md)
- [Action Registry & MukutistSh Workflows](docs/action_registry.md)
- [Security Model](docs/security.md)
- [Configuration Guide](docs/configuration.md)
- [Installation & Packaging](docs/installation.md)

---

## License

Licensed under **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** (`Copyright (C) 2026 Mukutist`). Links `mukutistsh` (`0.1.0`, MIT License).
