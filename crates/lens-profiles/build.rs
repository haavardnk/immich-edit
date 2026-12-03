use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let db = manifest.join("data").join("db");
    println!("cargo::rerun-if-changed={}", db.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&db)
        .expect("lens database directory")
        .map(|entry| entry.expect("lens database entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "xml"))
        .collect();
    files.sort();
    let mut source = String::from("pub(super) const FILES: &[(&str, &str)] = &[\n");
    for path in &files {
        println!("cargo::rerun-if-changed={}", path.display());
        writeln!(
            source,
            "    ({:?}, include_str!({:?})),",
            file_name(path),
            path.display().to_string()
        )
        .expect("write to string");
    }
    source.push_str("];\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("bundled.rs");
    fs::write(out, source).expect("write bundled.rs");
}

fn file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .expect("UTF-8 file name")
}
