// Copyright (c) Meta Platforms, Inc. and affiliates.

#pragma once

#include "Python.h"

// Interface for CPython -> Rust
//
// These all return 0 on success or -1 with a Python exception set on error.
int PyTSAN_HandleLock(const PyObject* lock);
int PyTSAN_HandleUnlock(const PyObject* lock);
int PyTSAN_HandleWrite(const PyObject* obj);
int PyTSAN_HandleRead(const PyObject* obj);
int PyTSAN_HandleAttrWrite(const PyObject* obj, PyObject* name);
int PyTSAN_HandleAttrRead(const PyObject* obj, PyObject* name);

// Frame iteration helpers for Rust - opaque frame pointer.
struct _PyInterpreterFrame* PyTSAN_GetFirstFrame(void);
struct _PyInterpreterFrame* PyTSAN_GetNextFrame(struct _PyInterpreterFrame *frame);

// Get frame info: returns 1 if valid, 0 if frame should be skipped.
// Outputs filename, codename (borrowed refs), and lineno.
int PyTSAN_GetFrameInfo(
    struct _PyInterpreterFrame *frame,
    PyObject **filename_out,
    PyObject **codename_out,
    int *lineno_out
);
