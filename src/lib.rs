use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use std::env;
use std::ffi::c_int;
use std::sync::OnceLock;

pub mod linecache;
pub mod race_detector;
pub mod reftracer;
pub mod stack;
pub mod suppressions;
pub mod thread;
pub mod vector_clock;

static INIT_SUCCEEDED: OnceLock<bool> = OnceLock::new();

unsafe extern "C" {
    fn PyTSAN_InitInterp() -> c_int;
    fn PyTSAN_InitHooks() -> c_int;
    fn PyTSAN_InitTSS() -> c_int;
}

// Parse PYTSAN_OPTIONS environment variable and apply settings.
// Format: "key1=value1:key2=value2" (colon-separated key=value pairs).
// Supported options:
//   - suppressions=/path/to/file.txt
// TODO: factor this out of lib.rs and represent global options somehow.
fn apply_options_from_env() {
    let options = match env::var("PYTSAN_OPTIONS") {
        Ok(val) => val,
        Err(_) => return,
    };

    for option in options.split(':') {
        let option = option.trim();
        if option.is_empty() {
            continue;
        }

        if let Some(path) = option.strip_prefix("suppressions=") {
            if let Err(e) = suppressions::load_suppressions(path) {
                eprintln!("pytsan: failed to load suppressions from {}: {}", path, e);
            }
        }
    }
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
        apply_options_from_env();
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
#[pyo3(signature = (suppressions=None))]
fn enable(py: Python, suppressions: Option<&str>) -> PyResult<()> {
    if let Some(path) = suppressions {
        suppressions::load_suppressions(path)
            .map_err(|e| PyRuntimeError::new_err(format!("Failed to load suppressions: {}", e)))?;
    }
    initialize(py)
}

#[pymodule(gil_used = false)]
#[pyo3(name = "_pytsan")]
fn pytsan(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(enable, m)?)
}
