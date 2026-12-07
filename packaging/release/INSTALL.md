# BANYUX Quick Action v0.1.0 — End-User Installation Guide

Install prebuilt **BANYUX Quick Action** (`org.banyux.QuickAction` v0.1.0) on `x86_64` (`amd64`) Linux desktops—no Rust, C/C++, or Go compilers required.

> **Important:** Always run `banyux-quick-action` as your normal desktop user (never as `root`).

## 1. Verify Checksums

```bash
sha256sum -c --ignore-missing SHA256SUMS
```

## 2. Install

### Option A — Ubuntu 24.04 LTS / BANYUX OS / Debian 13+ / Mint 22+ (`.deb`)
```bash
sudo apt update
sudo apt install -y ./banyux-quick-action_0.1.0_amd64.deb
```

### Option B — Portable Linux Tarball (`.tar.gz` — Arch, Fedora, openSUSE, or `~/.local`)
```bash
tar -xzf banyux-quick-action-linux-amd64.tar.gz
cd banyux-quick-action-0.1.0-linux-amd64

sudo ./install.sh          # System-wide (/usr)
# OR:
./install.sh --user        # Per-user (~/.local, no sudo)
```

## 3. Launch & Configure Shortcut

```bash
banyux-quick-action --toggle
banyux-quick-action --doctor
```

## 4. Uninstall

```bash
# If installed via .deb:
sudo apt remove -y banyux-quick-action

# If installed via .tar.gz:
sudo ./uninstall.sh        # or ./uninstall.sh --user
```
