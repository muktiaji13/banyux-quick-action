# BANYUX Quick Action v0.1.1

**BANYUX Quick Action** (`org.banyux.QuickAction` v0.1.1) adalah aplikasi Desktop Action Launcher & Command Palette super ringan berbasis **Rust + GTK4** untuk **BANYUX OS**, **Ubuntu 24.04 LTS**, **Arch Linux**, dan desktop Linux lainnya—dilengkapi engine workflow poliglot **MukutistSh (`.mkti`)** yang sudah *precompiled*.

## Key Features (v0.1.1)

- **Compact Floating GTK4 Command Palette (`680×440 px`):** Tema Stitch dark-slate (`#0B1220` / `#111827`) & sky-cyan (`#38BDF8`), `0` daemon permanen di background (`0 MB` RAM saat ditutup, `0` idle polling timer saat dibuka).
- **Unified Deterministic Search (`< 1 ms`):** Mencari Aplikasi (`app:`), File (`file:`), Folder (`dir:`), Aksi Sistem (`sys:`), Quick Settings (`set:`), Custom Shortcut (`custom:`), dan MukutistSh Workflows (`wf:`) lengkap dengan Favorites (`Ctrl+D`) & Recent History.
- **Precompiled Polyglot OS `.mkti` Pack:** Menyertakan 4 workflow bawaan (`@c + @python` Health Snapshot, `@go + @sh` Listening Ports, `@cpp + @sql` Storage Brief, `@sh + @rust` BANYUX Ecosystem Status) yang sudah dikompilasi ke native ELF sehingga laptop user **tidak perlu** menginstal `gcc`, `g++`, `go`, atau `rustc`.
- **Hybrid `install.sh` & Verified CI Packaging (`v0.1.1`):** Menyediakan paket `.deb`, bundle portable `.tar.gz`, script installer mandiri `install.sh`, `INSTALL.md`, dan `SHA256SUMS`.

## Release Assets (`amd64`)

- `banyux-quick-action_0.1.1_amd64.deb` *(Ubuntu 24.04 / BANYUX OS / Debian / Mint)*
- `banyux-quick-action-linux-amd64.tar.gz` *(Arch Linux / Fedora / Portable Bundle)*
- `install.sh` *(Installer otomatis lintas distro)*
- `INSTALL.md`
- `SHA256SUMS` (`sha256sum -c SHA256SUMS`)
