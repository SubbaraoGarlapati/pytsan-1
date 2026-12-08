// Copyright (c) Meta Platforms, Inc. and affiliates.

use pyo3_build_config::PythonVersion;
use std::fs;
use std::path::Path;

// Not defined in pyo3-build-config yet
const PY314: PythonVersion = PythonVersion {
    major: 3,
    minor: 14,
};

fn main() {
    let interp_config = pyo3_build_config::get();
    if (interp_config.version != PythonVersion::PY313) && (interp_config.version != PY314) {
        panic!("Only Python 3.13 and 3.14 are supported right now");
    }
    const SCRIPT: &str = r#"
import sysconfig
print(sysconfig.get_path("platinclude"))
"#;
    let output = interp_config.run_python_script(SCRIPT).unwrap();
    let python_include_dir = Path::new(output.trim());
    let mut build = cc::Build::new();
    build
        .file("c_src/hooks.c")
        .file("c_src/pytsan.c")
        .include(python_include_dir)
        .include("c_src")
        .define("Py_BUILD_CORE_MODULE", None);

    // Add all .c files in in the appropriate interp directory
    for entry in fs::read_dir(format!("c_src/interp/{}", interp_config.version)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().map_or(false, |ext| ext == "c") {
            build.file(&path);
        }
    }

    build.compile("pytsan_interp");
}
