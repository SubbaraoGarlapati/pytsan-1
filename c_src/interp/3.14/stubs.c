// Copyright (c) Meta Platforms, Inc. and affiliates.

#include "missing_symbols.h"

#include "internal/pycore_backoff.h"
#include "internal/pycore_code.h"
#include "internal/pycore_frame.h"

static void disable_specialization(_Py_CODEUNIT *instr) {
    _Py_BackoffCounter *counter = (_Py_BackoffCounter *) (instr + 1);
    *counter = initial_unreachable_backoff_counter();
}

void PyTSAN__Py_Specialize_UnpackSequence(_PyStackRef, _Py_CODEUNIT *instr, int) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_ForIter(_PyStackRef, _Py_CODEUNIT *instr, int) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_StoreSubscr(_PyStackRef, _PyStackRef, _Py_CODEUNIT *instr) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_BinaryOp(_PyStackRef, _PyStackRef, _Py_CODEUNIT *instr, int, _PyStackRef *) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_Call(_PyStackRef, _Py_CODEUNIT *instr, int) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_CallKw(_PyStackRef, _Py_CODEUNIT *instr, int) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_CompareOp(_PyStackRef, _PyStackRef, _Py_CODEUNIT *instr, int) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_LoadAttr(_PyStackRef, _Py_CODEUNIT *instr, PyObject *) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_LoadGlobal(PyObject *, PyObject *, _Py_CODEUNIT *instr, PyObject *) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_LoadSuperAttr(_PyStackRef, _PyStackRef, _Py_CODEUNIT *instr, int) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_ToBool(_PyStackRef, _Py_CODEUNIT *instr) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_Send(_PyStackRef, _Py_CODEUNIT *instr) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_ContainsOp(_PyStackRef, _Py_CODEUNIT *instr) {
    disable_specialization(instr);
}

void PyTSAN__Py_Specialize_StoreAttr(_PyStackRef, _Py_CODEUNIT *instr, PyObject *) {
    disable_specialization(instr);
}

void PyTSAN__PyErr_SetObject(PyThreadState *, PyObject *exception, PyObject *value) {
    // PyErr_SetObject fetches the current threadstate which always equals what
    // is passed by calls to `_PyErr_SetObject` in the generated interpreter
    // loop.
    PyErr_SetObject(exception, value);
}

static int unsupported() {
    PyErr_SetString(PyExc_RuntimeError, "Instrumentation is not yet supported");
    return -1;
}

int PyTSAN__Py_Instrument(PyCodeObject *code, PyInterpreterState *interp) {
    // The eval loop can call _Py_Instrument() regardless of whether
    // instrumentation is enabled, so check if there's even anything to do.
    uint32_t global_version = (uint32_t)_Py_atomic_load_uintptr_relaxed(
        &interp->ceval.instrumentation_version);
    if (global_version == code->_co_instrumentation_version) {
        return 0;
    }
    return unsupported();
}

void PyTSAN__Py_call_instrumentation_exc2(
    PyThreadState *, int,
    _PyInterpreterFrame *, _Py_CODEUNIT *, PyObject *, PyObject *) {
    unsupported();
}

int PyTSAN__Py_call_instrumentation_2args(
    PyThreadState *, int,
    _PyInterpreterFrame *, _Py_CODEUNIT *, PyObject *, PyObject *) {
    return unsupported();
}

_Py_CODEUNIT * PyTSAN__Py_call_instrumentation_jump(
    _Py_CODEUNIT *, PyThreadState *, int,
    _PyInterpreterFrame *, _Py_CODEUNIT *, _Py_CODEUNIT *) {
    unsupported();
    return NULL;
}

int PyTSAN__Py_call_instrumentation_instruction(PyThreadState *, _PyInterpreterFrame *, _Py_CODEUNIT *) {
    return unsupported();
}

int PyTSAN__Py_call_instrumentation(PyThreadState *, int,
                                _PyInterpreterFrame *, _Py_CODEUNIT *) {
    return unsupported();
}

int PyTSAN__Py_call_instrumentation_arg(
    PyThreadState *, int,
    _PyInterpreterFrame *, _Py_CODEUNIT *, PyObject *) {
    return unsupported();
}

int PyTSAN__Py_call_instrumentation_line(PyThreadState *, _PyInterpreterFrame *, _Py_CODEUNIT *, _Py_CODEUNIT *) {
    return unsupported();
}
