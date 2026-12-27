use std::{env, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    for name in ["assets.rc", "app.manifest", "../app.ico"] {
        println!("cargo:rerun-if-changed={name}");
    }
    let out = env::var("OUT_DIR").unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let file = format!("{out}/assets.{}", if msvc { "res" } else { "o" });
    let result = if msvc {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
        Command::new("rc.exe")
            .args(["/nologo", &format!("/fo{file}"), "assets.rc"])
            .status()
    } else {
        Command::new("x86_64-w64-mingw32-windres")
            .args(["-i", "assets.rc", "-O", "coff", "-o", &file])
            .status()
    };
    assert!(result.expect("Windows resource compiler").success());
    println!("cargo:rustc-link-arg-bins={file}");
}
