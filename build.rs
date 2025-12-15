use pyo3_build_config::PythonVersion;
use std::path::Path;

fn main() {
    let interp_config = pyo3_build_config::get();
    if interp_config.version != PythonVersion::PY313 {
        panic!("Only Python 3.13 is supported right now");
    }
    const SCRIPT: &str = r#"
import sysconfig
print(sysconfig.get_config_var("CONFINCLUDEPY"))
"#;
    let output = interp_config.run_python_script(SCRIPT).unwrap();
    let python_include_dir = Path::new(output.trim());
    cc::Build::new()
        .file("c_src/interp/3.13/stubs.c")
        .file("c_src/interp/3.13/interp.c")
        .file("c_src/hooks.c")
        .file("c_src/pytsan.c")
        .include(python_include_dir)
        .include("c_src")
        .define("Py_BUILD_CORE_MODULE", None)
        .compile("pytsan_interp");
}
