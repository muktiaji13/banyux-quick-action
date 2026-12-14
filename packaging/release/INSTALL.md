# BANYUX Quick Action v0.1.3: End-User Installation Guide

Install prebuilt **BANYUX Quick Action** (`org.banyux.QuickAction` v0.1.3) on `x86_64` (`amd64`) Linux desktops, with no Rust, C/C++, or Go compilers required.

> **Important:** Always run `banyux-quick-action` as your normal desktop user (never as `root`).

## ⚠️ Requirements (Wajib Terpasang)

- **Linux Desktop `x86_64`** (X11 atau Wayland: XFCE, GNOME, KDE Plasma, Cinnamon, MATE, dll.)
- **GTK 4 Runtime**: `libgtk-4-1 (>= 4.10)` & `librsvg2-common` *(di Arch Linux: `sudo pacman -S gtk4 librsvg`)*
- **Workflow Runtime (`.mkti`)**: `python3` dan `sqlite3` *(otomatis terpasang lewat `.deb`; blok `@c`, `@cpp`, `@go`, `@rust` sudah precompiled ke native ELF sehingga tidak butuh compiler)*

## 1. Verify Checksums

```bash
sha256sum -c --ignore-missing SHA256SUMS
```

## 2. Install

### Option A: Ubuntu 24.04 LTS / BANYUX OS / Debian 13+ / Mint 22+ (`.deb`)
```bash
sudo apt update
sudo apt install -y ./banyux-quick-action_0.1.3_amd64.deb
```

### Option B: Standalone `install.sh` (Ubuntu, Arch Linux, Fedora, etc.)
```bash
chmod +x install.sh
sudo ./install.sh
```

### Option C: Portable Linux Tarball (`.tar.gz` for Arch, Fedora, openSUSE, or `~/.local`)
```bash
tar -xzf banyux-quick-action-linux-amd64.tar.gz
cd banyux-quick-action-0.1.3-linux-amd64

sudo ./install.sh          # System-wide (/usr)
# OR:
./install.sh --user        # Per-user (~/.local, no sudo)
```

## 3. Launch & Configure Shortcut

```bash
banyux-quick-action --toggle
banyux-quick-action --register-shortcut "<Ctrl><Alt>space"
banyux-quick-action --doctor
```

## 4. Uninstall

```bash
# If installed via .deb:
sudo apt remove -y banyux-quick-action

# If installed via .tar.gz / install.sh:
sudo banyux-quick-action-uninstall 2>/dev/null || sudo ./uninstall.sh
```
