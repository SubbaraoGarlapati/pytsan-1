#!/usr/bin/env bash

# Copyright (c) Meta Platforms, Inc. and affiliates.

set -o errexit
set -o pipefail

REPO_ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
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

cd "${REPO_ROOT}"

log "Creating virtual environment at ${VENV_DIR}"
python3 -m venv "${VENV_DIR}"
source "${VENV_DIR}/bin/activate"

log "Installing dependencies"
pip install -r "${TESTS_DIR}/requirements.txt"

log "Building package"
maturin develop --manifest-path "${REPO_ROOT}/Cargo.toml"

log "Running unit tests"
for TEST in python/tests/test_*.py; do
    log "Running ${TEST}"
    if [[ "${TEST##*/}" == "test_lock_acquire_order.py" ]]; then
        PYTHON_TLBC=0 python3 -m unittest discover -s python/tests -p "${TEST##*/}"
    else
        python3 -m unittest discover -s python/tests -p "${TEST##*/}"
    fi
done

log "Running integration tests"
for CHECK in "${TESTS_DIR}"/*.check; do
    CASE="${CHECK##*/}"
    CASE="${CASE%.check}"
    log "Running ${CASE}"
    PYTSAN_CASE="${CASE}" python3 -m unittest integration_tests.test_integration
done

log "Done!"
