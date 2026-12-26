use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=res/misc/brain/app-icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("res").join("misc").join("brain").join("app-icon.ico");
    if !ico_path.exists() {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("app_icon.rc");
    // Forward slashes work cleanly in both GNU windres and MSVC rc.exe
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!("1 ICON \"{}\"\n", ico_escaped);
    fs::write(&rc_path, rc_content).expect("write app_icon.rc");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let obj_path = out_dir.join("app_icon.o");
        let status = Command::new("windres")
            .args([
                rc_path.to_str().unwrap(),
                "-O",
                "coff",
                "-o",
                obj_path.to_str().unwrap(),
            ])
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg={}", obj_path.display());
            } else {
                println!("cargo:warning=windres failed to embed Windows app icon");
            }
        } else {
            println!("cargo:warning=windres not found in PATH; skipping Windows .exe icon embed");
        }
    } else if target_env == "msvc" {
        let res_path = out_dir.join("app_icon.res");
        let status = Command::new("rc.exe")
            .args(["/fo", res_path.to_str().unwrap(), rc_path.to_str().unwrap()])
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg={}", res_path.display());
            }
        }
    }
}
