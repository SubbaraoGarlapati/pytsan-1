#pragma once

#include "Python.h"

// Interface for CPython -> Rust
//
// These all return 0 on success or -1 with a Python exception set on error.
int PyTSAN_HandleLock(const PyObject* lock);
int PyTSAN_HandleUnlock(const PyObject* lock);
int PyTSAN_HandleWrite(const PyObject* obj);
int PyTSAN_HandleRead(const PyObject* obj);
