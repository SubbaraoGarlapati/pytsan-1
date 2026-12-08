// Copyright (c) Meta Platforms, Inc. and affiliates.

#pragma once

#include "Python.h"

#include "internal/pycore_code.h"
#include "internal/pycore_frame.h"
#include "internal/pycore_interp.h"

// Until 3.15, CPython did not export all of the symbols needed by custom
// interpreter loops it generates. This file enumerates all of the missing
// symbols for 3.13. Definitions are provided either in stubs.c (if we don't
// actually need an implementation) or in `borrowed.c` (where the
// implementation has been copied from CPython).

extern PyObject *(*PyTSAN__PyFunction_Vectorcall)(PyObject *func, PyObject* const* stack, size_t nargsf, PyObject *kwnames);
#define _PyFunction_Vectorcall PyTSAN__PyFunction_Vectorcall

#define _PyType_NewManagedObject PyTSAN__PyType_NewManagedObject
PyObject *PyTSAN__PyType_NewManagedObject(PyTypeObject *type);

#define _PyErr_SetObject PyTSAN__PyErr_SetObject
void PyTSAN__PyErr_SetObject(PyThreadState *tstate, PyObject *exception, PyObject *value);

#define _PyErr_GetRaisedException PyTSAN__PyErr_GetRaisedException
PyObject* PyTSAN__PyErr_GetRaisedException(PyThreadState *tstate);

#define _PyErr_SetRaisedException PyTSAN__PyErr_SetRaisedException
void PyTSAN__PyErr_SetRaisedException(PyThreadState *tstate, PyObject *exc);

#define _PyErr_GetTopmostException PyTSAN__PyErr_GetTopmostException
_PyErr_StackItem* PyTSAN__PyErr_GetTopmostException(PyThreadState *tstate);

#define _PyErr_SetImportErrorWithNameFrom PyTSAN__PyErr_SetImportErrorWithNameFrom
PyObject* PyTSAN__PyErr_SetImportErrorWithNameFrom(PyObject *msg, PyObject *name, PyObject *path, PyObject* from_name);

#define _PyModuleSpec_IsInitializing PyTSAN__PyModuleSpec_IsInitializing
int PyTSAN__PyModuleSpec_IsInitializing(PyObject *spec);

#define _PyBuildSlice_ConsumeRefs PyTSAN__PyBuildSlice_ConsumeRefs
PyObject * PyTSAN__PyBuildSlice_ConsumeRefs(PyObject *start, PyObject *stop);

#define _PyStack_UnpackDict PyTSAN__PyStack_UnpackDict
PyObject *const *
PyTSAN__PyStack_UnpackDict(PyThreadState *tstate,
                    PyObject *const *args, Py_ssize_t nargs,
                    PyObject *kwargs, PyObject **p_kwnames);

#define _PyStack_UnpackDict_FreeNoDecRef PyTSAN__PyStack_UnpackDict_FreeNoDecRef
void PyTSAN__PyStack_UnpackDict_FreeNoDecRef(PyObject *const *stack, PyObject *kwnames);

#define _Py_CheckRecursiveCallPy PyTSAN__Py_CheckRecursiveCallPy
int PyTSAN__Py_CheckRecursiveCallPy(PyThreadState *tstate);

#define _PyDict_NotifyEvent PyTSAN__PyDict_NotifyEvent
uint64_t PyTSAN__PyDict_NotifyEvent(PyInterpreterState *interp, PyDict_WatchEvent event,
                                    PyDictObject *mp, PyObject *key, PyObject *value);

//
// PyTSAN disables specialization. Stubs are provided for all specialization functions.
//

#define _Py_Specialize_UnpackSequence PyTSAN__Py_Specialize_UnpackSequence
void PyTSAN__Py_Specialize_UnpackSequence(PyObject *seq, _Py_CODEUNIT *instr, int oparg);

#define _Py_Specialize_ForIter PyTSAN__Py_Specialize_ForIter
void PyTSAN__Py_Specialize_ForIter(PyObject *iter, _Py_CODEUNIT *instr, int oparg);

#define _Py_Specialize_StoreSubscr PyTSAN__Py_Specialize_StoreSubscr
void PyTSAN__Py_Specialize_StoreSubscr(PyObject *container, PyObject *sub, _Py_CODEUNIT *instr);

#define _Py_Specialize_BinarySubscr PyTSAN__Py_Specialize_BinarySubscr
void PyTSAN__Py_Specialize_BinarySubscr(PyObject *sub, PyObject *container, _Py_CODEUNIT *instr);

#define _Py_Specialize_BinaryOp PyTSAN__Py_Specialize_BinaryOp
void PyTSAN__Py_Specialize_BinaryOp(PyObject *lhs, PyObject *rhs, _Py_CODEUNIT *instr, int oparg, PyObject **locals);

#define _Py_Specialize_Call PyTSAN__Py_Specialize_Call
void PyTSAN__Py_Specialize_Call(PyObject *callable, _Py_CODEUNIT *instr, int nargs);

#define _Py_Specialize_CompareOp PyTSAN__Py_Specialize_CompareOp
void PyTSAN__Py_Specialize_CompareOp(PyObject *lhs, PyObject *rhs, _Py_CODEUNIT *instr, int oparg);

#define _Py_Specialize_LoadAttr PyTSAN__Py_Specialize_LoadAttr
void PyTSAN__Py_Specialize_LoadAttr(PyObject *owner, _Py_CODEUNIT *instr, PyObject *name);

#define _Py_Specialize_LoadGlobal PyTSAN__Py_Specialize_LoadGlobal
void PyTSAN__Py_Specialize_LoadGlobal(PyObject *globals, PyObject *builtins, _Py_CODEUNIT *instr, PyObject *name);

#define _Py_Specialize_LoadSuperAttr PyTSAN__Py_Specialize_LoadSuperAttr
void PyTSAN__Py_Specialize_LoadSuperAttr(PyObject *global_super, PyObject *cls, _Py_CODEUNIT *instr, int load_method);

#define _Py_Specialize_ToBool PyTSAN__Py_Specialize_ToBool
void PyTSAN__Py_Specialize_ToBool(PyObject *value, _Py_CODEUNIT *instr);

#define _Py_Specialize_Send PyTSAN__Py_Specialize_Send
void PyTSAN__Py_Specialize_Send(PyObject *receiver, _Py_CODEUNIT *instr);

#define _Py_Specialize_ContainsOp PyTSAN__Py_Specialize_ContainsOp
void PyTSAN__Py_Specialize_ContainsOp(PyObject *value, _Py_CODEUNIT *instr);

#define _Py_Specialize_StoreAttr PyTSAN__Py_Specialize_StoreAttr
void PyTSAN__Py_Specialize_StoreAttr(PyObject *owner, _Py_CODEUNIT *instr, PyObject *name);

//
// We don't support instrumentation. Stubs are provided that raise an exception
// when called.
//
#define _PyInstrumentation_MISSING (*PyTSAN__PyInstrumentation_MISSING)
extern PyObject *PyTSAN__PyInstrumentation_MISSING;

#define _PyInstrumentation_DISABLE (*PyTSAN__PyInstrumentation_DISABLE)
extern PyObject *PyTSAN__PyInstrumentation_DISABLE;

#define _Py_Instrument PyTSAN__Py_Instrument
int PyTSAN__Py_Instrument(PyCodeObject *code, PyInterpreterState *interp);

#define _Py_call_instrumentation PyTSAN__Py_call_instrumentation
int PyTSAN__Py_call_instrumentation(PyThreadState *tstate, int event,
                                    _PyInterpreterFrame *frame, _Py_CODEUNIT *instr);

#define _Py_call_instrumentation_exc2 PyTSAN__Py_call_instrumentation_exc2
void
PyTSAN__Py_call_instrumentation_exc2(
    PyThreadState *tstate, int event,
    _PyInterpreterFrame *frame, _Py_CODEUNIT *instr, PyObject *arg0, PyObject *arg1);

#define _Py_call_instrumentation_arg PyTSAN__Py_call_instrumentation_arg
int
PyTSAN__Py_call_instrumentation_arg(
    PyThreadState *tstate, int event,
    _PyInterpreterFrame *frame, _Py_CODEUNIT *instr, PyObject *arg);

#define _Py_call_instrumentation_2args PyTSAN__Py_call_instrumentation_2args
int
_Py_call_instrumentation_2args(
    PyThreadState *tstate, int event,
    _PyInterpreterFrame *frame, _Py_CODEUNIT *instr, PyObject *arg0, PyObject *arg1);

#define _Py_call_instrumentation_instruction PyTSAN__Py_call_instrumentation_instruction
int
PyTSAN__Py_call_instrumentation_instruction(PyThreadState *tstate, _PyInterpreterFrame* frame, _Py_CODEUNIT *instr);

#define _Py_call_instrumentation_line PyTSAN__Py_call_instrumentation_line
int
PyTSAN__Py_call_instrumentation_line(PyThreadState *tstate, _PyInterpreterFrame* frame, _Py_CODEUNIT *instr, _Py_CODEUNIT *prev);

#define _Py_call_instrumentation_jump PyTSAN__Py_call_instrumentation_jump
_Py_CODEUNIT *
PyTSAN__Py_call_instrumentation_jump(
    PyThreadState *tstate, int event,
    _PyInterpreterFrame *frame, _Py_CODEUNIT *instr, _Py_CODEUNIT *target);
