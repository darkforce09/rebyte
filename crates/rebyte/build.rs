//! The emulator's 128-bit atomics come from libatomic on Linux (GCC does not inline them).
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-lib=atomic");
    }
}
