//! Packs the pictures of the finished models into the library. A new picture is only a new file in
//! `art/models`, named by its content id, such as `machine.hearth.png`.

use std::fmt::Write;
use std::path::Path;

fn main() {
    list("art/models", "png", "models.rs");
    // The same things three times as fine, for where one is shown alone.
    list("art/large", "webp", "large.rs");
    // What each of those is put together from.
    list("art/parts", "webp", "parts.rs");
    // The parts of tools, one over the other, and their lines.
    list("art/tools", "webp", "tools.rs");
}

fn list(folder: &str, kind: &str, to: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut all: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
    all.retain(|p| p.extension().is_some_and(|e| e == kind));
    all.sort();
    let mut out = String::from("&[\n");
    for path in all {
        let key = path.file_stem().unwrap().to_string_lossy();
        writeln!(out, "    ({key:?}, include_bytes!({:?})),", path.canonicalize().unwrap().display().to_string())
            .unwrap();
    }
    out.push(']');
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join(to), out).unwrap();
}
