use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BOBA_WIN_DEPS_DIR");
    println!("cargo:rustc-check-cfg=cfg(raylib_mesh_v6)");
    println!("cargo:rustc-check-cfg=cfg(raylib_mesh_v55)");
    println!("cargo:rustc-check-cfg=cfg(raylib_legacy_mouse_ray)");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    // Voice chat audio devices: vendored miniaudio, OS audio libraries are loaded at runtime.
    println!("cargo:rerun-if-changed=native");
    cc::Build::new()
        .file("native/audio.c")
        .opt_level(2)
        .warnings(false)
        .flag_if_supported("-Wno-unused-function")
        .compile("boba_audio");
    if target_os == "linux" {
        println!("cargo:rustc-link-lib=dl");
        println!("cargo:rustc-link-lib=pthread");
        println!("cargo:rustc-link-lib=m");
    }
    let mut include_paths: Vec<PathBuf> = Vec::new();
    let mut version_hint = String::new();

    if target_os == "windows" {
        let deps_dir = env::var("BOBA_WIN_DEPS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("target/win64-deps"));
        println!(
            "cargo:rustc-link-search=native={}",
            deps_dir.join("lib").display()
        );
        // Link static raylib BEFORE Win32 user32/gdi32 so Raylib's CloseWindow/ShowCursor win!
        println!("cargo:rustc-link-lib=static=raylib");
        println!("cargo:rustc-link-lib=opengl32");
        println!("cargo:rustc-link-lib=gdi32");
        println!("cargo:rustc-link-lib=winmm");
        println!("cargo:rustc-link-lib=shell32");
        println!("cargo:rustc-link-lib=user32");
        include_paths.push(deps_dir.join("include"));
    } else {
        if target_os == "macos" {
            println!("cargo:rustc-link-lib=framework=OpenGL");
        } else if target_os == "linux" {
            println!("cargo:rustc-link-lib=GL");
        }

        if let Ok(lib) = pkg_config::Config::new().probe("raylib") {
            version_hint = lib.version;
            include_paths = lib.include_paths;
        } else {
            if target_os == "macos" {
                println!("cargo:rustc-link-search=native=/opt/homebrew/lib");
                println!("cargo:rustc-link-search=native=/usr/local/lib");
                include_paths.push(PathBuf::from("/opt/homebrew/include"));
                include_paths.push(PathBuf::from("/usr/local/include"));
            } else if target_os == "linux" {
                include_paths.push(PathBuf::from("/usr/include"));
                include_paths.push(PathBuf::from("/usr/local/include"));
                println!("cargo:rustc-link-lib=m");
                println!("cargo:rustc-link-lib=pthread");
                println!("cargo:rustc-link-lib=dl");
                println!("cargo:rustc-link-lib=rt");
                println!("cargo:rustc-link-lib=X11");
            }
            println!("cargo:rustc-link-lib=raylib");
        }
    }

    // Detect exact Raylib Mesh ABI (5.0 vs 5.5 vs 6.0+) & GetScreenToWorldRay availability
    let mut is_v6 = version_hint.starts_with("6.");
    let mut is_v55 = version_hint.starts_with("5.5");
    let mut has_screen_to_world_ray = is_v6 || is_v55;

    for dir in &include_paths {
        let header = dir.join("raylib.h");
        if let Ok(src) = std::fs::read_to_string(&header) {
            if src.contains("#define RAYLIB_VERSION_MAJOR 6") {
                is_v6 = true;
                is_v55 = false;
            } else if src.contains("Matrix *boneMatrices;") {
                is_v6 = false;
                is_v55 = true;
            } else {
                is_v6 = false;
                is_v55 = false;
            }
            has_screen_to_world_ray = src.contains("GetScreenToWorldRay(");
            break;
        }
    }

    if is_v6 {
        println!("cargo:rustc-cfg=raylib_mesh_v6");
    } else if is_v55 {
        println!("cargo:rustc-cfg=raylib_mesh_v55");
    }
    if !has_screen_to_world_ray {
        println!("cargo:rustc-cfg=raylib_legacy_mouse_ray");
    }
}
