//! Embed every replay fixture so the targets can use them as templates.
use std::{env, fs, path::PathBuf};

fn main() {
    let fixtures = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../tests/fixtures");
    println!("cargo:rerun-if-changed={}", fixtures.display());
    let mut names: Vec<_> = fs::read_dir(&fixtures)
        .expect("tests/fixtures")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "ndjson")
        })
        .collect();
    names.sort();
    let mut source = String::from("[\n");
    for path in names {
        let name = path.file_stem().unwrap().to_string_lossy();
        let path = path.canonicalize().unwrap();
        source.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            path.display().to_string()
        ));
    }
    source.push(']');
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("fixtures.rs");
    fs::write(out, source).expect("write fixtures.rs");
}
