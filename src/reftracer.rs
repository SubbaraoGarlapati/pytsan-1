// Hooks for the PyRefTracer API (Python 3.13+)
// (https://docs.python.org/3/c-api/init.html#reference-tracing)

use pyo3::ffi::PyObject;
use std::ffi::{c_int, c_void};
use std::sync::{Mutex, Once};

// Enum version of the int used for the event in the PyRefTracer API.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RefTracerEvent {
    Create = 0,  // PyRefTracer_CREATE
    Destroy = 1,  // PyRefTracer_DESTROY
}

pub type RefTracerCallback = fn(usize, RefTracerEvent);

static CALLBACKS: Mutex<Vec<RefTracerCallback>> = Mutex::new(Vec::new());

static INIT: Once = Once::new();

type PyRefTracer =
    Option<extern "C" fn(*mut PyObject, RefTracerEvent, *mut c_void) -> c_int>;

unsafe extern "C" {
    fn PyRefTracer_SetTracer(tracer: PyRefTracer, data: *mut c_void) -> c_int;
}

// Register a callback for PyRefTracer events.
//
// The first registration initializes the PyRefTracer hook. The callbacks
// are not allowed to create or destroy Python objects, or otherwise cause a
// re-entrant call.
//
// TODO: figure out if we need unregistration, and whether having multiple
// callbacks is ever necessary.
pub fn register_reftracer_callback(callback: RefTracerCallback) {
    {
        let mut callbacks = CALLBACKS.lock().unwrap();
        callbacks.push(callback);
    }

    INIT.call_once(|| unsafe {
        PyRefTracer_SetTracer(Some(pytsan_reftracer), std::ptr::null_mut());
    });
}

extern "C" fn pytsan_reftracer(
    obj: *mut PyObject,
    event: RefTracerEvent,
    _data: *mut c_void,
) -> c_int {
    let addr = obj as usize;
    for callback in CALLBACKS.lock().unwrap().iter() {
        callback(addr, event);
    }
    0
}
