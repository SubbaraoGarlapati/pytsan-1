// Copyright (c) Meta Platforms, Inc. and affiliates.

// Hooks for the PyRefTracer API (Python 3.13+)
// (https://docs.python.org/3/c-api/init.html#reference-tracing)

use pyo3::ffi::PyObject;
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;

// Enum version of the int used for the event in the PyRefTracer API.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RefTracerEvent {
    Create = 0,  // PyRefTracer_CREATE
    Destroy = 1, // PyRefTracer_DESTROY
}

pub type RefTracerCallback = fn(usize, RefTracerEvent);

static CALLBACK: OnceLock<RefTracerCallback> = OnceLock::new();

type PyRefTracer = Option<extern "C" fn(*mut PyObject, RefTracerEvent, *mut c_void) -> c_int>;

unsafe extern "C" {
    fn PyRefTracer_SetTracer(tracer: PyRefTracer, data: *mut c_void) -> c_int;
}

// Register a callback for PyRefTracer events and initialize the hook.
//
// Must be called exactly once. The callback is not allowed to create or
// destroy Python objects, or otherwise cause a re-entrant call.
pub fn register_reftracer_callback(callback: RefTracerCallback) {
    CALLBACK.set(callback).unwrap();
    unsafe {
        PyRefTracer_SetTracer(Some(pytsan_reftracer), std::ptr::null_mut());
    }
}

extern "C" fn pytsan_reftracer(
    obj: *mut PyObject,
    event: RefTracerEvent,
    _data: *mut c_void,
) -> c_int {
    let callback = CALLBACK.get().unwrap();
    callback(obj as usize, event);
    0
}
