use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BOBA_WIN_DEPS_DIR");
    println!("cargo:rerun-if-env-changed=BOBA_STATIC_DEPS_DIR");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    if target_os == "windows" {
        let deps_dir = env::var("BOBA_WIN_DEPS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("target/win64-deps"));
        println!(
            "cargo:rustc-link-search=native={}",
            deps_dir.join("lib").display()
        );
        println!("cargo:rustc-link-lib=static=enet");
        println!("cargo:rustc-link-lib=ws2_32");
        println!("cargo:rustc-link-lib=winmm");
        return;
    }

    if let Some(deps_dir) = env::var_os("BOBA_STATIC_DEPS_DIR") {
        let deps_dir = PathBuf::from(deps_dir);
        println!(
            "cargo:rustc-link-search=native={}",
            deps_dir.join("lib").display()
        );
        println!("cargo:rustc-link-lib=static=enet");
        return;
    }

    if pkg_config::Config::new().probe("libenet").is_ok() {
        return;
    }
    if target_os == "macos" {
        println!("cargo:rustc-link-search=native=/opt/homebrew/lib");
        println!("cargo:rustc-link-search=native=/usr/local/lib");
    }
    println!("cargo:rustc-link-lib=enet");
}
