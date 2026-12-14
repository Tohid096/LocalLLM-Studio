fn main() {
    // 1) standard Tauri scaffolding
    tauri_build::build();

    // 2) statically link the Cactus (Mirage) vision engine into the exe.
    //    engine/libcactus-<target>.a -> OUT_DIR/libcactus.a, resolved at link
    //    time; no DLL is shipped, no engine process is spawned for vision.
    let target = std::env::var("TARGET").unwrap_or_default();
    let arch = match target.as_str() {
        "x86_64-pc-windows-gnu" => Some("win"),
        "x86_64-unknown-linux-gnu" => Some("linux"),
        _ => None,
    };
    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    if let Some(arch) = arch {
        let src = manifest_dir.join("engine").join(format!("libcactus-{arch}.a"));
        if src.is_file() {
            let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
            let dst = out_dir.join("libcactus.a");
            if std::fs::copy(&src, &dst).is_ok() {
                println!("cargo:rustc-link-search=native={}", out_dir.display());
                println!("cargo:rustc-link-lib=static=cactus");
                println!("cargo:rerun-if-changed={}", src.display());
            }
        } else {
            println!("cargo:warning=libcactus-{arch}.a not found in engine/ - mirage FFI symbols will be unresolved");
        }
    }
}
