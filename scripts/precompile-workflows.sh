#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Mukutist
#
# Precompiles @c, @cpp, @go, and @rust blocks of built-in .mkti workflows into
# standalone native ELF binaries so target Linux machines do not need compilers.

set -euo pipefail
umask 022

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WF_DIR="${REPO_ROOT}/resources/workflows"
OUT_DIR="${1:-${WF_DIR}/precompiled}"

mkdir -p "${OUT_DIR}"

RUNNER=""
for cand in \
    "${REPO_ROOT}/target/release/banyux-quick-action" \
    "${REPO_ROOT}/target/debug/banyux-quick-action"; do
    if [[ -x "${cand}" ]]; then
        RUNNER="${cand}"
        break
    fi
done

if [[ -n "${RUNNER}" ]]; then
    "${RUNNER}" --precompile-workflows "${WF_DIR}" "${OUT_DIR}"
else
    cargo run --quiet --manifest-path "${REPO_ROOT}/Cargo.toml" --bin banyux-quick-action -- \
        --precompile-workflows "${WF_DIR}" "${OUT_DIR}"
fi

if command -v strip >/dev/null 2>&1; then
    for f in "${OUT_DIR}"/*.block*; do
        if [[ -f "${f}" ]]; then
            strip --strip-unneeded "${f}" 2>/dev/null || true
            chmod 0755 "${f}"
        fi
    done
fi

(
    cd "${WF_DIR}"
    sha256sum ./*.mkti | sed 's| \./| |' > SHA256SUMS
    chmod 0644 SHA256SUMS
)
