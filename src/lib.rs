use pyo3::exceptions::{PyIOError, PyRuntimeError};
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

struct Options {
    log: Option<String>,
    suppressions: Option<String>,
}

// Parse PYTSAN_OPTIONS environment variable and apply settings.
// Format: "key1=value1:key2=value2" (colon-separated key=value pairs).
// Supported options:
//   - log=/path/to/file.txt
//   - suppressions=/path/to/file.txt
fn parse_options_from_env() -> Options {
    let mut result = Options {
        log: None,
        suppressions: None,
    };
    if let Ok(options) = env::var("PYTSAN_OPTIONS") {
        for option in options.split(':') {
            let option = option.trim();
            if option.is_empty() {
                continue;
            }
            if let Some((name, val)) = option.split_once("=") {
                match name {
                    "log" => result.log = Some(val.to_string()),
                    "suppressions" => result.suppressions = Some(val.to_string()),
                    _ => {
                        eprintln!("Unknown option: {name}");
                    }
                }
            }
        }
    }
    result
}

fn initialize(py: Python, options: &Options) -> PyResult<()> {
    let ok = *INIT_SUCCEEDED.get_or_init(|| {
        if let Err(err) = race_detector::init_race_log(&options.log) {
            let path = options.log.clone().unwrap_or("stderr".to_string());
            PyIOError::new_err(format!("Failed opening {0}: {1}", path, err.to_string()))
                .restore(py);
            return false;
        }
        if options.suppressions.is_some() {
            if let Err(err) =
                suppressions::load_suppressions(options.suppressions.as_ref().unwrap())
            {
                PyRuntimeError::new_err(format!("Failed to load suppressions: {}", err))
                    .restore(py);
                return false;
            }
        }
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
#[pyo3(signature = (*, log=None, suppressions=None))]
fn enable(py: Python, log: Option<String>, suppressions: Option<String>) -> PyResult<()> {
    let mut options = parse_options_from_env();
    // Keyword argument takes precedence over environment variable
    if log.is_some() {
        options.log = log;
    }
    if suppressions.is_some() {
        options.suppressions = suppressions;
    }
    initialize(py, &options)
}

#[pymodule(gil_used = false)]
#[pyo3(name = "_pytsan")]
fn pytsan(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(enable, m)?)
}
