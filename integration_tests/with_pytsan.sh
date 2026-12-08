#!/usr/bin/env bash

# Copyright (c) Meta Platforms, Inc. and affiliates.

set -o errexit
set -o pipefail

if [ $# -eq 0 ]; then
    echo "Usage: with_pytsan.sh <command>"
    echo ""
    echo "Execute <command> in a virtualenv with pytsan installed and activated"
    exit 1
fi

REPO_ROOT=$(git rev-parse --show-toplevel)
VENV_DIR=$(mktemp -d)
cleanup() {
    deactivate
    rm -rf -- "${VENV_DIR}"
}
trap cleanup EXIT

python3 -m venv "${VENV_DIR}"
source "${VENV_DIR}/bin/activate"
pip install maturin patchelf filecheck
maturin develop --manifest-path "${REPO_ROOT}/Cargo.toml"
PY_VERSION=$(python3 -c 'import sys; print(f"{sys.version_info.major}.{sys.version_info.minor}")')
PY_VERSION_SUFFIX=$(python3 -c 'import sys; print("t" if " free-threading build " in sys.version else "")')
cat <<EOF > ${VENV_DIR}/lib/python${PY_VERSION}${PY_VERSION_SUFFIX}/site-packages/sitecustomize.py
import pytsan
pytsan.enable(suppressions="${REPO_ROOT}/integration_tests/suppressions.txt")
EOF

"$@"
