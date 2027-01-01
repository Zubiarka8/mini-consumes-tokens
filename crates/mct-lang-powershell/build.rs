//! Compiles the patched grammar in `grammar/` (see its README).

fn main() {
    let src = std::path::Path::new("grammar/src");
    let mut build = cc::Build::new();
    build.std("c11").include(src).warnings(false);
    // MSVC reads sources in the system code page without it.
    build.flag_if_supported("-utf-8");
    for file in ["parser.c", "scanner.c"] {
        let path = src.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }
    build.compile("mct-tree-sitter-powershell");
}
