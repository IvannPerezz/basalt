//! Exposes `identity.json`, the single source of the app identity, as compile-time variables.

use std::error::Error;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Identity {
    name: String,
    identifier: String,
    msa_client_id: String,
    /// Empty until there is one.
    discord_app_id: String,
    /// Empty until there is one.
    updater_key: String,
    deep_link_scheme: String,
    repository: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = "../../identity.json";
    println!("cargo::rerun-if-changed={path}");
    let id: Identity = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    println!("cargo::rustc-env=APP_NAME={}", id.name);
    println!("cargo::rustc-env=APP_IDENTIFIER={}", id.identifier);
    println!("cargo::rustc-env=APP_MSA_CLIENT_ID={}", id.msa_client_id);
    println!(
        "cargo::rustc-env=APP_DEEP_LINK_SCHEME={}",
        id.deep_link_scheme
    );
    println!("cargo::rustc-env=APP_DISCORD_APP_ID={}", id.discord_app_id);
    println!("cargo::rustc-env=APP_UPDATER_KEY={}", id.updater_key);
    println!("cargo::rustc-env=APP_REPOSITORY={}", id.repository);
    Ok(())
}
