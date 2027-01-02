//! What the UI can ask for. Commands validate, delegate and convert errors.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use basalt_auth::{Account, DeviceLogin, Look, MicrosoftTokens};
use basalt_content::{Category, Project, SearchPage, SearchQuery, Source, Version};
use basalt_core::{
    error::{AppError, ErrorCode, IpcError},
    identity,
    paths::DataDirs,
    secret::Secret,
    task::TaskId,
};
use basalt_launcher::{
    Backup, Chosen, Console, ContentList, ContentRequest, CurseForgeKey, DataFolder, DataMove,
    ExportChoices, ExportRequest, FileEntry, GameChange, GameTexture, GameVersion, InstallPlan,
    InstanceEdit, InstanceView, Launcher, LoaderVersionId, LogFile, LogKind, LogPlace, ManualFile,
    NewInstance, NewLook, OtherInstances, PackPlan, PackSource, PlayTarget, PluginServer,
    ProjectRef, RecentPlace, SavedSkin, Screenshot, Server, ServerForm, ServerGuess, ServerPlace,
    ServerStatus, Settings, SharedLog, SkinDetails, SkinFile, StorageUse, TextFile, Update,
    VersionChanges, Worlds, WornSkin, has_discord, total_memory_mb,
};
use basalt_loaders::{Loader, LoaderVersion};
use basalt_minecraft::{java::JavaInstall, output::Line};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_notification::NotificationExt;

use crate::{
    opening::{Opening, Waiting},
    update::{self, AppUpdate, Found},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

type Result<T> = std::result::Result<T, IpcError>;

/// The launcher, or why it could not open.
pub struct Core(pub Result<Arc<Launcher>>);

impl Core {
    fn get(&self) -> Result<&Arc<Launcher>> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

/// The folder of a launcher whose data was never moved.
pub struct Usual(pub DataDirs);

/// The sign-in in progress. A new one replaces it.
#[derive(Default)]
pub struct SignIn {
    cancel: Mutex<CancellationToken>,
    device: Mutex<Option<DeviceLogin>>,
}

impl SignIn {
    fn restart(&self) -> CancellationToken {
        let fresh = CancellationToken::new();
        let mut current = self.cancel.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *current, fresh.clone()).cancel();
        fresh
    }

    fn current(&self) -> CancellationToken {
        let current = self.cancel.lock().unwrap_or_else(PoisonError::into_inner);
        current.clone()
    }
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    repository: &'static str,
    memory_mb: u32,
    /// Whether this build can show in Discord what is being played.
    discord: bool,
    /// Whether this build can update itself.
    updates: bool,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: identity::NAME,
        version: identity::VERSION,
        repository: identity::REPOSITORY,
        memory_mb: total_memory_mb(),
        discord: has_discord(),
        updates: update::has_updates(),
    }
}

#[tauri::command]
pub async fn instances(core: State<'_, Core>) -> Result<Vec<InstanceView>> {
    Ok(core.get()?.instances()?)
}

#[tauri::command]
pub async fn create_instance(core: State<'_, Core>, new: NewInstance) -> Result<InstanceView> {
    Ok(core.get()?.create(new)?)
}

#[tauri::command]
pub async fn edit_instance(
    core: State<'_, Core>,
    id: String,
    edit: InstanceEdit,
) -> Result<InstanceView> {
    Ok(core.get()?.edit(&id, edit)?)
}

#[tauri::command]
pub async fn duplicate_instance(
    core: State<'_, Core>,
    id: String,
    name: String,
) -> Result<InstanceView> {
    Ok(core.get()?.duplicate(&id, &name).await?)
}

#[tauri::command]
pub async fn delete_instance(core: State<'_, Core>, id: String) -> Result<()> {
    Ok(core.get()?.delete(&id).await?)
}

/// Returns when it starts. The result arrives as events.
#[tauri::command]
pub async fn install_instance(core: State<'_, Core>, id: String, repair: bool) -> Result<()> {
    Ok(core.get()?.install(&id, repair)?)
}

/// Returns when it starts. The result arrives as events.
#[tauri::command]
pub async fn play_instance(
    core: State<'_, Core>,
    id: String,
    target: Option<PlayTarget>,
) -> Result<()> {
    Ok(core.get()?.play(&id, target)?)
}

/// Stops an installation, a start or a game.
#[tauri::command]
pub async fn stop_instance(core: State<'_, Core>, id: String) -> Result<()> {
    core.get()?.stop(&id);
    Ok(())
}

#[tauri::command]
pub async fn game_versions(core: State<'_, Core>) -> Result<Vec<GameVersion>> {
    Ok(core.get()?.game_versions().await?)
}

/// Asking again cancels the previous request, also if it was for versions of a loader.
#[tauri::command]
pub async fn loader_games(core: State<'_, Core>, loader: Loader) -> Result<Vec<String>> {
    Ok(core.get()?.loader_games(loader).await?)
}

/// Asking again cancels the previous request, also if it was for games of a loader.
#[tauri::command]
pub async fn loader_versions(
    core: State<'_, Core>,
    loader: Loader,
    game: String,
) -> Result<Vec<LoaderVersion>> {
    Ok(core.get()?.loader_versions(loader, &game).await?)
}

/// Output of the game from the position `from`, which is the `next` of the previous answer.
#[tauri::command]
pub async fn console(core: State<'_, Core>, id: String, from: u64) -> Result<Console> {
    Ok(core.get()?.console(&id, from).await?)
}

#[tauri::command]
pub async fn logs(core: State<'_, Core>, id: String) -> Result<Vec<LogFile>> {
    Ok(core.get()?.logs(&id)?)
}

#[tauri::command]
pub async fn read_log(
    core: State<'_, Core>,
    id: String,
    kind: LogKind,
    name: String,
) -> Result<Vec<Line>> {
    Ok(core.get()?.read_log(&id, kind, &name).await?)
}

#[tauri::command]
pub async fn backups(core: State<'_, Core>, id: String) -> Result<Vec<Backup>> {
    Ok(core.get()?.backups(&id).await?)
}

/// Returns the name of the folder of the new world.
#[tauri::command]
pub async fn restore_backup(core: State<'_, Core>, id: String, file: String) -> Result<String> {
    Ok(core.get()?.restore_backup(&id, file).await?)
}

#[tauri::command]
pub async fn recent_places(core: State<'_, Core>) -> Result<Vec<RecentPlace>> {
    Ok(core.get()?.recent_places().await?)
}

#[tauri::command]
pub async fn group_content(
    core: State<'_, Core>,
    id: String,
    paths: Vec<String>,
    name: Option<String>,
) -> Result<ContentList> {
    let core = core.get()?;
    Ok(core.group_content(&id, &paths, name.as_deref()).await?)
}

/// Copies files that the user dropped on the window.
#[tauri::command]
pub async fn bring_files(
    core: State<'_, Core>,
    id: String,
    folder: String,
    files: Vec<PathBuf>,
) -> Result<()> {
    Ok(core.get()?.bring_files(&id, folder, files).await?)
}

#[tauri::command]
pub async fn game_textures(
    core: State<'_, Core>,
    names: Vec<String>,
    download: bool,
) -> Result<Vec<GameTexture>> {
    Ok(core.get()?.game_textures(names, download).await?)
}

#[tauri::command]
pub async fn game_skins(core: State<'_, Core>) -> Result<Vec<SkinFile>> {
    Ok(core.get()?.game_skins().await?)
}

#[tauri::command]
pub async fn player_skin(core: State<'_, Core>, name: String) -> Result<SkinFile> {
    Ok(core.get()?.player_skin(&name).await?)
}

#[tauri::command]
pub async fn find_update(app: AppHandle, found: State<'_, Found>) -> Result<Option<AppUpdate>> {
    update::find(&app, &found).await
}

/// Installs the version that was found, and opens it.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    core: State<'_, Core>,
    found: State<'_, Found>,
) -> Result<()> {
    update::install(&app, &core, &found).await
}

/// Shows a notice of the system, only if the user is not looking at the window.
#[tauri::command]
pub async fn tell(window: WebviewWindow, core: State<'_, Core>, text: String) -> Result<()> {
    let looking = window.is_focused().unwrap_or(false);
    if looking || !core.get()?.settings()?.notices {
        return Ok(());
    }
    let short: String = text.chars().take(200).collect();
    let notice = window.app_handle().notification().builder();
    if let Err(error) = notice.title(identity::NAME).body(short).show() {
        tracing::warn!(%error, "notice not shown");
    }
    Ok(())
}

/// Sends a log to mclo.gs. The window asks the user first.
#[tauri::command]
pub async fn share_log(
    core: State<'_, Core>,
    id: String,
    log: Option<LogPlace>,
) -> Result<SharedLog> {
    Ok(core.get()?.share_log(&id, log).await?)
}

#[tauri::command]
pub async fn unshare_log(core: State<'_, Core>, id: String) -> Result<()> {
    Ok(core.get()?.unshare_log(&id).await?)
}

/// Leaves a shortcut on the desktop. Returns the name of its file.
#[tauri::command]
pub async fn create_shortcut(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    target: Option<PlayTarget>,
    name: String,
) -> Result<String> {
    let desktop = app
        .path()
        .desktop_dir()
        .map_err(|_| AppError::NotFound("desktop".into()))?;
    // An AppImage runs from a folder that changes each time.
    let program = std::env::var_os("APPIMAGE").map_or_else(
        || std::env::current_exe().map_err(AppError::from),
        |image| Ok(image.into()),
    )?;
    let core = core.get()?;
    Ok(core
        .create_shortcut(&id, target, &name, &program, &desktop)
        .await?)
}

#[tauri::command]
pub async fn settings(core: State<'_, Core>) -> Result<Settings> {
    Ok(core.get()?.settings()?)
}

#[tauri::command]
pub async fn save_settings(core: State<'_, Core>, settings: Settings) -> Result<()> {
    Ok(core.get()?.save_settings(&settings)?)
}

#[tauri::command]
pub async fn detect_java(core: State<'_, Core>) -> Result<Vec<JavaInstall>> {
    Ok(core.get()?.detect_java().await)
}

#[tauri::command]
pub async fn check_java(core: State<'_, Core>, path: String) -> Result<JavaInstall> {
    Ok(core.get()?.check_java(&path).await?)
}

#[tauri::command]
pub async fn storage(core: State<'_, Core>) -> Result<StorageUse> {
    Ok(core.get()?.storage().await?)
}

#[tauri::command]
pub async fn clear_unused(core: State<'_, Core>) -> Result<()> {
    Ok(core.get()?.clear_unused().await?)
}

#[tauri::command]
pub async fn data_folder(core: State<'_, Core>, usual: State<'_, Usual>) -> Result<DataFolder> {
    Ok(core.get()?.data_folder(&usual.0).await?)
}

/// Asks for a folder and says what moving the data there means. Nothing if the user changed their
/// mind.
#[tauri::command]
pub async fn plan_move(window: WebviewWindow, core: State<'_, Core>) -> Result<Option<DataMove>> {
    let dialog = window.dialog().file().set_parent(&window);
    let chosen = ask(|answer| dialog.pick_folder(move |path| answer(path.into_iter().collect())));
    let Some(folder) = chosen.await?.into_iter().next() else {
        return Ok(None);
    };
    Ok(Some(core.get()?.plan_move(folder).await?))
}

/// Moves the data to the folder of the last [`plan_move`] and starts the app again.
#[tauri::command]
pub async fn move_data(
    app: AppHandle,
    core: State<'_, Core>,
    usual: State<'_, Usual>,
) -> Result<()> {
    core.get()?.move_data(&usual.0).await?;
    app.request_restart();
    Ok(())
}

#[tauri::command]
pub async fn remove_left_data(core: State<'_, Core>, usual: State<'_, Usual>) -> Result<()> {
    Ok(core.get()?.remove_left_data(&usual.0).await?)
}

/// The folder of the data, if it is not where it should be.
#[tauri::command]
pub fn missing_data_folder(core: State<'_, Core>) -> Option<String> {
    let error = core.0.as_ref().err()?;
    (error.code == ErrorCode::NoDataFolder)
        .then(|| error.details.as_ref().unwrap_or(&error.message).clone())
}

/// Starts the app again, to look for the folder of the data or to go back to the usual one.
#[tauri::command]
pub fn find_data_folder(
    app: AppHandle,
    core: State<'_, Core>,
    usual: State<'_, Usual>,
    forget: bool,
) -> Result<()> {
    if missing_data_folder(core).is_none() {
        return Ok(());
    }
    if forget {
        basalt_launcher::forget_location(&usual.0)?;
    }
    app.request_restart();
    Ok(())
}

/// Asks where to save what helps to understand a problem. Returns false if the user changed their
/// mind.
#[tauri::command]
pub async fn save_diagnosis(window: WebviewWindow, core: State<'_, Core>) -> Result<bool> {
    let dialog = window.dialog().file().set_parent(&window);
    let dialog = dialog
        .add_filter("ZIP", &["zip"])
        .set_file_name(format!("{}-diagnosis.zip", identity::NAME.to_lowercase()));
    let chosen = ask(|answer| dialog.save_file(move |path| answer(path.into_iter().collect())));
    let Some(path) = chosen.await?.into_iter().next() else {
        return Ok(false);
    };
    let app = format!("{} {}", identity::NAME, window.package_info().version);
    core.get()?.save_diagnosis(&app, path).await?;
    Ok(true)
}

#[tauri::command]
pub async fn remove_java(core: State<'_, Core>, id: String) -> Result<()> {
    Ok(core.get()?.remove_java(&id).await?)
}

#[tauri::command]
pub async fn clear_cache(core: State<'_, Core>) -> Result<()> {
    Ok(core.get()?.clear_cache().await?)
}

/// In all the sources if none is chosen. Asking again cancels the previous search.
#[tauri::command]
pub async fn search_content(
    core: State<'_, Core>,
    source: Option<Source>,
    query: SearchQuery,
) -> Result<SearchPage> {
    Ok(core.get()?.search(source, &query).await?)
}

#[tauri::command]
pub async fn content_categories(core: State<'_, Core>, source: Source) -> Result<Vec<Category>> {
    Ok(core.get()?.categories(source).await?)
}

/// Starts to wait for files that the user has to download from their page.
#[tauri::command]
pub async fn wait_for_files(
    core: State<'_, Core>,
    versions: Vec<String>,
) -> Result<Vec<ManualFile>> {
    Ok(core.get()?.wait_for_files(&versions).await?)
}

/// Looks for them in the downloads folder, and in the ones that the user chose.
#[tauri::command]
pub async fn look_for_files(
    core: State<'_, Core>,
    chosen: Vec<PathBuf>,
) -> Result<Vec<ManualFile>> {
    Ok(core.get()?.look_for_files(chosen).await?)
}

#[tauri::command]
pub async fn project(core: State<'_, Core>, id: String) -> Result<Project> {
    Ok(core.get()?.project(&id).await?)
}

#[tauri::command]
pub async fn project_names(core: State<'_, Core>, ids: Vec<String>) -> Result<Vec<ProjectRef>> {
    Ok(core.get()?.project_names(&ids).await?)
}

#[tauri::command]
pub async fn project_versions(core: State<'_, Core>, id: String) -> Result<Vec<Version>> {
    Ok(core.get()?.project_versions(&id).await?)
}

/// With its changes.
#[tauri::command]
pub async fn project_version(core: State<'_, Core>, id: String) -> Result<Version> {
    Ok(core.get()?.project_version(&id).await?)
}

#[tauri::command]
pub async fn project_changes(
    core: State<'_, Core>,
    ids: Vec<String>,
) -> Result<Vec<VersionChanges>> {
    Ok(core.get()?.project_changes(&ids).await?)
}

#[tauri::command]
pub async fn content(core: State<'_, Core>, id: String) -> Result<ContentList> {
    Ok(core.get()?.content(&id).await?)
}

/// Finds out where the files that the user added on their own come from.
#[tauri::command]
pub async fn identify_content(core: State<'_, Core>, id: String) -> Result<ContentList> {
    Ok(core.get()?.identify_content(&id).await?)
}

#[tauri::command]
pub async fn worlds(core: State<'_, Core>, id: String) -> Result<Vec<String>> {
    Ok(core.get()?.worlds(&id).await?)
}

#[tauri::command]
pub async fn world_list(core: State<'_, Core>, id: String) -> Result<Worlds> {
    Ok(core.get()?.world_list(&id).await?)
}

/// Returns the name of the file of the copy.
#[tauri::command]
pub async fn back_up_world(core: State<'_, Core>, id: String, folder: String) -> Result<String> {
    Ok(core.get()?.back_up_world(&id, folder).await?)
}

#[tauri::command]
pub async fn delete_world(core: State<'_, Core>, id: String, folder: String) -> Result<()> {
    Ok(core.get()?.delete_world(&id, folder).await?)
}

/// What there is in a folder of an instance. An empty path is the game folder.
#[tauri::command]
pub async fn list_files(core: State<'_, Core>, id: String, path: String) -> Result<Vec<FileEntry>> {
    Ok(core.get()?.list_files(&id, path).await?)
}

#[tauri::command]
pub async fn read_file(core: State<'_, Core>, id: String, path: String) -> Result<TextFile> {
    Ok(core.get()?.read_file(&id, path).await?)
}

/// `before` is what the file said when it was opened. Without it, other changes are lost.
#[tauri::command]
pub async fn save_file(
    core: State<'_, Core>,
    id: String,
    path: String,
    before: Option<String>,
    text: String,
) -> Result<()> {
    Ok(core.get()?.save_file(&id, path, before, text).await?)
}

#[tauri::command]
pub async fn create_file(
    core: State<'_, Core>,
    id: String,
    path: String,
    folder: bool,
) -> Result<()> {
    Ok(core.get()?.create_file(&id, path, folder).await?)
}

#[tauri::command]
pub async fn rename_file(
    core: State<'_, Core>,
    id: String,
    path: String,
    name: String,
) -> Result<()> {
    Ok(core.get()?.rename_file(&id, path, name).await?)
}

#[tauri::command]
pub async fn delete_file(core: State<'_, Core>, id: String, path: String) -> Result<()> {
    Ok(core.get()?.delete_file(&id, path).await?)
}

/// `data:` address of a PNG of an instance.
#[tauri::command]
pub async fn read_picture(
    core: State<'_, Core>,
    id: String,
    path: String,
    small: bool,
) -> Result<String> {
    Ok(core.get()?.read_picture(&id, path, small).await?)
}

/// Of one instance, or of all of them.
#[tauri::command]
pub async fn screenshots(core: State<'_, Core>, id: Option<String>) -> Result<Vec<Screenshot>> {
    Ok(core.get()?.screenshots(id.as_deref()).await?)
}

#[tauri::command]
pub async fn servers(core: State<'_, Core>, id: String) -> Result<Vec<Server>> {
    Ok(core.get()?.servers(&id).await?)
}

/// Adds a server if there is no `place`.
#[tauri::command]
pub async fn save_server(
    core: State<'_, Core>,
    id: String,
    place: Option<ServerPlace>,
    name: String,
    address: String,
) -> Result<Vec<Server>> {
    let core = core.get()?;
    Ok(core.save_server(&id, place, &name, &address).await?)
}

#[tauri::command]
pub async fn remove_server(
    core: State<'_, Core>,
    id: String,
    place: ServerPlace,
) -> Result<Vec<Server>> {
    Ok(core.get()?.remove_server(&id, place).await?)
}

#[tauri::command]
pub async fn server_status(core: State<'_, Core>, address: String) -> Result<ServerStatus> {
    Ok(core.get()?.server_status(&address).await?)
}

#[tauri::command]
pub async fn plan_content(
    core: State<'_, Core>,
    id: String,
    requests: Vec<ContentRequest>,
    world: Option<String>,
) -> Result<InstallPlan> {
    Ok(core
        .get()?
        .plan_content(&id, requests, world.as_deref())
        .await?)
}

/// Installs exactly what a plan said.
#[tauri::command]
pub async fn install_content(
    core: State<'_, Core>,
    id: String,
    chosen: Vec<Chosen>,
    world: Option<String>,
) -> Result<ContentList> {
    Ok(core.get()?.install_content(&id, chosen, world).await?)
}

#[tauri::command]
pub async fn check_updates(core: State<'_, Core>, id: String) -> Result<Vec<Update>> {
    Ok(core.get()?.check_updates(&id).await?)
}

#[tauri::command]
pub async fn enable_content(
    core: State<'_, Core>,
    id: String,
    paths: Vec<String>,
    enabled: bool,
) -> Result<ContentList> {
    Ok(core.get()?.enable_content(&id, &paths, enabled).await?)
}

#[tauri::command]
pub async fn lock_content(
    core: State<'_, Core>,
    id: String,
    path: String,
    locked: bool,
) -> Result<ContentList> {
    Ok(core.get()?.lock_content(&id, &path, locked).await?)
}

#[tauri::command]
pub async fn remove_content(
    core: State<'_, Core>,
    id: String,
    paths: Vec<String>,
) -> Result<ContentList> {
    Ok(core.get()?.remove_content(&id, paths).await?)
}

/// Copies files that the user dropped on the window.
#[tauri::command]
pub async fn import_content(
    core: State<'_, Core>,
    id: String,
    files: Vec<PathBuf>,
    world: Option<String>,
) -> Result<ContentList> {
    Ok(core.get()?.import_content(&id, files, world).await?)
}

#[tauri::command]
pub async fn undo_content(core: State<'_, Core>, id: String) -> Result<ContentList> {
    Ok(core.get()?.undo_content(&id).await?)
}

#[tauri::command]
pub async fn plan_game(
    core: State<'_, Core>,
    id: String,
    game: String,
    loader: Option<LoaderVersionId>,
) -> Result<GameChange> {
    Ok(core.get()?.plan_game(&id, &game, loader.as_ref()).await?)
}

#[tauri::command]
pub async fn change_game(
    core: State<'_, Core>,
    id: String,
    game: String,
    loader: Option<LoaderVersionId>,
    chosen: Vec<Chosen>,
    disable: Vec<String>,
) -> Result<ContentList> {
    Ok(core
        .get()?
        .change_game(&id, &game, loader, chosen, disable)
        .await?)
}

/// Reads a modpack and tells what it would do. Asking again cancels the previous one.
#[tauri::command]
pub async fn plan_pack(
    core: State<'_, Core>,
    source: PackSource,
    instance: Option<String>,
    task: TaskId,
) -> Result<PackPlan> {
    Ok(core
        .get()?
        .plan_pack(source, instance.as_deref(), task)
        .await?)
}

/// Stops reading a modpack, or forgets the one that was read.
#[tauri::command]
pub async fn close_pack(core: State<'_, Core>) -> Result<()> {
    core.get()?.close_pack();
    Ok(())
}

#[tauri::command]
pub async fn create_pack(
    core: State<'_, Core>,
    plan: String,
    name: String,
    icon: Option<String>,
    off: Vec<String>,
) -> Result<InstanceView> {
    Ok(core.get()?.create_pack(&plan, name, icon, off).await?)
}

#[tauri::command]
pub async fn pack_update(core: State<'_, Core>, id: String) -> Result<Option<Version>> {
    Ok(core.get()?.pack_update(&id).await?)
}

#[tauri::command]
pub async fn update_pack(
    core: State<'_, Core>,
    id: String,
    plan: String,
    off: Vec<String>,
) -> Result<ContentList> {
    Ok(core.get()?.update_pack(&id, &plan, off).await?)
}

#[tauri::command]
pub async fn unlink_pack(core: State<'_, Core>, id: String) -> Result<InstanceView> {
    Ok(core.get()?.unlink_pack(&id)?)
}

#[tauri::command]
pub async fn export_choices(core: State<'_, Core>, id: String) -> Result<ExportChoices> {
    Ok(core.get()?.export_choices(&id).await?)
}

/// Asks where to save the modpack and writes it. Returns false if the user changed their mind.
#[tauri::command]
pub async fn export_pack(
    window: WebviewWindow,
    core: State<'_, Core>,
    id: String,
    request: ExportRequest,
) -> Result<bool> {
    let name: String = format!("{} {}", request.name, request.version)
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " .-_".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    let dialog = window.dialog().file().set_parent(&window);
    let dialog = dialog
        .add_filter("Modpack", &["mrpack"])
        .set_file_name(format!("{name}.mrpack"));
    let chosen = ask(|answer| dialog.save_file(move |path| answer(path.into_iter().collect())));
    let Some(path) = chosen.await?.into_iter().next() else {
        return Ok(false);
    };
    core.get()?.export_pack(&id, request, path).await?;
    Ok(true)
}

#[tauri::command]
pub async fn other_launchers(core: State<'_, Core>) -> Result<Vec<OtherInstances>> {
    Ok(core.get()?.other_launchers().await)
}

#[tauri::command]
pub async fn other_instances(core: State<'_, Core>, folder: PathBuf) -> Result<OtherInstances> {
    Ok(core.get()?.other_instances(folder).await?)
}

#[tauri::command]
pub async fn import_instance(
    core: State<'_, Core>,
    folder: PathBuf,
    id: String,
    icon: Option<String>,
    commands: bool,
) -> Result<InstanceView> {
    Ok(core
        .get()?
        .import_instance(folder, &id, icon, commands)
        .await?)
}

/// File or link that the system asked to open, only once.
#[tauri::command]
pub fn take_opening(waiting: State<'_, Waiting>) -> Option<Opening> {
    waiting.take()
}

/// What the user can choose with the dialog of the system.
#[derive(Debug, Clone, Copy, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Pack,
    Content,
    Folder,
    Skin,
    Plugin,
}

async fn ask(open: impl FnOnce(Box<dyn FnOnce(Vec<FilePath>) + Send>)) -> Result<Vec<PathBuf>> {
    let (sender, answer) = tokio::sync::oneshot::channel();
    open(Box::new(move |paths| {
        let _ = sender.send(paths);
    }));
    let paths = answer.await.unwrap_or_default().into_iter();
    // Only phones have paths that are not files.
    Ok(paths.filter_map(|path| path.into_path().ok()).collect())
}

/// Opens the dialog of the system. Nothing is chosen if the user closes it.
#[tauri::command]
pub async fn choose(window: WebviewWindow, choice: Choice) -> Result<Vec<PathBuf>> {
    let dialog = window.dialog().file().set_parent(&window);
    match choice {
        Choice::Pack => {
            let dialog = dialog.add_filter("Modpack", &["mrpack", "zip"]);
            ask(|answer| dialog.pick_file(move |path| answer(path.into_iter().collect()))).await
        }
        Choice::Content => {
            let dialog = dialog.add_filter("Mods, packs", &["jar", "zip"]);
            ask(|answer| dialog.pick_files(move |paths| answer(paths.unwrap_or_default()))).await
        }
        Choice::Plugin => {
            let dialog = dialog.add_filter("Plugins", &["jar"]);
            ask(|answer| dialog.pick_files(move |paths| answer(paths.unwrap_or_default()))).await
        }
        Choice::Skin => {
            let dialog = dialog.add_filter("Skin", &["png"]);
            ask(|answer| dialog.pick_file(move |path| answer(path.into_iter().collect()))).await
        }
        Choice::Folder => {
            ask(|answer| dialog.pick_folder(move |path| answer(path.into_iter().collect()))).await
        }
    }
}

/// The only places the UI can open outside the app.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Place {
    Data,
    /// Copies of the database.
    Backups,
    /// A folder of an instance. An empty path is the game folder.
    Folder {
        id: String,
        path: String,
    },
    Instance {
        id: String,
    },
    /// Folder of a server.
    Server {
        id: String,
    },
    Repository,
    DeviceSignIn,
    /// A page that a project links to.
    Page {
        url: String,
    },
}

fn open_outside(target: impl AsRef<std::ffi::OsStr>) -> Result<()> {
    Ok(open::that_detached(target).map_err(AppError::from)?)
}

#[tauri::command]
pub async fn open_place(
    core: State<'_, Core>,
    sign_in: State<'_, SignIn>,
    place: Place,
) -> Result<()> {
    match place {
        Place::Data => open_outside(core.get()?.data_dirs().root()),
        Place::Backups => open_outside(core.get()?.backups_folder()?),
        Place::Instance { id } => open_outside(core.get()?.folder(&id)?),
        Place::Folder { id, path } => open_outside(core.get()?.folder_of(&id, path).await?),
        Place::Server { id } => open_outside(core.get()?.plugin_server_folder(&id)?),
        Place::Repository => open_outside(identity::REPOSITORY),
        Place::Page { url } => {
            // Written by strangers: never open anything but a page.
            let url = tauri::Url::parse(&url).ok();
            match url.filter(|url| matches!(url.scheme(), "https" | "http")) {
                Some(url) => open_outside(url.as_str()),
                None => Err(AppError::InvalidInput("address".into()).into()),
            }
        }
        Place::DeviceSignIn => {
            let device = sign_in.device.lock();
            let device = device.unwrap_or_else(PoisonError::into_inner);
            let address = device.as_ref().map(|login| login.verification_uri.clone());
            drop(device);
            // It comes from the network: never open anything but a page.
            match address.filter(|a| a.starts_with("https://")) {
                Some(address) => open_outside(address),
                None => Err(AppError::NotFound("sign-in page".into()).into()),
            }
        }
    }
}

#[tauri::command]
pub async fn accounts(core: State<'_, Core>) -> Result<Vec<Account>> {
    Ok(core.get()?.accounts().list()?)
}

/// Face of an account, as a `data:` address of 8×8 pixels.
#[tauri::command]
pub async fn account_face(core: State<'_, Core>, id: Uuid) -> Result<String> {
    let accounts = core.get()?.accounts();
    let account = accounts.list()?.into_iter().find(|a| a.id == id);
    let account = account.ok_or_else(|| AppError::NotFound("account".into()))?;
    let face = accounts.face(&account, &CancellationToken::new()).await;
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(face)))
}

/// Reads the name and skin of an account again.
#[tauri::command]
pub async fn refresh_account(core: State<'_, Core>, id: Uuid) -> Result<Account> {
    let cancel = CancellationToken::new();
    Ok(core.get()?.accounts().refresh_profile(id, &cancel).await?)
}

/// Servers of the user, for their plugins.
#[tauri::command]
pub async fn plugin_servers(core: State<'_, Core>) -> Result<Vec<PluginServer>> {
    Ok(core.get()?.plugin_servers()?)
}

/// What a folder seems to have.
#[tauri::command]
pub async fn guess_server(core: State<'_, Core>, folder: PathBuf) -> Result<ServerGuess> {
    Ok(core.get()?.guess_server(folder).await?)
}

/// Registers a server, or changes one.
#[tauri::command]
pub async fn save_plugin_server(
    core: State<'_, Core>,
    id: Option<String>,
    form: ServerForm,
) -> Result<PluginServer> {
    Ok(core.get()?.save_plugin_server(id.as_deref(), form)?)
}

/// Its folder stays as it is.
#[tauri::command]
pub async fn forget_plugin_server(core: State<'_, Core>, id: String) -> Result<()> {
    Ok(core.get()?.forget_plugin_server(&id)?)
}

#[tauri::command]
pub async fn plan_plugins(
    core: State<'_, Core>,
    id: String,
    requests: Vec<ContentRequest>,
) -> Result<InstallPlan> {
    Ok(core.get()?.plan_plugins(&id, requests).await?)
}

#[tauri::command]
pub async fn plugin_updates(core: State<'_, Core>, id: String) -> Result<Vec<Update>> {
    Ok(core.get()?.plugin_updates(&id).await?)
}

/// Reads the folder of plugins of a server.
#[tauri::command]
pub async fn plugins(core: State<'_, Core>, id: String) -> Result<ContentList> {
    Ok(core.get()?.plugins(&id).await?)
}

/// Finds out which projects they are.
#[tauri::command]
pub async fn identify_plugins(core: State<'_, Core>, id: String) -> Result<ContentList> {
    Ok(core.get()?.identify_plugins(&id).await?)
}

/// Installs exactly these versions.
#[tauri::command]
pub async fn install_plugins(
    core: State<'_, Core>,
    id: String,
    chosen: Vec<Chosen>,
) -> Result<ContentList> {
    Ok(core.get()?.install_plugins(&id, chosen).await?)
}

/// Adds files of the user.
#[tauri::command]
pub async fn import_plugins(
    core: State<'_, Core>,
    id: String,
    files: Vec<PathBuf>,
) -> Result<ContentList> {
    Ok(core.get()?.import_plugins(&id, files).await?)
}

/// Enables or disables plugins.
#[tauri::command]
pub async fn enable_plugins(
    core: State<'_, Core>,
    id: String,
    paths: Vec<String>,
    enabled: bool,
) -> Result<ContentList> {
    Ok(core.get()?.enable_plugins(&id, &paths, enabled).await?)
}

/// Removes plugins. It can be undone.
#[tauri::command]
pub async fn remove_plugins(
    core: State<'_, Core>,
    id: String,
    paths: Vec<String>,
) -> Result<ContentList> {
    Ok(core.get()?.remove_plugins(&id, &paths).await?)
}

/// Takes back the last change.
#[tauri::command]
pub async fn undo_plugins(core: State<'_, Core>, id: String) -> Result<ContentList> {
    Ok(core.get()?.undo_plugins(&id).await?)
}

/// Skins that the user keeps.
#[tauri::command]
pub async fn skins(core: State<'_, Core>) -> Result<Vec<SavedSkin>> {
    Ok(core.get()?.skins()?)
}

/// Looks at a file without keeping it.
#[tauri::command]
pub async fn read_skin(core: State<'_, Core>, file: PathBuf) -> Result<SkinFile> {
    Ok(core.get()?.read_skin(file).await?)
}

#[tauri::command]
pub async fn add_skin(
    core: State<'_, Core>,
    details: SkinDetails,
    texture: String,
) -> Result<Vec<SavedSkin>> {
    Ok(core.get()?.add_skin(details, &texture)?)
}

#[tauri::command]
pub async fn edit_skin(
    core: State<'_, Core>,
    id: u32,
    details: SkinDetails,
) -> Result<Vec<SavedSkin>> {
    Ok(core.get()?.edit_skin(id, details)?)
}

#[tauri::command]
pub async fn remove_skin(core: State<'_, Core>, id: u32) -> Result<Vec<SavedSkin>> {
    Ok(core.get()?.remove_skin(id)?)
}

/// Skins that an account had on, the last one first.
#[tauri::command]
pub async fn worn_skins(core: State<'_, Core>, account: Uuid) -> Result<Vec<WornSkin>> {
    Ok(core.get()?.worn_skins(account)?)
}

/// The skin that an account had the last time. It does not ask for the profile.
#[tauri::command]
pub async fn account_skin(core: State<'_, Core>, account: Uuid) -> Result<Option<SkinFile>> {
    Ok(core.get()?.account_skin(account).await?)
}

/// Reads how an account looks, or changes it first.
#[tauri::command]
pub async fn account_look(
    core: State<'_, Core>,
    account: Uuid,
    change: Option<NewLook>,
) -> Result<Look> {
    Ok(core.get()?.account_look(account, change).await?)
}

#[tauri::command]
pub async fn use_account(core: State<'_, Core>, id: Uuid) -> Result<()> {
    Ok(core.get()?.accounts().set_active(id)?)
}

#[tauri::command]
pub async fn remove_account(core: State<'_, Core>, id: Uuid) -> Result<()> {
    Ok(core.get()?.remove_account(id).await?)
}

/// Which key of CurseForge is used, never the key.
#[tauri::command]
pub async fn curseforge_key(core: State<'_, Core>) -> Result<CurseForgeKey> {
    Ok(core.get()?.curseforge_key())
}

/// Checks and saves a key, or forgets the saved one.
#[tauri::command]
pub async fn set_curseforge_key(
    core: State<'_, Core>,
    key: Option<String>,
) -> Result<CurseForgeKey> {
    let key = key.map(Secret::new);
    Ok(core.get()?.set_curseforge_key(key).await?)
}

async fn enter(
    launcher: &Launcher,
    tokens: MicrosoftTokens,
    cancel: &CancellationToken,
) -> Result<Account> {
    Ok(launcher.accounts().add(tokens, cancel).await?)
}

/// Opens the browser and waits until the user finishes there.
#[tauri::command]
pub async fn sign_in(core: State<'_, Core>, sign_in: State<'_, SignIn>) -> Result<Account> {
    let launcher = core.get()?;
    let cancel = sign_in.restart();
    let auth = launcher.accounts().auth();
    let login = auth.start_browser_login().await?;
    open_outside(&login.url)?;
    let tokens = auth.finish_browser_login(login, &cancel).await?;
    enter(launcher, tokens, &cancel).await
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct DeviceCode {
    code: String,
    address: String,
}

/// Asks for a code that can be typed on any device. Continue with [`finish_device_sign_in`].
#[tauri::command]
pub async fn start_device_sign_in(
    core: State<'_, Core>,
    sign_in: State<'_, SignIn>,
) -> Result<DeviceCode> {
    let cancel = sign_in.restart();
    let auth = core.get()?.accounts().auth();
    let login = auth.start_device_login(&cancel).await?;
    let answer = DeviceCode {
        code: login.user_code.clone(),
        address: login.verification_uri.clone(),
    };
    let mut device = sign_in
        .device
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *device = Some(login);
    Ok(answer)
}

/// Waits until the user types the code.
#[tauri::command]
pub async fn finish_device_sign_in(
    core: State<'_, Core>,
    sign_in: State<'_, SignIn>,
) -> Result<Account> {
    let launcher = core.get()?;
    let login = {
        let device = sign_in.device.lock();
        device.unwrap_or_else(PoisonError::into_inner).clone()
    };
    let login = login.ok_or_else(|| AppError::InvalidInput("no sign-in started".into()))?;
    let cancel = sign_in.current();
    let tokens = launcher
        .accounts()
        .auth()
        .finish_device_login(login, &cancel)
        .await?;
    enter(launcher, tokens, &cancel).await
}

#[tauri::command]
pub async fn cancel_sign_in(sign_in: State<'_, SignIn>) -> Result<()> {
    sign_in.restart();
    Ok(())
}
