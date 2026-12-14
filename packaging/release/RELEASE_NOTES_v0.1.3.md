# BANYUX Quick Action v0.1.3

**BANYUX Quick Action** (`org.banyux.QuickAction` v0.1.3) adalah Desktop Action Launcher & Command Palette ringan berbasis **Rust + GTK4** untuk **BANYUX OS**, **Ubuntu 24.04 LTS**, **Arch Linux**, dan desktop Linux lainnya, dilengkapi engine workflow polyglot **MukutistSh (`.mkti`)** yang sudah *precompiled*.

## What's New in v0.1.3

- Mencegah category bar dan hasil pencarian mendorong lebar minimum window di layar VM maupun laptop resolusi kecil dengan `ScrolledWindow` horizontal dan `propagate_natural_width(false)`.
- Menambahkan pembungkus teks `WordChar` pada output drawer dan dialog konfirmasi serta ellipsize pada label status agar tetap rapi pada window sempit.
- Merapikan format keterangan status item dan sinkronisasi versi ke `0.1.3`.

## Packages & Installers

- `banyux-quick-action_0.1.3_amd64.deb` *(Ubuntu 24.04 / BANYUX OS / Debian / Mint)*
- `banyux-quick-action-linux-amd64.tar.gz` *(Portable Linux tarball + `install.sh`)*
- `install.sh` *(Installer otomatis CLI)*
- `INSTALL.md` *(Panduan install lengkap)*
- `SHA256SUMS` *(Checksum verifikasi semua file)*
