# BANYUX Quick Action v0.1.2

**BANYUX Quick Action** (`org.banyux.QuickAction` v0.1.2) adalah Desktop Action Launcher & Command Palette ringan berbasis **Rust + GTK4** untuk **BANYUX OS**, **Ubuntu 24.04 LTS**, **Arch Linux**, dan desktop Linux lainnya, dilengkapi engine workflow polyglot **MukutistSh (`.mkti`)** yang sudah *precompiled*.

## What's New in v0.1.2

- **Smart Ranking & Startup Cache:** Memprioritaskan app yang cocok sebelum folder/file, mengindeks `PATH` dan `Categories`, menambah item startup cache, dan memakai renderer Cairo default.
- **Install & Runtime Hardening:** Memisahkan `DESTDIR` dari `PREFIX` di `scripts/install.sh` serta memperketat folder runtime MukutistSh.
- **Documentation Polish:** Merapikan README dan panduan instalasi dengan istilah teknis yang konsisten.

## Release Assets (`amd64`)

- `banyux-quick-action_0.1.2_amd64.deb` *(Ubuntu 24.04 / BANYUX OS / Debian / Mint)*
- `banyux-quick-action-linux-amd64.tar.gz` *(Arch Linux / Fedora / Portable Bundle)*
- `install.sh` *(Installer otomatis multi-distro)*
- `INSTALL.md`
- `SHA256SUMS` (`sha256sum -c SHA256SUMS`)
