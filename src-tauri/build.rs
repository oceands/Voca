use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn copy_runtime_libs(src_dir: &Path, dest_dir: &Path) {
    let Ok(entries) = fs::read_dir(src_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_runtime_lib = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "dll" | "so" | "dylib"))
            .unwrap_or(false);
        if is_runtime_lib {
            if let Some(name) = path.file_name() {
                let _ = fs::copy(&path, dest_dir.join(name));
            }
        }
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=DEP_TRANSCRIBE_CPP_RUNTIME_DIR");
    println!("cargo:rerun-if-env-changed=DEP_TRANSCRIBE_CPP_MODULE_DIR");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    println!("cargo:rerun-if-changed=icons/128x128.png");
    println!("cargo:rerun-if-changed=icons/128x128@2x.png");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let stage_dir = manifest_dir.join("transcribe-libs");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    let _ = fs::create_dir_all(&stage_dir);

    for var in [
        "DEP_TRANSCRIBE_CPP_RUNTIME_DIR",
        "DEP_TRANSCRIBE_CPP_MODULE_DIR",
    ] {
        if let Some(val) = env::var_os(var) {
            copy_runtime_libs(Path::new(&val), &stage_dir);
        }
    }

    tauri_build::build();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
        if let Ok(out) = std::process::Command::new("xcrun")
            .args(["--find", "clang"])
            .output()
        {
            if out.status.success() {
                let clang = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if let Ok(res_out) = std::process::Command::new(&clang)
                    .arg("-print-resource-dir")
                    .output()
                {
                    if res_out.status.success() {
                        let res_dir = PathBuf::from(
                            String::from_utf8_lossy(&res_out.stdout).trim().to_string(),
                        );
                        let darwin_lib = res_dir.join("lib").join("darwin");
                        if darwin_lib.join("libclang_rt.osx.a").is_file() {
                            println!("cargo:rustc-link-search=native={}", darwin_lib.display());
                            println!("cargo:rustc-link-lib=static=clang_rt.osx");
                        }
                    }
                }
            }
        }
    }
}
