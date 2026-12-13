#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Mukutist
#
# Builds a native Debian/Ubuntu .deb package (banyux-quick-action_0.1.0_amd64.deb)
# bundling stripped release binary, precompiled OS .mkti workflows, 8 PNG + SVG icons,
# and FreeDesktop launcher.

set -euo pipefail
umask 022

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

die() {
    echo "Error: $*" >&2
    exit 1
}

info() {
    echo "[BANYUX Quick Action .deb] $*"
}

OUT_DIR=""
EXPLICIT_BINARY=""
VERSION=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --out-dir)
            [[ $# -ge 2 ]] || die "--out-dir requires a directory."
            OUT_DIR="$2"
            shift 2
            ;;
        --out-dir=*)
            OUT_DIR="${1#*=}"
            shift
            ;;
        --binary)
            [[ $# -ge 2 ]] || die "--binary requires a file path."
            EXPLICIT_BINARY="$2"
            shift 2
            ;;
        --binary=*)
            EXPLICIT_BINARY="${1#*=}"
            shift
            ;;
        --version)
            [[ $# -ge 2 ]] || die "--version requires a version string."
            VERSION="$2"
            shift 2
            ;;
        --version=*)
            VERSION="${1#*=}"
            shift
            ;;
        *)
            die "Unknown option '$1'."
            ;;
    esac
done

if [[ -z "${VERSION}" ]]; then
    VERSION="$(awk -F'"' '/^version = / { print $2; exit }' "${REPO_ROOT}/Cargo.toml")"
fi
[[ -n "${VERSION}" ]] || die "Unable to read version from Cargo.toml."

if [[ -z "${OUT_DIR}" ]]; then
    OUT_DIR="${REPO_ROOT}/target/debian"
fi
mkdir -p "${OUT_DIR}"
OUT_DIR="$(cd "${OUT_DIR}" && pwd)"

build_remapped_release() {
    local home_dir="${HOME:-/nonexistent}"
    local cargo_home="${CARGO_HOME:-${home_dir}/.cargo}"
    local rustup_home="${RUSTUP_HOME:-${home_dir}/.rustup}"
    RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${home_dir}=~ --remap-path-prefix=${cargo_home}=~/.cargo --remap-path-prefix=${rustup_home}=~/.rustup --remap-path-prefix=${REPO_ROOT}=." \
        cargo build --manifest-path "${REPO_ROOT}/Cargo.toml" --release --locked
}

BINARY_SRC=""
if [[ -n "${EXPLICIT_BINARY}" ]]; then
    [[ -f "${EXPLICIT_BINARY}" ]] || die "Specified binary '${EXPLICIT_BINARY}' does not exist."
    BINARY_SRC="${EXPLICIT_BINARY}"
elif [[ -f "${REPO_ROOT}/target/release/banyux-quick-action" ]] && ! strings "${REPO_ROOT}/target/release/banyux-quick-action" 2>/dev/null | grep -q "/home/"; then
    BINARY_SRC="${REPO_ROOT}/target/release/banyux-quick-action"
else
    info "Building path-remapped release binary with Cargo..."
    build_remapped_release
    BINARY_SRC="${REPO_ROOT}/target/release/banyux-quick-action"
fi

# Always refresh precompiled @c/@cpp/@go/@rust workflow blocks so packages never ship stale binaries
info "Precompiling OS .mkti workflow blocks..."
bash "${SCRIPT_DIR}/precompile-workflows.sh" "${REPO_ROOT}/resources/workflows/precompiled"

ELF_MACHINE="$(LC_ALL=C readelf -h "${BINARY_SRC}" | awk -F: '/Machine:/ { gsub(/^[ \t]+/, "", $2); print $2; exit }')"
case "${ELF_MACHINE}" in
    "Advanced Micro Devices X86-64") DEB_ARCH="amd64" ;;
    "AArch64") DEB_ARCH="arm64" ;;
    *) die "Unsupported ELF Machine '${ELF_MACHINE}'." ;;
esac

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/banyux-qa-deb.XXXXXX")"
trap 'rm -rf "${WORK_DIR}"' EXIT
STAGE_DIR="${WORK_DIR}/pkg"
mkdir -p "${STAGE_DIR}"
chmod 00755 "${STAGE_DIR}"

bash "${SCRIPT_DIR}/install.sh" \
    --prefix /usr \
    --destdir "${STAGE_DIR}" \
    --binary "${BINARY_SRC}" \
    --skip-dep-check \
    --no-cache-update

rm -f \
    "${STAGE_DIR}/usr/share/applications/mimeinfo.cache" \
    "${STAGE_DIR}/usr/share/applications/intent.cache" \
    "${STAGE_DIR}/usr/share/icons/hicolor/icon-theme.cache"

if grep -rn '/tmp/' "${STAGE_DIR}/usr/share" 2>/dev/null; then
    die "Refusing to package files containing staged '/tmp/' paths under usr/share."
fi

if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "${STAGE_DIR}/usr/bin/banyux-quick-action"
fi
chmod 0755 "${STAGE_DIR}/usr/bin/banyux-quick-action"

if command -v strings >/dev/null 2>&1; then
    if strings "${STAGE_DIR}/usr/bin/banyux-quick-action" | grep -q "/home/"; then
        die "Refusing to package binary containing '/home/' developer paths."
    fi
fi

install -Dm0644 "${REPO_ROOT}/packaging/debian/copyright" \
    "${STAGE_DIR}/usr/share/doc/banyux-quick-action/copyright"

find "${STAGE_DIR}" -type d -exec chmod 00755 {} +
INSTALLED_KB="$(du -sk "${STAGE_DIR}/usr" | awk '{print $1}')"

mkdir -p "${STAGE_DIR}/DEBIAN"
chmod 00755 "${STAGE_DIR}" "${STAGE_DIR}/DEBIAN"

cat <<EOF > "${STAGE_DIR}/DEBIAN/control"
Package: banyux-quick-action
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Maintainer: Mukutist <banyux-dev@mukutist.my.id>
Homepage: https://mukutist.my.id
Depends: libc6 (>= 2.34), libgtk-4-1 (>= 4.10), libcairo2, libglib2.0-0t64 (>= 2.76) | libglib2.0-0 (>= 2.76), libgcc-s1 (>= 4.2), libstdc++6, librsvg2-common
Recommends: python3, sqlite3, desktop-file-utils, xdg-utils, gsettings-desktop-schemas
Description: Native GTK4 desktop action launcher and command palette for BANYUX OS
 BANYUX Quick Action provides a fast, keyboard-first floating command
 palette to search and launch applications, files, folders, system actions,
 quick settings, custom shortcuts, and verified multi-language MukutistSh
 (.mkti) OS workflows with zero permanent background daemons.
EOF
chmod 0644 "${STAGE_DIR}/DEBIAN/control"

cat <<'EOF' > "${STAGE_DIR}/DEBIAN/postinst"
#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
    if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -f /usr/share/icons/hicolor/index.theme ]; then
        gtk-update-icon-cache -q -f -t /usr/share/icons/hicolor || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications || true
    fi
fi
exit 0
EOF

cat <<'EOF' > "${STAGE_DIR}/DEBIAN/postrm"
#!/bin/sh
set -e
case "$1" in
    remove|disappear|abort-install|abort-upgrade)
        if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -f /usr/share/icons/hicolor/index.theme ]; then
            gtk-update-icon-cache -q -f -t /usr/share/icons/hicolor || true
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database -q /usr/share/applications || true
        fi
        ;;
esac
exit 0
EOF
chmod 0755 "${STAGE_DIR}/DEBIAN/postinst" "${STAGE_DIR}/DEBIAN/postrm"

(
    cd "${STAGE_DIR}"
    LC_ALL=C find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum > DEBIAN/md5sums
)
chmod 0644 "${STAGE_DIR}/DEBIAN/md5sums"

OUT_DEB="${OUT_DIR}/banyux-quick-action_${VERSION}_${DEB_ARCH}.deb"
rm -f "${OUT_DEB}"

if command -v dpkg-deb >/dev/null 2>&1; then
    dpkg-deb --root-owner-group -Zxz --build "${STAGE_DIR}" "${OUT_DEB}" >/dev/null
else
    CTRL_SRC="${WORK_DIR}/control_tree"
    DATA_SRC="${WORK_DIR}/data_tree"
    mkdir -p "${CTRL_SRC}" "${DATA_SRC}"
    chmod 00755 "${CTRL_SRC}" "${DATA_SRC}"
    mv "${STAGE_DIR}/DEBIAN/"* "${CTRL_SRC}/"
    mv "${STAGE_DIR}/usr" "${DATA_SRC}/usr"
    find "${CTRL_SRC}" "${DATA_SRC}" -type d -exec chmod 00755 {} +

    printf '2.0\n' > "${WORK_DIR}/debian-binary"
    GZIP=-n tar --format=gnu --owner=root:0 --group=root:0 --sort=name \
        -C "${CTRL_SRC}" -czf "${WORK_DIR}/control.tar.gz" .
    XZ_OPT="-6" tar --format=gnu --owner=root:0 --group=root:0 --sort=name \
        -C "${DATA_SRC}" -cJf "${WORK_DIR}/data.tar.xz" .

    python3 - "${OUT_DEB}" \
        "${WORK_DIR}/debian-binary" \
        "${WORK_DIR}/control.tar.gz" \
        "${WORK_DIR}/data.tar.xz" <<'PYEOF'
import os, sys
out_deb = sys.argv[1]
members = sys.argv[2:]
mtime = int(os.environ.get("SOURCE_DATE_EPOCH", "1733529600"))
with open(out_deb, "wb") as out:
    out.write(b"!<arch>\n")
    for path in members:
        name = os.path.basename(path).encode("ascii")
        with open(path, "rb") as fh:
            payload = fh.read()
        header = f"{name.decode('ascii'):<16}{mtime:<12d}{0:<6d}{0:<6d}{0o100644:<8o}{len(payload):<10d}`\n".encode("ascii")
        out.write(header)
        out.write(payload)
        if len(payload) % 2 == 1:
            out.write(b"\n")
PYEOF
    chmod 0644 "${OUT_DEB}"
fi

info "Built package: ${OUT_DEB}"
