#!/usr/bin/env bash

set -o errexit
set -o pipefail

REPO_ROOT=$(git rev-parse --show-toplevel)
TESTS_DIR=${REPO_ROOT}/integration_tests
VENV_DIR=$(mktemp -d)
cleanup() {
    deactivate
    rm -rf -- "${VENV_DIR}"
}
trap cleanup EXIT

log() {
    echo "===> $(date '+%Y-%m-%d %H:%M:%S') - $1" >&2
}

fail() {
    log "ERROR: $1"
    exit 1
}

log "Creating virtual environment at ${VENV_DIR}"
python3 -m venv "${VENV_DIR}"
source "${VENV_DIR}/bin/activate"

log "Installing dependencies"
pip install -r "${TESTS_DIR}/requirements.txt"

log "Building package"
maturin develop --manifest-path "${REPO_ROOT}/Cargo.toml"

log "Running initialization tests"
python3 -m unittest "${REPO_ROOT}/python/tests/test_enable.py"

log "Setting up sitecustomize"
PY_VERSION=$(python3 -c 'import sys; print(f"{sys.version_info.major}.{sys.version_info.minor}")')
PY_VERSION_SUFFIX=$(python3 -c 'import sys; print("t" if " free-threading build " in sys.version else "")')
cat <<EOF > ${VENV_DIR}/lib/python${PY_VERSION}${PY_VERSION_SUFFIX}/site-packages/sitecustomize.py
import pytsan
pytsan.enable(suppressions="${REPO_ROOT}/integration_tests/suppressions.txt")
EOF

log "Running tests"
for TEST in ${TESTS_DIR}/*.py; do
    TEST_NAME="${TEST##*/}"
    CHECK="${TESTS_DIR}/${TEST_NAME%.*}.check"
    if [[ ! -f "${CHECK}" ]]; then
        fail "Missing corresponding check file for ${TEST}, ${CHECK}"
    fi
    log "Running $TEST"
    python3 $TEST 2>&1 | filecheck --allow-empty ${CHECK}
done

log "Done!"
