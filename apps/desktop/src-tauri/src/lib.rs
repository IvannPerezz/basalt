//! Tauri shell. Commands only validate, delegate to the core crates and convert errors.

mod commands;

use basalt_core::{identity, task::TaskEvent};
use serde::Serialize;
use tauri::{WebviewUrl, WebviewWindowBuilder};
use tauri_specta::{Builder, collect_commands, collect_events};

/// Task event as seen by the frontend.
#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct TaskUpdate(pub TaskEvent);

fn ipc() -> Builder<tauri::Wry> {
    Builder::new()
        .commands(collect_commands![commands::app_info])
        .events(collect_events![TaskUpdate])
        // Only byte counts use u64; they stay far below 2^53.
        .dangerously_cast_bigints_to_number()
        // Types only travel from Rust to the UI, so one shape per type is enough.
        .disable_serde_phases()
}

/// Starts the desktop app and blocks until it exits.
///
/// # Errors
/// Returns an error if the webview or the main window cannot be created.
pub fn run() -> tauri::Result<()> {
    let ipc = ipc();
    tauri::Builder::default()
        .invoke_handler(ipc.invoke_handler())
        .setup(move |app| {
            ipc.mount_events(app)?;
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(identity::NAME)
                .inner_size(1280.0, 800.0)
                .min_inner_size(900.0, 600.0);
            // macOS keeps its own buttons over the page. Elsewhere the page draws them.
            #[cfg(target_os = "macos")]
            let window = window
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true);
            #[cfg(not(target_os = "macos"))]
            let window = window.decorations(false);
            window.build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Fails when the committed bindings are stale. Set `UPDATE_BINDINGS=1` to rewrite them.
    #[test]
    fn typescript_bindings_are_up_to_date() {
        let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/ipc/bindings.ts");
        let generated = std::env::temp_dir().join(format!("bindings-{}.ts", std::process::id()));
        ipc()
            .export(specta_typescript::Typescript::default(), &generated)
            .unwrap();
        let fresh = std::fs::read_to_string(&generated)
            .unwrap()
            .replace("\r\n", "\n");
        std::fs::remove_file(&generated).unwrap();

        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            std::fs::write(&committed, &fresh).unwrap();
        }
        let current = std::fs::read_to_string(&committed)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            current == fresh,
            "bindings.ts is stale: run UPDATE_BINDINGS=1 cargo test -p basalt-desktop"
        );
    }
}
