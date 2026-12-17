use std::{env, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let wasm = root.join("target/wasm32-unknown-unknown/release/forma_synth.wasm");
    if !wasm.is_file() {
        panic!("Build the synth first with python3 scripts/build.py");
    }
    println!("cargo:rustc-env=FORMA_WASM={}", wasm.display());
    println!("cargo:rerun-if-changed={}", wasm.display());
    println!("cargo:rerun-if-changed=web");
}
