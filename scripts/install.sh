#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Mukutist
#
# Native Linux Installer for BANYUX Quick Action (org.banyux.QuickAction)

set -euo pipefail
umask 022

APP_ID="org.banyux.QuickAction"
APP_NAME="BANYUX Quick Action"
BIN_NAME="banyux-quick-action"
ICON_SIZES=(16 24 32 48 64 128 256 512)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

TMP_DESKTOP_DIR=""
cleanup_tmp() {
    if [[ -n "${TMP_DESKTOP_DIR}" && -d "${TMP_DESKTOP_DIR}" ]]; then
        rm -rf "${TMP_DESKTOP_DIR}"
    fi
}
trap cleanup_tmp EXIT

die() {
    echo "Error: $*" >&2
    exit 1
}

info() {
    echo "[BANYUX Quick Action Install] $*"
}

PREFIX=""
DESTDIR=""
USER_MODE=0
FORCE_BUILD=0
SKIP_DEP_CHECK=0
NO_CACHE_UPDATE=0
EXPLICIT_BINARY=""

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
        --destdir)
            [[ $# -ge 2 ]] || die "--destdir requires a directory argument."
            DESTDIR="$2"
            shift 2
            ;;
        --destdir=*)
            DESTDIR="${1#*=}"
            shift
            ;;
        --binary)
            [[ $# -ge 2 ]] || die "--binary requires a file path argument."
            EXPLICIT_BINARY="$2"
            shift 2
            ;;
        --binary=*)
            EXPLICIT_BINARY="${1#*=}"
            shift
            ;;
        --build)
            FORCE_BUILD=1
            shift
            ;;
        --skip-dep-check)
            SKIP_DEP_CHECK=1
            shift
            ;;
        --no-cache-update)
            NO_CACHE_UPDATE=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
Usage: ./scripts/install.sh [OPTIONS]

Options:
  --user               Install under ~/.local (no sudo needed)
  --prefix <DIR>       Runtime/install prefix (default: /usr when root)
  --destdir <DIR>      Stage files under <DIR>/<PREFIX> without baking <DIR> into .desktop
  --binary <PATH>      Use a specific prebuilt banyux-quick-action binary
  --build              Force 'cargo build --release --locked' before installing
  --skip-dep-check     Skip runtime shared-library verification (staging only)
  --no-cache-update    Skip desktop/icon cache generation (staging only)
EOF
            exit 0
            ;;
        *)
            die "Unknown option '$1'."
            ;;
    esac
done

if [[ -n "${PREFIX}" && "${USER_MODE}" -eq 1 ]]; then
    die "Specify either --user or --prefix, not both."
fi

if [[ "${USER_MODE}" -eq 1 ]]; then
    [[ -n "${HOME:-}" ]] || die "HOME environment variable is not set."
    PREFIX="${HOME}/.local"
elif [[ -z "${PREFIX}" ]]; then
    if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
        PREFIX="/usr"
    else
        die "System-wide installation to /usr requires root. Re-run with 'sudo ./scripts/install.sh' or pass '--user'."
    fi
fi

[[ "${PREFIX}" == /* ]] || die "Installation prefix '${PREFIX}' must be an absolute path."
while [[ "${PREFIX}" != "/" && "${PREFIX}" == */ ]]; do
    PREFIX="${PREFIX%/}"
done
[[ -n "${PREFIX}" && "${PREFIX}" != "/" ]] || die "Refusing bare '/' as installation prefix."
case "/${PREFIX}/" in
    *"/../"*|*"/./"*)
        die "Refusing prefix '${PREFIX}' containing '.' or '..' segments."
        ;;
esac
if [[ "${PREFIX}" == *$'\n'* || "${PREFIX}" == *$'\r'* || "${PREFIX}" == *'"'* || "${PREFIX}" == *'\'* || "${PREFIX}" == *'$'* || "${PREFIX}" == *'`'* ]]; then
    die "Refusing prefix '${PREFIX}' containing unsafe metacharacters."
fi

if [[ -n "${DESTDIR}" ]]; then
    [[ "${DESTDIR}" == /* ]] || die "Staging --destdir '${DESTDIR}' must be an absolute path."
    while [[ "${DESTDIR}" != "/" && "${DESTDIR}" == */ ]]; do
        DESTDIR="${DESTDIR%/}"
    done
    [[ -n "${DESTDIR}" && "${DESTDIR}" != "/" ]] || die "Refusing bare '/' as --destdir."
    case "/${DESTDIR}/" in
        *"/../"*|*"/./"*)
            die "Refusing --destdir '${DESTDIR}' containing '.' or '..' segments."
            ;;
    esac
    if [[ "${DESTDIR}" == *$'\n'* || "${DESTDIR}" == *$'\r'* || "${DESTDIR}" == *'"'* || "${DESTDIR}" == *'\'* || "${DESTDIR}" == *'$'* || "${DESTDIR}" == *'`'* ]]; then
        die "Refusing --destdir '${DESTDIR}' containing unsafe metacharacters."
    fi
fi

DESKTOP_SRC="${REPO_ROOT}/resources/desktop/${APP_ID}.desktop"
HICOLOR_SRC="${REPO_ROOT}/resources/icons/hicolor"
[[ -f "${DESKTOP_SRC}" ]] || die "Missing desktop entry template: ${DESKTOP_SRC}"
[[ -f "${HICOLOR_SRC}/scalable/apps/${APP_ID}.svg" ]] || die "Missing scalable SVG icon: ${HICOLOR_SRC}/scalable/apps/${APP_ID}.svg"
for sz in "${ICON_SIZES[@]}"; do
    [[ -f "${HICOLOR_SRC}/${sz}x${sz}/apps/${APP_ID}.png" ]] || die "Missing ${sz}x${sz} PNG icon in ${HICOLOR_SRC}"
done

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
elif [[ "${FORCE_BUILD}" -eq 1 ]]; then
    build_remapped_release
    BINARY_SRC="${REPO_ROOT}/target/release/${BIN_NAME}"
elif [[ -f "${REPO_ROOT}/${BIN_NAME}" && -x "${REPO_ROOT}/${BIN_NAME}" ]]; then
    BINARY_SRC="${REPO_ROOT}/${BIN_NAME}"
elif [[ -f "${REPO_ROOT}/target/release/${BIN_NAME}" ]]; then
    BINARY_SRC="${REPO_ROOT}/target/release/${BIN_NAME}"
else
    build_remapped_release
    BINARY_SRC="${REPO_ROOT}/target/release/${BIN_NAME}"
fi

[[ -f "${BINARY_SRC}" ]] || die "Resolved binary '${BINARY_SRC}' does not exist."

if [[ "${SKIP_DEP_CHECK}" -eq 0 ]] && command -v ldd >/dev/null 2>&1; then
    LDD_OUT="$(LC_ALL=C ldd -r "${BINARY_SRC}" 2>&1 || true)"
    if echo "${LDD_OUT}" | grep -q "=> not found"; then
        echo "${LDD_OUT}" | grep "=> not found" >&2
        die "Missing required GTK4/system shared libraries (install libgtk-4-1 and librsvg2-common)."
    fi
fi

install_atomic() {
    local mode="$1"
    local src="$2"
    local dst="$3"
    local dst_dir
    dst_dir="$(dirname "${dst}")"
    mkdir -p "${dst_dir}"
    [[ ! -L "${dst_dir}" ]] || die "Refusing symlinked directory '${dst_dir}'."
    [[ ! -L "${dst}" ]] || die "Refusing symlinked file '${dst}'."
    local tmp_dst="${dst}.banyux-qa-tmp.$$"
    rm -f "${tmp_dst}"
    install -m "${mode}" "${src}" "${tmp_dst}"
    mv -f "${tmp_dst}" "${dst}"
}

STAGE_PREFIX="${DESTDIR}${PREFIX}"
BIN_DIR="${STAGE_PREFIX}/bin"
APP_DIR="${STAGE_PREFIX}/share/applications"
ICON_BASE="${STAGE_PREFIX}/share/icons/hicolor"
WF_DST_DIR="${STAGE_PREFIX}/share/banyux-quick-action/workflows"
PRECOMP_DST_DIR="${STAGE_PREFIX}/lib/banyux-quick-action/precompiled"

info "Installing binary to ${BIN_DIR}/${BIN_NAME}..."
install_atomic 0755 "${BINARY_SRC}" "${BIN_DIR}/${BIN_NAME}"

for sz in "${ICON_SIZES[@]}"; do
    install_atomic 0644 \
        "${HICOLOR_SRC}/${sz}x${sz}/apps/${APP_ID}.png" \
        "${ICON_BASE}/${sz}x${sz}/apps/${APP_ID}.png"
done
install_atomic 0644 \
    "${HICOLOR_SRC}/scalable/apps/${APP_ID}.svg" \
    "${ICON_BASE}/scalable/apps/${APP_ID}.svg"

# Install built-in MukutistSh (.mkti) OS workflows and precompiled ELF blocks if present
WF_SRC_DIR="${REPO_ROOT}/resources/workflows"
if [[ -d "${WF_SRC_DIR}" ]]; then
    for wf in "${WF_SRC_DIR}"/*.mkti "${WF_SRC_DIR}"/SHA256SUMS; do
        if [[ -f "${wf}" ]]; then
            install_atomic 0644 "${wf}" "${WF_DST_DIR}/$(basename "${wf}")"
        fi
    done
    if [[ -d "${WF_SRC_DIR}/precompiled" ]]; then
        for pbin in "${WF_SRC_DIR}/precompiled"/*; do
            if [[ -f "${pbin}" ]]; then
                install_atomic 0755 "${pbin}" "${PRECOMP_DST_DIR}/$(basename "${pbin}")"
            fi
        done
    fi
fi

INSTALLED_BIN_PATH="${PREFIX}/bin/${BIN_NAME}"
DESKTOP_DST="${APP_DIR}/${APP_ID}.desktop"
mkdir -p "${APP_DIR}"
[[ ! -L "${DESKTOP_DST}" ]] || die "Refusing symlinked desktop file '${DESKTOP_DST}'."

TMP_DESKTOP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/banyux-qa-desktop.XXXXXX")"
TMP_DESKTOP="${TMP_DESKTOP_DIR}/${APP_ID}.desktop"

EXEC_PATH_ESCAPED="${INSTALLED_BIN_PATH//%/%%}"
if [[ "${EXEC_PATH_ESCAPED}" =~ [[:space:]\&\;\|\<\>\(\)\~\*\?\#\'\=] ]]; then
    EXEC_FIELD="\"${EXEC_PATH_ESCAPED}\" --toggle"
else
    EXEC_FIELD="${EXEC_PATH_ESCAPED} --toggle"
fi

EXEC_VAL="${EXEC_FIELD}" TRYEXEC_VAL="${INSTALLED_BIN_PATH}" awk '
    /^Exec=/    { print "Exec=" ENVIRON["EXEC_VAL"]; next }
    /^TryExec=/ { print "TryExec=" ENVIRON["TRYEXEC_VAL"]; next }
    { print }
' "${DESKTOP_SRC}" > "${TMP_DESKTOP}"
chmod 0644 "${TMP_DESKTOP}"

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "${TMP_DESKTOP}" || die "Generated desktop entry failed desktop-file-validate."
fi
install_atomic 0644 "${TMP_DESKTOP}" "${DESKTOP_DST}"

if [[ "${NO_CACHE_UPDATE}" -eq 0 ]]; then
    if command -v gtk-update-icon-cache >/dev/null 2>&1 && [[ -f "${ICON_BASE}/index.theme" ]]; then
        gtk-update-icon-cache -q -f -t "${ICON_BASE}" 2>/dev/null || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "${APP_DIR}" 2>/dev/null || true
    fi
fi

info "Successfully installed ${APP_NAME} under ${PREFIX}."
