//! Sets `MCT_OBSIDIAN_RENDERER` to a digest of every source the vault notes
//! are rendered from: this crate, the index that queries the rows and the
//! core types they use. A vault stamped by another build is rendered again.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let mut files = Vec::new();
    for dir in ["src", "../mct-index/src", "../mct-core/src"] {
        let dir = manifest.join(dir);
        println!("cargo:rerun-if-changed={}", dir.display());
        collect(&dir, &mut files);
    }
    files.sort();
    let mut hash = hmac_sha256::Hash::new();
    hash.update(env!("CARGO_PKG_VERSION"));
    for file in &files {
        let bytes = fs::read(file).expect("readable source");
        // The relative path keeps the digest the same across checkouts.
        let name = file.strip_prefix(&manifest).unwrap_or(file);
        hash.update(name.to_string_lossy().as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(&bytes);
    }
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    println!("cargo:rustc-env=MCT_OBSIDIAN_RENDERER={digest}");
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("readable directory").path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}
