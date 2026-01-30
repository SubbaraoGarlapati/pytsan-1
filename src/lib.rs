use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use std::ffi::c_int;
use std::sync::OnceLock;

pub mod linecache;
pub mod race_detector;
pub mod reftracer;
pub mod thread;
pub mod vector_clock;

static INIT_SUCCEEDED: OnceLock<bool> = OnceLock::new();

unsafe extern "C" {
    fn PyTSAN_InitInterp() -> c_int;
    fn PyTSAN_InitHooks() -> c_int;
    fn PyTSAN_InitTSS() -> c_int;
}

fn initialize(py: Python) -> PyResult<()> {
    let ok = *INIT_SUCCEEDED.get_or_init(|| {
        unsafe {
            if PyTSAN_InitTSS() < 0 {
                return false;
            }
            if PyTSAN_InitHooks() < 0 {
                return false;
            }
            if PyTSAN_InitInterp() < 0 {
                return false;
            }
        }
        true
    });
    if ok {
        Ok(())
    } else {
        Err(PyErr::take(py)
            .unwrap_or_else(|| PyRuntimeError::new_err("Failed initializing PyTSAN")))
    }
}

#[pyfunction]
fn enable(py: Python) -> PyResult<()> {
    initialize(py)
}

#[pymodule(gil_used = false)]
#[pyo3(name = "_pytsan")]
fn pytsan(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(enable, m)?)
}
