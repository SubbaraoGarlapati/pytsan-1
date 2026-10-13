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

log "Running attribute negative and semantic tests"
python3 "${REPO_ROOT}/python/tests/test_attributes.py"

PY_VERSION=$(python3 -c 'import sys; print(f"{sys.version_info.major}.{sys.version_info.minor}")')
if [[ "${PY_VERSION}" == "3.14" ]]; then
    for ATTRIBUTE_CASE in instance slots module class builtins; do
        CHECK_PREFIX=CHECK
        if [[ "${ATTRIBUTE_CASE}" == "builtins" ]]; then
            CHECK_PREFIX=BUILTINS
        fi
        log "Running attribute races: ${ATTRIBUTE_CASE}"
        PYTSAN_ATTRIBUTE_CASE="${ATTRIBUTE_CASE}" python3 "${TESTS_DIR}/attributes.py" 2>&1 |
            filecheck --check-prefix="${CHECK_PREFIX}" "${TESTS_DIR}/attributes.check"
    done
else
    log "Skipping attribute races: attribute instrumentation requires Python 3.14"
fi

log "Setting up sitecustomize"
PY_VERSION_SUFFIX=$(python3 -c 'import sys; print("t" if " free-threading build " in sys.version else "")')
cat <<EOF > ${VENV_DIR}/lib/python${PY_VERSION}${PY_VERSION_SUFFIX}/site-packages/sitecustomize.py
import pytsan
pytsan.enable(suppressions="${REPO_ROOT}/integration_tests/suppressions.txt")
EOF

# TODO: delete when 3.13 support lands.
PY314_ONLY=(
    binary_slice_locked
    binary_slice_read
    delete_subscr_locked
    deref_delete_read
    deref_locked
    deref_write_read
    dict_delete_read
    dict_delete_write
    dynamic_slice_delete
    exec_write_read
    global_delete_read
    global_locked
    global_write_read
    global_write_write
    list_delete_read
    store_slice_write
)

SUPPORTS_GLOBALS=$(python3 -c 'import sys; print(int(sys.version_info >= (3, 14)))')

is_py314_only() {
    local case
    for case in "${PY314_ONLY[@]}"; do
        if [[ "${case}" == "$1" ]]; then
            return 0
        fi
    done
    return 1
}

log "Running tests"
for TEST in ${TESTS_DIR}/*.py; do
    TEST_NAME="${TEST##*/}"
    if [[ "${SUPPORTS_GLOBALS}" == "0" ]] && is_py314_only "${TEST_NAME%.py}"; then
        log "Skipping ${TEST} (requires Python 3.14+)"
        continue
    fi
    CHECK="${TESTS_DIR}/${TEST_NAME%.*}.check"
    if [[ ! -f "${CHECK}" ]]; then
        fail "Missing corresponding check file for ${TEST}, ${CHECK}"
    fi
    if [[ "${TEST_NAME}" == "attributes.py" ]]; then
        continue
    fi
    log "Running $TEST"
    python3 $TEST 2>&1 | filecheck --allow-empty ${CHECK}
done

log "Done!"
