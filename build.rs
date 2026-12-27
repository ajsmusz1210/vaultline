//! Gives the Windows program its icon and name.
fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.o");
    let ok = std::process::Command::new("x86_64-w64-mingw32-windres").args(["assets/vaultline.rc", "-O", "coff", "-o"]).arg(&out).status().is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    } else {
        println!("cargo:warning=windres not found, so the program has no icon");
    }
}
