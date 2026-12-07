use std::env;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-env-changed=ORT_LIB_PATH");
    if let Some(dir) = env::var_os("ORT_LIB_PATH")
        && Path::new(&dir).join("libwebgpu_dawn.so").is_file()
    {
        println!("cargo::rustc-link-lib=dylib=webgpu_dawn");
    }
}
