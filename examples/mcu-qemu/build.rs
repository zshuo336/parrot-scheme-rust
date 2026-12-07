fn main() {
    let directory = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg=-T{directory}/link.x");
    println!("cargo:rerun-if-changed=link.x");
    if std::env::var_os("CARGO_FEATURE_BASE_PROFILE").is_some() {
        println!("cargo:rustc-link-arg=--defsym=_configured_heap_bytes=1048576");
    }
    if std::env::var_os("CARGO_FEATURE_INTERNAL_HEAP").is_some() {
        println!("cargo:rustc-link-arg=--defsym=_use_internal_heap=1");
    }
    println!("cargo:rerun-if-env-changed=SCHEME_MCU_CORPUS");
    let output = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("shared.rs");
    if let Some(source) = std::env::var_os("SCHEME_MCU_CORPUS") {
        println!(
            "cargo:rerun-if-changed={}",
            std::path::Path::new(&source).display()
        );
        std::fs::copy(source, output).unwrap();
    } else {
        std::fs::write(output, "const SHARED_CASES: &[SharedCase] = &[];\n").unwrap();
    }
}
