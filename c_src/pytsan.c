// Copyright (c) Meta Platforms, Inc. and affiliates.

#include "pytsan.h"

#include "Python.h"
#include "internal/pycore_code.h"
#include "internal/pycore_frame.h"
#if PY_VERSION_HEX >= 0x030E0000
#include "pytsan_build.h"
SUPPRESS_UNUSED_PARAMETER_PUSH
#include "internal/pycore_interpframe.h"
SUPPRESS_UNUSED_PARAMETER_POP
#endif

static Py_tss_t PyTSAN_tss_key = Py_tss_NEEDS_INIT;

int PyTSAN_InitTSS() {
    if (PyThread_tss_create(&PyTSAN_tss_key)) {
        PyErr_SetString(PyExc_RuntimeError, "Failed to create PyTSAN TSS key");
        return -1;
    }
    return 0;
}

void* PyTSAN_GetThread() {
    return PyThread_tss_get(&PyTSAN_tss_key);
}

void PyTSAN_SetThread(void* thread) {
    PyThread_tss_set(&PyTSAN_tss_key, thread);
}

struct _PyInterpreterFrame* PyTSAN_GetFirstFrame(void) {
    PyThreadState *tstate = PyThreadState_Get();
    if (tstate == NULL) {
        return NULL;
    }
    return _PyThreadState_GetFrame(tstate);
}

struct _PyInterpreterFrame* PyTSAN_GetNextFrame(struct _PyInterpreterFrame *frame) {
    if (frame == NULL) {
        return NULL;
    }
    return _PyFrame_GetFirstComplete(frame->previous);
}

// Get frame info: returns 1 if valid, 0 if frame should be skipped.
// Outputs filename, codename (borrowed refs), and (decoded) lineno.
int PyTSAN_GetFrameInfo(
    struct _PyInterpreterFrame *frame,
    PyObject **filename_out,
    PyObject **codename_out,
    int *lineno_out
) {
    if (frame == NULL) {
        return 0;
    }

    PyCodeObject *code = _PyFrame_GetCode(frame);
    if (code == NULL) {
        return 0;
    }

    *filename_out = code->co_filename;
    *codename_out = code->co_name;
    int lasti = PyUnstable_InterpreterFrame_GetLasti(frame);
    *lineno_out = PyCode_Addr2Line(code, lasti);
    return 1;
}
