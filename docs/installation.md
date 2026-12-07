# Installation, Global Shortcut & Packaging Guide

## 1. Install from `.deb` (Ubuntu 24.04 LTS / BANYUX OS / Debian 13+ / Mint 22+)

```bash
sudo apt update
sudo apt install -y ./banyux-quick-action_0.1.0_amd64.deb
```

## 2. Install from Source or Portable `.tar.gz` (Any Linux Distro)

```bash
# System-wide install into /usr:
sudo ./scripts/install.sh

# Per-user install into ~/.local (no sudo required):
./scripts/install.sh --user
```

## 3. Configure Global Keyboard Shortcut (`Alt+Space` / `Ctrl+Alt+Space`)

```bash
# Inspect detected desktop environment and recommended binding instructions:
banyux-quick-action --doctor

# Register automatically on GNOME / BANYUX Desktop (detects <Alt>space window-menu conflicts):
banyux-quick-action --register-shortcut "<Ctrl><Alt>space"
# Or override <Alt>space explicitly:
banyux-quick-action --register-shortcut "<Alt>space" --force
```

On KDE Plasma, XFCE, Sway, or Hyprland, `banyux-quick-action --doctor` prints the exact copy-pasteable shortcut configuration invoking `banyux-quick-action --toggle`.

## 4. Build Release `.deb` & `.tar.gz` Assets

```bash
./scripts/build-release-assets.sh --build
```
Outputs `banyux-quick-action_0.1.0_amd64.deb`, `banyux-quick-action-linux-amd64.tar.gz`, `INSTALL.md`, and `SHA256SUMS` under `target/release-assets/v0.1.0/`.
