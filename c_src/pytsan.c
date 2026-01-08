#include "pytsan.h"

#include "Python.h"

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
