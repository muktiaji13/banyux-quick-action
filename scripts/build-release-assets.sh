#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Mukutist
#
# Builds downloadable release assets for BANYUX Quick Action:
#   1. banyux-quick-action_<version>_<arch>.deb
#   2. banyux-quick-action-linux-<arch>.tar.gz
#   3. INSTALL.md
#   4. SHA256SUMS

set -euo pipefail
umask 022

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

die() { echo "Error: $*" >&2; exit 1; }
info() { echo "[BANYUX Quick Action Release] $*"; }

OUT_DIR=""
EXPLICIT_BINARY=""
FORCE_BUILD=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --out-dir) OUT_DIR="$2"; shift 2 ;;
        --out-dir=*) OUT_DIR="${1#*=}"; shift ;;
        --binary) EXPLICIT_BINARY="$2"; shift 2 ;;
        --binary=*) EXPLICIT_BINARY="${1#*=}"; shift ;;
        --build) FORCE_BUILD=1; shift ;;
        *) die "Unknown option '$1'." ;;
    esac
done

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' "${REPO_ROOT}/Cargo.toml")"
if [[ -z "${OUT_DIR}" ]]; then
    OUT_DIR="${REPO_ROOT}/target/release-assets/v${VERSION}"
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
    BINARY_SRC="${EXPLICIT_BINARY}"
elif [[ "${FORCE_BUILD}" -eq 0 && -f "${REPO_ROOT}/target/release/banyux-quick-action" ]] && ! strings "${REPO_ROOT}/target/release/banyux-quick-action" 2>/dev/null | grep -q "/home/"; then
    BINARY_SRC="${REPO_ROOT}/target/release/banyux-quick-action"
else
    info "Building path-remapped release binary..."
    build_remapped_release
    BINARY_SRC="${REPO_ROOT}/target/release/banyux-quick-action"
fi

info "Precompiling OS .mkti workflow blocks..."
bash "${SCRIPT_DIR}/precompile-workflows.sh" "${REPO_ROOT}/resources/workflows/precompiled"

ELF_MACHINE="$(LC_ALL=C readelf -h "${BINARY_SRC}" | awk -F: '/Machine:/ { gsub(/^[ \t]+/, "", $2); print $2; exit }')"
case "${ELF_MACHINE}" in
    "Advanced Micro Devices X86-64") ARCH_LABEL="amd64" ;;
    "AArch64") ARCH_LABEL="arm64" ;;
    *) die "Unsupported ELF Machine '${ELF_MACHINE}'." ;;
esac

DEB_FILENAME="banyux-quick-action_${VERSION}_${ARCH_LABEL}.deb"
TAR_FILENAME="banyux-quick-action-linux-${ARCH_LABEL}.tar.gz"

bash "${SCRIPT_DIR}/build-deb.sh" \
    --out-dir "${OUT_DIR}" \
    --binary "${BINARY_SRC}" \
    --version "${VERSION}"

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/banyux-qa-tar.XXXXXX")"
trap 'rm -rf "${WORK_DIR}"' EXIT
BUNDLE_DIR_NAME="banyux-quick-action-${VERSION}-linux-${ARCH_LABEL}"
BUNDLE_ROOT="${WORK_DIR}/${BUNDLE_DIR_NAME}"
mkdir -p "${BUNDLE_ROOT}/scripts" "${BUNDLE_ROOT}/resources/desktop" "${BUNDLE_ROOT}/resources/icons" "${BUNDLE_ROOT}/resources/workflows/precompiled"

install -m 0755 "${BINARY_SRC}" "${BUNDLE_ROOT}/banyux-quick-action"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "${BUNDLE_ROOT}/banyux-quick-action"
fi
chmod 0755 "${BUNDLE_ROOT}/banyux-quick-action"

install -m 0755 "${REPO_ROOT}/scripts/install.sh" "${BUNDLE_ROOT}/scripts/install.sh"
install -m 0755 "${REPO_ROOT}/scripts/uninstall.sh" "${BUNDLE_ROOT}/scripts/uninstall.sh"
cat <<'EOF' > "${BUNDLE_ROOT}/install.sh"
#!/usr/bin/env bash
set -euo pipefail
BUNDLE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec bash "${BUNDLE_DIR}/scripts/install.sh" "$@"
EOF
cat <<'EOF' > "${BUNDLE_ROOT}/uninstall.sh"
#!/usr/bin/env bash
set -euo pipefail
BUNDLE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec bash "${BUNDLE_DIR}/scripts/uninstall.sh" "$@"
EOF
chmod 0755 "${BUNDLE_ROOT}/install.sh" "${BUNDLE_ROOT}/uninstall.sh"

install -m 0644 "${REPO_ROOT}/resources/desktop/org.banyux.QuickAction.desktop" "${BUNDLE_ROOT}/resources/desktop/org.banyux.QuickAction.desktop"
cp -R "${REPO_ROOT}/resources/icons/hicolor" "${BUNDLE_ROOT}/resources/icons/hicolor"
find "${BUNDLE_ROOT}/resources/icons" -type f -exec chmod 0644 {} +

for wf in "${REPO_ROOT}/resources/workflows"/*.mkti "${REPO_ROOT}/resources/workflows/SHA256SUMS"; do
    [[ -f "${wf}" ]] && install -m 0644 "${wf}" "${BUNDLE_ROOT}/resources/workflows/$(basename "${wf}")"
done
for pb in "${REPO_ROOT}/resources/workflows/precompiled"/*; do
    [[ -f "${pb}" ]] && install -m 0755 "${pb}" "${BUNDLE_ROOT}/resources/workflows/precompiled/$(basename "${pb}")"
done

install -m 0644 "${REPO_ROOT}/packaging/release/INSTALL.md" "${BUNDLE_ROOT}/INSTALL.md"
install -m 0644 "${REPO_ROOT}/README.md" "${BUNDLE_ROOT}/README.md"
install -m 0644 "${REPO_ROOT}/LICENSE" "${BUNDLE_ROOT}/LICENSE"
find "${BUNDLE_ROOT}" -type d -exec chmod 00755 {} +

GZIP=-n tar --format=gnu --owner=root:0 --group=root:0 --sort=name \
    -C "${WORK_DIR}" -czf "${OUT_DIR}/${TAR_FILENAME}" "${BUNDLE_DIR_NAME}"
chmod 0644 "${OUT_DIR}/${TAR_FILENAME}"

install -m 0644 "${REPO_ROOT}/packaging/release/INSTALL.md" "${OUT_DIR}/INSTALL.md"

cat > "${OUT_DIR}/install.sh" <<EOF
#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Standalone & Local Hybrid Installer for BANYUX Quick Action v${VERSION}
set -euo pipefail
umask 022

SELF_DIR="\$(cd "\$(dirname "\${BASH_SOURCE[0]}")" && pwd)"
if [[ -f "\${SELF_DIR}/scripts/install.sh" && ( -f "\${SELF_DIR}/banyux-quick-action" || -d "\${SELF_DIR}/target/release" ) ]]; then
  exec bash "\${SELF_DIR}/scripts/install.sh" "\$@"
fi

REPO_SLUG="muktiaji13/banyux-quick-action"
VER="${VERSION}"
TAG="v\${VER}"
DEB_NAME="banyux-quick-action_\${VER}_${ARCH_LABEL}.deb"
TAR_NAME="banyux-quick-action-linux-${ARCH_LABEL}.tar.gz"
BASE_URL="https://github.com/\${REPO_SLUG}/releases/download/\${TAG}"

fetch_file() {
  local url="\$1" dst="\$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 3 -o "\${dst}" "\${url}"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "\${dst}" "\${url}"
  else
    echo "Error: curl or wget is required to download release assets." >&2
    exit 1
  fi
}

WORK_TMP="\$(mktemp -d "\${TMPDIR:-/tmp}/banyux-qa-install.XXXXXX")"
trap 'rm -rf "\${WORK_TMP}"' EXIT

fetch_file "\${BASE_URL}/SHA256SUMS" "\${WORK_TMP}/SHA256SUMS"

if [[ \$# -eq 0 && "\${EUID:-\$(id -u)}" -eq 0 ]] && command -v apt-get >/dev/null 2>&1; then
  if [[ -f "\${SELF_DIR}/\${DEB_NAME}" ]]; then
    cp "\${SELF_DIR}/\${DEB_NAME}" "\${WORK_TMP}/\${DEB_NAME}"
  else
    fetch_file "\${BASE_URL}/\${DEB_NAME}" "\${WORK_TMP}/\${DEB_NAME}"
  fi
  (cd "\${WORK_TMP}" && grep "  \${DEB_NAME}\$" SHA256SUMS | sha256sum -c -)
  apt-get update -y || true
  apt-get install -y "\${WORK_TMP}/\${DEB_NAME}"
  exit 0
fi

if [[ -f "\${SELF_DIR}/\${TAR_NAME}" ]]; then
  cp "\${SELF_DIR}/\${TAR_NAME}" "\${WORK_TMP}/\${TAR_NAME}"
else
  fetch_file "\${BASE_URL}/\${TAR_NAME}" "\${WORK_TMP}/\${TAR_NAME}"
fi
(cd "\${WORK_TMP}" && grep "  \${TAR_NAME}\$" SHA256SUMS | sha256sum -c -)
tar -xzf "\${WORK_TMP}/\${TAR_NAME}" -C "\${WORK_TMP}"
exec bash "\${WORK_TMP}/${BUNDLE_DIR_NAME}/install.sh" "\$@"
EOF
chmod 0755 "${OUT_DIR}/install.sh"

(
    cd "${OUT_DIR}"
    sha256sum "${DEB_FILENAME}" "${TAR_FILENAME}" "install.sh" "INSTALL.md" > SHA256SUMS
    chmod 0644 SHA256SUMS
    sha256sum -c SHA256SUMS
)
info "Prepared release assets in ${OUT_DIR}"
