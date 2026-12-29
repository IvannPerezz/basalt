//! Injects the app identity into the Tauri config and restricts the callable commands.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let path = "../../../identity.json";
    println!("cargo::rerun-if-changed={path}");
    println!("cargo::rerun-if-env-changed=TAURI_CONFIG");

    // The Tauri CLI sets TAURI_CONFIG through scripts/tauri.mjs. Plain cargo commands do not,
    // so provide the same values here.
    if std::env::var_os("TAURI_CONFIG").is_none() {
        let id: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        let config = serde_json::json!({
            "productName": id["name"],
            "identifier": id["identifier"],
        })
        .to_string();
        println!("cargo::rustc-env=TAURI_CONFIG={config}");
        // SAFETY: the build script is single-threaded at this point.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("TAURI_CONFIG", config);
        }
    }

    // Declaring the commands makes each one require an explicit permission in `capabilities/`.
    let manifest = tauri_build::AppManifest::new().commands(&["app_info"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
