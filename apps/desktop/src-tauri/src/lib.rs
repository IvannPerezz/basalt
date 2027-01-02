//! Tauri shell. Commands only validate, delegate to the core crates and convert errors.

mod commands;
mod opening;
mod update;
mod window;

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use basalt_auth::SystemKeyStore;
use basalt_core::{
    error::{AppError, IpcError},
    identity,
    paths::DataDirs,
    task::TaskEvent,
};
use basalt_launcher::{Activity, Event, Events, InstanceView, Launcher};
use serde::Serialize;
use tauri::{AppHandle, Manager, RunEvent};
use tauri_specta::{Builder, Event as _, collect_commands, collect_events};

use commands::{Core, SignIn, Usual};
use opening::{OpeningArrived, Waiting};
use window::Playing;

/// From this size, the log of the app starts again and the one before stays apart.
const MAX_LOG: u64 = 1 << 20;

/// Task event as seen by the frontend.
#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct TaskUpdate(pub TaskEvent);

/// An instance is new or has changed.
#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct InstanceUpdate(pub InstanceView);

#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct InstanceRemoved(pub String);

/// Installing or starting an instance failed.
#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct InstanceProblem {
    instance: String,
    error: IpcError,
}

struct ToWindow(AppHandle);

impl Events for ToWindow {
    fn emit(&self, event: Event) {
        let app = &self.0;
        // Fails only while the window is closed, and it reads everything again when it opens.
        let sent = match event {
            Event::Task(event) => TaskUpdate(event).emit(app),
            Event::Instance(view) => {
                let running = matches!(view.activity, Some(Activity::Running { .. }));
                window::follow_game(app, &view.id, running);
                InstanceUpdate(*view).emit(app)
            }
            Event::Removed(id) => InstanceRemoved(id).emit(app),
            Event::Problem { instance, error } => InstanceProblem { instance, error }.emit(app),
        };
        if let Err(error) = sent {
            tracing::warn!(%error, "event not sent");
        }
    }
}

fn ipc() -> Builder<tauri::Wry> {
    Builder::new()
        .commands(collect_commands![
            commands::app_info,
            commands::find_update,
            commands::install_update,
            commands::tell,
            commands::instances,
            commands::create_instance,
            commands::edit_instance,
            commands::duplicate_instance,
            commands::delete_instance,
            commands::install_instance,
            commands::play_instance,
            commands::stop_instance,
            commands::game_versions,
            commands::loader_games,
            commands::loader_versions,
            commands::console,
            commands::logs,
            commands::read_log,
            commands::share_log,
            commands::unshare_log,
            commands::create_shortcut,
            commands::settings,
            commands::save_settings,
            commands::detect_java,
            commands::check_java,
            commands::storage,
            commands::clear_unused,
            commands::data_folder,
            commands::plan_move,
            commands::move_data,
            commands::remove_left_data,
            commands::missing_data_folder,
            commands::find_data_folder,
            commands::save_diagnosis,
            commands::remove_java,
            commands::clear_cache,
            commands::search_content,
            commands::content_categories,
            commands::wait_for_files,
            commands::look_for_files,
            commands::project,
            commands::project_names,
            commands::project_versions,
            commands::project_version,
            commands::project_changes,
            commands::content,
            commands::identify_content,
            commands::worlds,
            commands::world_list,
            commands::back_up_world,
            commands::delete_world,
            commands::backups,
            commands::restore_backup,
            commands::recent_places,
            commands::list_files,
            commands::bring_files,
            commands::read_file,
            commands::save_file,
            commands::create_file,
            commands::rename_file,
            commands::delete_file,
            commands::read_picture,
            commands::screenshots,
            commands::servers,
            commands::save_server,
            commands::remove_server,
            commands::server_status,
            commands::plan_content,
            commands::install_content,
            commands::check_updates,
            commands::enable_content,
            commands::lock_content,
            commands::group_content,
            commands::remove_content,
            commands::import_content,
            commands::undo_content,
            commands::plan_game,
            commands::change_game,
            commands::plan_pack,
            commands::close_pack,
            commands::create_pack,
            commands::pack_update,
            commands::update_pack,
            commands::unlink_pack,
            commands::export_choices,
            commands::export_pack,
            commands::other_launchers,
            commands::other_instances,
            commands::import_instance,
            commands::curseforge_key,
            commands::set_curseforge_key,
            commands::choose,
            commands::take_opening,
            commands::open_place,
            commands::accounts,
            commands::account_face,
            commands::refresh_account,
            commands::plugin_servers,
            commands::guess_server,
            commands::save_plugin_server,
            commands::forget_plugin_server,
            commands::plugins,
            commands::identify_plugins,
            commands::plan_plugins,
            commands::install_plugins,
            commands::import_plugins,
            commands::enable_plugins,
            commands::remove_plugins,
            commands::plugin_updates,
            commands::undo_plugins,
            commands::use_account,
            commands::skins,
            commands::read_skin,
            commands::player_skin,
            commands::game_skins,
            commands::game_textures,
            commands::add_skin,
            commands::edit_skin,
            commands::remove_skin,
            commands::worn_skins,
            commands::account_skin,
            commands::account_look,
            commands::remove_account,
            commands::sign_in,
            commands::start_device_sign_in,
            commands::finish_device_sign_in,
            commands::cancel_sign_in,
        ])
        .events(collect_events![
            TaskUpdate,
            InstanceUpdate,
            InstanceRemoved,
            InstanceProblem,
            OpeningArrived
        ])
        // Only byte counts and times use u64; they stay far below 2^53.
        .dangerously_cast_bigints_to_number()
        // Every type has the same shape in both directions.
        .disable_serde_phases()
}

/// Usual folder of the data. `BASALT_DATA_DIR` changes it, to try things apart from the real one.
fn usual_dirs() -> Result<DataDirs, AppError> {
    let variable = format!("{}_DATA_DIR", identity::NAME.to_uppercase());
    match std::env::var_os(variable).map(PathBuf::from) {
        Some(path) if path.is_absolute() => Ok(DataDirs::new(path)),
        _ => DataDirs::default_location(),
    }
}

fn open_launcher(app: &AppHandle, usual: &DataDirs) -> Core {
    let open = || {
        Launcher::open(
            basalt_launcher::locate(usual)?,
            Box::new(SystemKeyStore),
            Box::new(ToWindow(app.clone())),
        )
    };
    let mut opened = open();
    // After starting again, the one before may still be closing.
    for _ in 0..20 {
        if !matches!(opened, Err(AppError::AlreadyRunning)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        opened = open();
    }
    if let Err(error) = &opened {
        tracing::error!(%error, "the launcher could not open its data");
    }
    Core(opened.map_err(IpcError::from))
}

/// What goes wrong is written to `logs/basalt.log`, next to the data.
fn start_log(usual: &DataDirs) {
    let log =
        tracing_subscriber::fmt().with_max_level(tracing_subscriber::filter::LevelFilter::WARN);
    if cfg!(debug_assertions) {
        return log.init();
    }
    let file = basalt_launcher::locate(usual).and_then(|dirs| {
        let folder = dirs.root().join("logs");
        std::fs::create_dir_all(&folder)?;
        let path = folder.join("basalt.log");
        if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_LOG) {
            std::fs::rename(&path, folder.join("basalt.old.log"))?;
        }
        let options = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)?;
        Ok(options)
    });
    // Without a file there is nowhere to say it.
    if let Ok(file) = file {
        log.with_ansi(false).with_writer(Mutex::new(file)).init();
    }
}

/// Starts the desktop app and blocks until it exits.
///
/// # Errors
/// Returns an error if the webview or the main window cannot be created.
pub fn run() -> tauri::Result<()> {
    let usual = usual_dirs().map_err(|e| tauri::Error::Anyhow(e.into()))?;
    start_log(&usual);
    let ipc = ipc();
    let app = tauri::Builder::default()
        // First of all: a second copy only brings the first one to the front.
        .plugin(tauri_plugin_single_instance::init(
            |app, arguments, folder| {
                window::show(app);
                let arguments = arguments.get(1..).unwrap_or_default();
                opening::receive(app, opening::from_arguments(arguments, Path::new(&folder)));
            },
        ))
        // Only used from Rust: the window has no permission for it.
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(ipc.invoke_handler())
        .setup(move |app| {
            ipc.mount_events(app)?;
            app.manage(Playing::default());
            app.manage(SignIn::default());
            app.manage(update::Found::default());
            app.manage(Waiting::default());
            let arguments: Vec<String> = std::env::args_os()
                .skip(1)
                .filter_map(|one| one.into_string().ok())
                .collect();
            let folder = std::env::current_dir().unwrap_or_default();
            opening::receive(app.handle(), opening::from_arguments(&arguments, &folder));
            let core = open_launcher(app.handle(), &usual);
            app.manage(Usual(usual));
            if let Ok(launcher) = &core.0 {
                let launcher = launcher.clone();
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = launcher.resume() {
                        tracing::error!(%error, "running games could not be found");
                    }
                    window::ready(&app);
                });
            }
            app.manage(core);
            window::create(app.handle())?;
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Opened { urls } = &event {
            window::show(app);
            opening::receive(app, opening::from_urls(urls));
        }
        if let RunEvent::ExitRequested { api, code, .. } = event
            && code.is_none()
            && window::hidden_by_game(app)
        {
            // Only the window was closed, to free its memory while playing.
            api.prevent_exit();
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
