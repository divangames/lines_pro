use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/linea.ico");
    println!("cargo:rerun-if-changed=assets/linea.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("linea-icon.o");
    let status = Command::new("x86_64-w64-mingw32-windres")
        .args(["-i", "assets/linea.rc", "-O", "coff", "-o"])
        .arg(&out).status().expect("Windows icon resource compiler is required");
    assert!(status.success(), "Icon resource compilation failed");
    println!("cargo:rustc-link-arg={}", out.display());
}
