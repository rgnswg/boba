fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if pkg_config::Config::new().probe("libenet").is_ok() {
        return;
    }
    // Fallback for Homebrew macOS or standard Unix paths
    if cfg!(target_os = "macos") {
        println!("cargo:rustc-link-search=native=/opt/homebrew/lib");
        println!("cargo:rustc-link-search=native=/usr/local/lib");
    }
    println!("cargo:rustc-link-lib=enet");
}
