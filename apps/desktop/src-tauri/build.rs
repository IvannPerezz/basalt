//! Injects the app identity into the Tauri config and restricts the callable commands.

use std::error::Error;

/// Every command of the UI. Each one also needs a permission in `capabilities/main.json`.
const COMMANDS: &[&str] = &[
    "app_info",
    "find_update",
    "install_update",
    "tell",
    "instances",
    "create_instance",
    "edit_instance",
    "duplicate_instance",
    "delete_instance",
    "install_instance",
    "play_instance",
    "stop_instance",
    "game_versions",
    "loader_games",
    "loader_versions",
    "console",
    "logs",
    "read_log",
    "share_log",
    "unshare_log",
    "create_shortcut",
    "settings",
    "save_settings",
    "detect_java",
    "check_java",
    "storage",
    "clear_unused",
    "data_folder",
    "plan_move",
    "move_data",
    "remove_left_data",
    "missing_data_folder",
    "find_data_folder",
    "save_diagnosis",
    "remove_java",
    "clear_cache",
    "search_content",
    "content_categories",
    "wait_for_files",
    "look_for_files",
    "project",
    "project_names",
    "project_versions",
    "project_version",
    "project_changes",
    "content",
    "identify_content",
    "worlds",
    "world_list",
    "back_up_world",
    "delete_world",
    "backups",
    "restore_backup",
    "recent_places",
    "list_files",
    "bring_files",
    "read_file",
    "save_file",
    "create_file",
    "rename_file",
    "delete_file",
    "read_picture",
    "screenshots",
    "servers",
    "save_server",
    "remove_server",
    "server_status",
    "plan_content",
    "install_content",
    "check_updates",
    "enable_content",
    "lock_content",
    "group_content",
    "remove_content",
    "import_content",
    "undo_content",
    "plan_game",
    "change_game",
    "plan_pack",
    "close_pack",
    "create_pack",
    "pack_update",
    "update_pack",
    "unlink_pack",
    "export_choices",
    "export_pack",
    "other_launchers",
    "other_instances",
    "import_instance",
    "curseforge_key",
    "set_curseforge_key",
    "choose",
    "take_opening",
    "open_place",
    "accounts",
    "account_face",
    "refresh_account",
    "plugin_servers",
    "guess_server",
    "save_plugin_server",
    "forget_plugin_server",
    "plugins",
    "identify_plugins",
    "plan_plugins",
    "install_plugins",
    "import_plugins",
    "enable_plugins",
    "remove_plugins",
    "plugin_updates",
    "undo_plugins",
    "use_account",
    "skins",
    "read_skin",
    "player_skin",
    "game_skins",
    "game_textures",
    "add_skin",
    "edit_skin",
    "remove_skin",
    "worn_skins",
    "account_skin",
    "account_look",
    "remove_account",
    "sign_in",
    "start_device_sign_in",
    "finish_device_sign_in",
    "cancel_sign_in",
];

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
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
