//! macOS only: the prebuilt ONNX Runtime (via `ort`) uses `__isPlatformVersionAtLeast` from clang's
//! runtime library, which rustc doesn't link (`-nodefaultlibs`). Add it explicitly. No-op elsewhere.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let Ok(out) = Command::new("clang").arg("--print-resource-dir").output() else { return };
    let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("lib/darwin/libclang_rt.osx.a");
    if dir.exists() {
        println!("cargo:rustc-link-arg={}", dir.display());
    }
}
