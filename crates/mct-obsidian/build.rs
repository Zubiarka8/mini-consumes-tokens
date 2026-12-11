//! Sets `MCT_OBSIDIAN_RENDERER` to a digest of every source the vault notes
//! are rendered from: this crate, the index that queries the rows and the
//! core types they use. A vault stamped by another build is rendered again.
//!
//! Outside the workspace (a packaged crate) the sibling sources are absent,
//! so no identity can be trusted: the variable is empty and every
//! publication renders in full, never reusing a stamped vault.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    // Cargo always sets the variable; without it no identity can be trusted.
    let identity = std::env::var_os("CARGO_MANIFEST_DIR")
        .and_then(|manifest| renderer_digest(&PathBuf::from(manifest)))
        .unwrap_or_default();
    println!("cargo:rustc-env=MCT_OBSIDIAN_RENDERER={identity}");
}

fn renderer_digest(manifest: &Path) -> Option<String> {
    let mut files = Vec::new();
    for (krate, dir) in [
        ("mct-obsidian", "."),
        ("mct-index", "../mct-index"),
        ("mct-core", "../mct-core"),
    ] {
        let dir = manifest.join(dir);
        println!("cargo:rerun-if-changed={}", dir.join("src").display());
        println!(
            "cargo:rerun-if-changed={}",
            dir.join("Cargo.toml").display()
        );
        // Only the workspace's own sibling crate counts, not whatever a
        // packaged layout happens to hold at that path.
        let toml = fs::read_to_string(dir.join("Cargo.toml")).ok()?;
        if !toml.contains(&format!("name = \"{krate}\"")) {
            return None;
        }
        collect(&dir.join("src"), &mut files)?;
    }
    files.sort();
    let mut hash = hmac_sha256::Hash::new();
    hash.update(env!("CARGO_PKG_VERSION"));
    for file in &files {
        let bytes = fs::read(file).ok()?;
        // The relative path keeps the digest the same across checkouts.
        let name = file.strip_prefix(manifest).unwrap_or(file);
        hash.update(name.to_string_lossy().as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(&bytes);
    }
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> Option<()> {
    for entry in fs::read_dir(dir).ok()? {
        let path = entry.ok()?.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Some(())
}
