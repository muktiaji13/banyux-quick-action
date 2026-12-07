#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Mukutist
#
# Safe Native Uninstaller for BANYUX Quick Action (org.banyux.QuickAction)

set -euo pipefail
umask 022

APP_ID="org.banyux.QuickAction"
BIN_NAME="banyux-quick-action"
ICON_SIZES=(16 24 32 48 64 128 256 512)

die() {
    echo "Error: $*" >&2
    exit 1
}

info() {
    echo "[BANYUX Quick Action Uninstall] $*"
}

PREFIX=""
USER_MODE=0
PURGE_CONFIG=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --user)
            USER_MODE=1
            shift
            ;;
        --prefix)
            [[ $# -ge 2 ]] || die "--prefix requires a directory argument."
            PREFIX="$2"
            shift 2
            ;;
        --prefix=*)
            PREFIX="${1#*=}"
            shift
            ;;
        --purge-config)
            PURGE_CONFIG=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
Usage: ./scripts/uninstall.sh [--user | --prefix <DIR>] [--purge-config]
EOF
            exit 0
            ;;
        *)
            die "Unknown option '$1'."
            ;;
    esac
done

if [[ "${USER_MODE}" -eq 1 ]]; then
    PREFIX="${HOME:?HOME not set}/.local"
elif [[ -z "${PREFIX}" ]]; then
    if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
        PREFIX="/usr"
    else
        die "System-wide uninstallation from /usr requires root. Re-run with 'sudo ./scripts/uninstall.sh' or pass '--user'."
    fi
fi

[[ "${PREFIX}" == /* ]] || die "Prefix '${PREFIX}' must be an absolute path."
while [[ "${PREFIX}" != "/" && "${PREFIX}" == */ ]]; do
    PREFIX="${PREFIX%/}"
done
[[ -n "${PREFIX}" && "${PREFIX}" != "/" ]] || die "Refusing bare '/' as prefix."

remove_owned_file() {
    local target="$1"
    if [[ -f "${target}" && ! -L "${target}" ]]; then
        rm -f "${target}"
        info "Removed ${target}"
    fi
}

remove_owned_file "${PREFIX}/bin/${BIN_NAME}"
remove_owned_file "${PREFIX}/share/applications/${APP_ID}.desktop"
for sz in "${ICON_SIZES[@]}"; do
    remove_owned_file "${PREFIX}/share/icons/hicolor/${sz}x${sz}/apps/${APP_ID}.png"
done
remove_owned_file "${PREFIX}/share/icons/hicolor/scalable/apps/${APP_ID}.svg"

if [[ -d "${PREFIX}/share/banyux-quick-action" && ! -L "${PREFIX}/share/banyux-quick-action" ]]; then
    rm -rf "${PREFIX}/share/banyux-quick-action"
fi
if [[ -d "${PREFIX}/lib/banyux-quick-action" && ! -L "${PREFIX}/lib/banyux-quick-action" ]]; then
    rm -rf "${PREFIX}/lib/banyux-quick-action"
fi

if [[ "${PURGE_CONFIG}" -eq 1 && -n "${HOME:-}" ]]; then
    CFG_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/banyux/quick-action"
    if [[ -d "${CFG_DIR}" && ! -L "${CFG_DIR}" ]]; then
        rm -f "${CFG_DIR}/config.json" "${CFG_DIR}/config.json.corrupt"
        rmdir "${CFG_DIR}" 2>/dev/null || true
    fi
fi

info "Uninstallation from ${PREFIX} complete."
