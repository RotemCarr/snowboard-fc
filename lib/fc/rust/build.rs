//! Generates `fc/<module>.h` for each module, from `src/<module>.rs` and `src/ffi/<module>.rs`.
use std::{env, path::PathBuf};

const MODULES: [&str; 2] = ["arming", "axis_stats"];

fn main() {
    let crate_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    // Set by lib/fc/rust.cmake; a plain cargo build keeps the headers in target/.
    let out_dir = env::var_os("HEADER_OUT_DIR").or_else(|| env::var_os("OUT_DIR")).unwrap();
    let config = cbindgen::Config::from_file(crate_dir.join("cbindgen.toml")).unwrap();

    for module in MODULES {
        cbindgen::Builder::new()
            .with_config(config.clone())
            .with_src(crate_dir.join(format!("src/{module}.rs")))
            .with_src(crate_dir.join(format!("src/ffi/{module}.rs")))
            .generate()
            .unwrap_or_else(|e| panic!("cbindgen failed for {module}: {e}"))
            .write_to_file(PathBuf::from(&out_dir).join(format!("fc/{module}.h")));
    }

    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=cbindgen.toml");
    println!("cargo:rerun-if-env-changed=HEADER_OUT_DIR");
}
