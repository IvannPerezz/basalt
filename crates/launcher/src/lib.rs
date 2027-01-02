//! The launcher as a whole: instances, settings, accounts and running games. The desktop app and
//! the command line only call this crate and show what it reports.

mod backups;
mod content;
mod curseforge;
mod files;
mod foreign;
mod instance;
mod location;
mod logs;
mod manual;
mod nbt;
mod ping;
mod places;
mod presence;
mod recent;
mod run;
mod settings;
mod sharing;
mod shortcut;
mod skins;
mod storage;
mod store;
#[cfg(test)]
mod tests;
mod textures;
mod together;
mod trouble;
mod unused;
mod upload;

use std::{
    collections::HashMap,
    fs::{File, TryLockError},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use basalt_auth::{AccountManager, AuthClient, KeyStore};
use basalt_content::Modrinth;
use basalt_core::{
    error::{AppError, IpcError},
    paths::DataDirs,
    task::{TaskEvent, TaskId},
};
use basalt_loaders::{Catalog, Loader, LoaderVersion};
use basalt_minecraft::{
    crash::CrashCause,
    java::{self, JavaInstall},
    manifest::{VersionKind, VersionManifest},
    output::Redactor,
};
use basalt_net::{Client, NetConfig};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

pub use backups::Backup;
pub use content::{
    ChangeKind, Chosen, ContentChange, ContentItem, ContentList, ContentRequest, ExportChoices,
    ExportEntry, ExportRequest, GameChange, InstallPlan, OptionalItem, PackAction, PackItem,
    PackLink, PackPlan, PackSource, PlanItem, PlanProblem, PluginServer, ProjectRef, ServerForm,
    ServerGuess, Software, Stopped, Update, VersionChanges,
};
pub use curseforge::CurseForgeKey;
pub use files::{FileEntry, Screenshot, TextFile};
pub use foreign::{OtherInstance, OtherInstances, OtherLauncher};
pub use instance::{Activity, InstanceEdit, InstanceView, LoaderVersionId, NewInstance};
pub use location::{DataFolder, DataMove, LeftData, forget_location, locate};
pub use logs::{Console, LogFile, LogKind};
pub use manual::ManualFile;
pub use ping::ServerStatus;
pub use places::{GameMode, PlayTarget, Server, ServerPlace, World, Worlds};
pub use presence::has_discord;
pub use recent::RecentPlace;
pub use settings::{GameOptions, Hooks, OnPlay, Resolution, Settings, Variable};
pub use sharing::Share;
pub use shortcut::read_shortcut;
pub use skins::{NewLook, SavedSkin, SkinDetails, SkinFile, WornSkin};
pub use storage::{JavaRuntime, StorageUse};
pub use textures::GameTexture;
pub use upload::{LogPlace, SharedLog};

use instance::{Instance, clean_group, clean_name, decode_icon, new_id};
use store::Store;

/// How a game ended when nobody closed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Crash {
    pub cause: CrashCause,
    /// File in `crash-reports`.
    pub report: Option<String>,
    pub code: Option<i32>,
}

/// Version of the game that can be chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameVersion {
    pub id: String,
    pub kind: VersionKind,
    pub release_time: String,
}

/// Memory of the computer.
#[must_use]
pub fn total_memory_mb() -> u32 {
    let Ok(mut system) = sysinfo::System::new() else {
        return 0;
    };
    system.refresh_memory();
    u32::try_from(system.total_memory() >> 20).unwrap_or(u32::MAX)
}

/// Claims a data folder until the file is dropped.
///
/// # Errors
/// [`AppError::AlreadyRunning`] if another launcher is using it, because both would write the same
/// temporary files; I/O errors.
pub fn claim(dirs: &DataDirs) -> Result<File, AppError> {
    std::fs::create_dir_all(dirs.root())?;
    let guard = File::create(dirs.root().join("launcher.lock"))?;
    match guard.try_lock() {
        Ok(()) => Ok(guard),
        Err(TryLockError::WouldBlock) => Err(AppError::AlreadyRunning),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// Something that changed without being asked for at that moment.
#[derive(Debug, Clone)]
pub enum Event {
    Task(TaskEvent),
    /// New or changed.
    Instance(Box<InstanceView>),
    Removed(String),
    /// Installing or starting an instance failed.
    Problem {
        instance: String,
        error: IpcError,
    },
}

pub trait Events: Send + Sync {
    fn emit(&self, event: Event);
}

struct Active {
    /// Nothing to show if the instance is only being copied or deleted.
    activity: Option<Activity>,
    stop: CancellationToken,
}

pub struct Launcher {
    net: Client,
    dirs: DataDirs,
    accounts: AccountManager,
    store: Store,
    events: Box<dyn Events>,
    active: Mutex<HashMap<String, Active>>,
    /// Something needs that no instance is used. Only changed with `active` taken.
    paused: AtomicBool,
    /// Where the data goes if the user accepts it.
    moving_to: Mutex<Option<(PathBuf, TaskId)>>,
    /// The last list of loader versions that was asked for. A new one replaces it.
    listing: Mutex<CancellationToken>,
    redactor: Redactor,
    modrinth: Modrinth,
    curseforge: Mutex<curseforge::Access>,
    /// What is known about the files of CurseForge. Its terms do not allow to save it.
    details: Mutex<HashMap<String, content::LinkTo>>,
    waiting: Mutex<manual::Waiting>,
    /// Plugins of each server, while the app is open.
    plugins: Mutex<HashMap<String, Vec<content::Known>>>,
    /// What allows to delete the logs that were shared since the app opened.
    shared_logs: Mutex<HashMap<String, String>>,
    presence: Mutex<presence::Presence>,
    downloads_folder: Option<PathBuf>,
    /// The last search. A new one replaces it.
    searching: Mutex<CancellationToken>,
    /// The modpack that is being shown, and what stops reading it.
    opened: Mutex<Option<Arc<content::Opened>>>,
    opening: Mutex<CancellationToken>,
    /// Where the files of modpacks can come from.
    pack_hosts: fn(&reqwest::Url) -> bool,
    /// Taken while files of the content are read or moved.
    moving: tokio::sync::Mutex<()>,
    /// Held while the launcher is open.
    _lock: File,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

fn instance_folders(dirs: &DataDirs, id: &str) -> Result<[PathBuf; 3], AppError> {
    Ok([dirs.instance(id)?, dirs.run(id)?, dirs.previous(id)?])
}

fn remove_all(folder: &std::path::Path) -> Result<(), AppError> {
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Frees an instance when the work on it ends, also if it fails.
struct Reserved<'a>(&'a Launcher, String);

impl Drop for Reserved<'_> {
    fn drop(&mut self) {
        lock(&self.0.active).remove(&self.1);
    }
}

impl Launcher {
    /// # Errors
    /// [`AppError::AlreadyRunning`] if another launcher uses the same folder; I/O or database
    /// errors.
    pub fn open(
        dirs: DataDirs,
        keys: Box<dyn KeyStore>,
        events: Box<dyn Events>,
    ) -> Result<Arc<Self>, AppError> {
        Self::open_with(dirs, keys, events, NetConfig::default(), Modrinth::new)
    }

    fn open_with(
        dirs: DataDirs,
        keys: Box<dyn KeyStore>,
        events: Box<dyn Events>,
        config: NetConfig,
        modrinth: impl FnOnce(Client) -> Modrinth,
    ) -> Result<Arc<Self>, AppError> {
        let guard = claim(&dirs)?;
        if let Err(error) = trouble::back_up(dirs.root()) {
            tracing::warn!(%error, "the database was not copied");
        }
        let store = Store::open(&dirs.root().join("launcher.db"))?;
        let https_only = config.https_only;
        let net = Client::new(NetConfig {
            concurrency: store.settings()?.concurrency as usize,
            ..config
        })?;
        content::recover(&store, &dirs)?;
        for id in store.never_finished()? {
            tracing::warn!(id, "an instance that was never finished is removed");
            for folder in instance_folders(&dirs, &id)? {
                remove_all(&folder)?;
            }
            store.remove(&id)?;
        }
        for left in ["packs", "manual"] {
            let _ = std::fs::remove_dir_all(dirs.cache().join(left));
        }
        let accounts = AccountManager::open(AuthClient::new(net.clone()), dirs.clone(), keys)?;
        Ok(Arc::new(Self {
            curseforge: Mutex::new(curseforge::Access::open(&net, &accounts)),
            modrinth: modrinth(net.clone()),
            details: Mutex::default(),
            waiting: Mutex::default(),
            plugins: Mutex::default(),
            shared_logs: Mutex::default(),
            presence: Mutex::default(),
            // Tests must not look at the files of whoever runs them.
            downloads_folder: if https_only {
                dirs::download_dir()
            } else {
                Some(dirs.root().join("downloads"))
            },
            searching: Mutex::default(),
            opened: Mutex::default(),
            opening: Mutex::default(),
            // Tests have their own server.
            pack_hosts: if https_only {
                basalt_packs::is_allowed
            } else {
                |_| true
            },
            moving: tokio::sync::Mutex::default(),
            accounts,
            net,
            store,
            dirs,
            events,
            active: Mutex::default(),
            paused: AtomicBool::default(),
            moving_to: Mutex::default(),
            listing: Mutex::default(),
            redactor: Redactor::new(dirs::home_dir().as_deref()),
            _lock: guard,
        }))
    }

    #[must_use]
    pub fn accounts(&self) -> &AccountManager {
        &self.accounts
    }

    #[must_use]
    pub fn data_dirs(&self) -> &DataDirs {
        &self.dirs
    }

    fn view(&self, instance: Instance) -> InstanceView {
        let activity = lock(&self.active)
            .get(&instance.id)
            .and_then(|a| a.activity.clone());
        instance.view(activity)
    }

    /// Tells how an instance is now.
    fn announce(&self, id: &str) -> Result<InstanceView, AppError> {
        let view = self.view(self.store.get(id)?);
        self.events.emit(Event::Instance(Box::new(view.clone())));
        self.show_playing();
        Ok(view)
    }

    /// Takes an instance, so nothing else uses it at the same time.
    fn reserve(&self, id: &str, activity: Option<Activity>) -> Result<CancellationToken, AppError> {
        let mut active = lock(&self.active);
        if active.contains_key(id) || self.paused.load(Ordering::Relaxed) {
            return Err(AppError::Busy(id.into()));
        }
        let stop = CancellationToken::new();
        active.insert(
            id.into(),
            Active {
                activity,
                stop: stop.clone(),
            },
        );
        Ok(stop)
    }

    /// # Errors
    /// Database errors.
    pub fn instances(&self) -> Result<Vec<InstanceView>, AppError> {
        let list = self.store.list()?;
        Ok(list.into_iter().map(|i| self.view(i)).collect())
    }

    /// Games running now.
    #[must_use]
    pub fn running(&self) -> usize {
        lock(&self.active)
            .values()
            .filter(|a| matches!(a.activity, Some(Activity::Running { .. })))
            .count()
    }

    /// Both become part of file names later.
    fn check_versions(&self, game: &str, loader: Option<&LoaderVersionId>) -> Result<(), AppError> {
        for part in [Some(game), loader.map(|l| l.version.as_str())] {
            if part.is_some_and(|p| self.dirs.run(p).is_err()) {
                return Err(AppError::InvalidInput(format!("version {part:?}")));
            }
        }
        Ok(())
    }

    /// Creates an instance without downloading anything yet.
    ///
    /// # Errors
    /// Invalid values, or I/O and database errors.
    pub fn create(&self, new: NewInstance) -> Result<InstanceView, AppError> {
        let id = self.add(new, false)?;
        self.announce(&id)
    }

    /// Creates an instance whose files are about to arrive. End it with [`Self::finish_new`].
    fn create_unfinished(&self, new: NewInstance) -> Result<InstanceView, AppError> {
        let id = self.add(new, true)?;
        self.announce(&id)
    }

    /// Starts to download the game of a new instance, or deletes it if its files did not arrive.
    async fn finish_new(
        self: &Arc<Self>,
        id: &str,
        result: Result<(), AppError>,
    ) -> Result<InstanceView, AppError> {
        if let Err(error) = result.and_then(|()| self.store.set_unfinished(id, false)) {
            self.delete(id).await?;
            return Err(error);
        }
        // There is nothing before it to go back to.
        for (number, _) in self.store.changes(id)? {
            self.store.forget_change(number)?;
        }
        let kept = self.dirs.previous(id)?;
        blocking(move || remove_all(&kept)).await?;
        self.close_pack();
        self.install(id, false)?;
        self.announce(id)
    }

    fn add(&self, new: NewInstance, unfinished: bool) -> Result<String, AppError> {
        let name = clean_name(&new.name)?;
        self.check_versions(&new.game, new.loader.as_ref())?;
        let id = {
            // Two that arrive at once with the same name cannot take the same folder.
            static NAMING: Mutex<()> = Mutex::new(());
            let _guard = lock(&NAMING);
            let id = new_id(&name, &self.dirs)?;
            std::fs::create_dir_all(self.dirs.instance(&id)?)?;
            id
        };
        self.store.add(&Instance {
            id: id.clone(),
            name,
            icon: decode_icon(new.icon.as_deref())?,
            group: None,
            game: new.game,
            loader: new.loader,
            options: GameOptions::default(),
            installed: false,
            created_at: now(),
            last_played: None,
            played_seconds: 0,
            crash: None,
            pack: None,
        })?;
        self.store.set_unfinished(&id, unfinished)?;
        Ok(id)
    }

    /// # Errors
    /// Invalid values, an unknown instance or database errors.
    pub fn edit(&self, id: &str, edit: InstanceEdit) -> Result<InstanceView, AppError> {
        edit.options.check()?;
        let mut instance = self.store.get(id)?;
        instance.name = clean_name(&edit.name)?;
        instance.icon = decode_icon(edit.icon.as_deref())?;
        instance.group = clean_group(edit.group)?;
        let joins = instance.options.is_apart() && !edit.options.is_apart();
        instance.options = edit.options;
        self.store.edit(&instance)?;
        if joins {
            self.join_shared_options(id)?;
            self.join_shared_lists(id)?;
        }
        self.announce(id)
    }

    /// Copies an instance with its worlds and files.
    ///
    /// # Errors
    /// [`AppError::Busy`] if it is in use; I/O or database errors.
    pub async fn duplicate(&self, id: &str, name: &str) -> Result<InstanceView, AppError> {
        let mut instance = self.store.get(id)?;
        self.reserve(id, None)?;
        let _source = Reserved(self, id.into());
        instance.name = clean_name(name)?;
        instance.id = new_id(&instance.name, &self.dirs)?;
        instance.created_at = now();
        let (from, to) = (self.dirs.instance(id)?, self.dirs.instance(&instance.id)?);
        let target = to.clone();
        let copied = blocking(move || storage::copy_folder(&from, &to)).await;
        if let Err(error) = copied.and_then(|()| self.store.add(&instance)) {
            // Only what was just copied.
            let _ = blocking(move || Ok(std::fs::remove_dir_all(target)?)).await;
            return Err(error);
        }
        // Where each file came from. The copies are compared before trusting it.
        self.store
            .save_content(&instance.id, &[], &self.store.content(id)?)?;
        self.store
            .set_pack(&instance.id, self.store.pack(id)?.as_ref())?;
        self.store.copy_content_groups(id, &instance.id)?;
        self.announce(&instance.id)
    }

    /// Deletes an instance with its worlds and files.
    ///
    /// # Errors
    /// [`AppError::Busy`] if it is in use; I/O or database errors.
    pub async fn delete(&self, id: &str) -> Result<(), AppError> {
        self.store.get(id)?;
        self.reserve(id, None)?;
        let _reserved = Reserved(self, id.into());
        for folder in instance_folders(&self.dirs, id)? {
            blocking(move || remove_all(&folder)).await?;
        }
        self.remove_shortcut_icon(id)?;
        self.store.remove(id)?;
        self.events.emit(Event::Removed(id.into()));
        Ok(())
    }

    /// Game folder of an instance.
    ///
    /// # Errors
    /// Unknown instance or I/O errors.
    pub fn folder(&self, id: &str) -> Result<PathBuf, AppError> {
        self.store.get(id)?;
        let folder = self.dirs.instance(id)?;
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// # Errors
    /// Database errors.
    pub fn settings(&self) -> Result<Settings, AppError> {
        self.store.settings()
    }

    /// # Errors
    /// Invalid values or database errors.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), AppError> {
        settings.check()?;
        let before = self.store.settings()?.share;
        self.store.save_settings(settings)?;
        if settings.share.options && !before.options {
            self.forget_shared_options()?;
        }
        self.forget_shared_lists(before, settings.share)?;
        self.net.set_concurrency(settings.concurrency as usize);
        self.show_playing();
        Ok(())
    }

    /// Versions of the game, newest first.
    ///
    /// # Errors
    /// Network errors when nothing is stored.
    pub async fn game_versions(&self) -> Result<Vec<GameVersion>, AppError> {
        let cancel = CancellationToken::new();
        let manifest = VersionManifest::load(&self.net, &self.dirs, &cancel).await?;
        let versions = manifest.versions.into_iter();
        Ok(versions
            .map(|v| GameVersion {
                id: v.id,
                kind: v.kind,
                release_time: v.release_time,
            })
            .collect())
    }

    fn new_listing(&self) -> CancellationToken {
        let fresh = CancellationToken::new();
        std::mem::replace(&mut *lock(&self.listing), fresh.clone()).cancel();
        fresh
    }

    /// Game versions a loader supports, newest first. Cancels the previous list of a loader.
    ///
    /// # Errors
    /// Network errors when nothing is stored, or cancellation.
    pub async fn loader_games(&self, loader: Loader) -> Result<Vec<String>, AppError> {
        let cancel = self.new_listing();
        self.catalog(&cancel).games(loader).await
    }

    /// Versions of a loader for a game, newest first. Cancels the previous list of a loader.
    ///
    /// # Errors
    /// Network errors when nothing is stored, or cancellation.
    pub async fn loader_versions(
        &self,
        loader: Loader,
        game: &str,
    ) -> Result<Vec<LoaderVersion>, AppError> {
        let cancel = self.new_listing();
        self.catalog(&cancel).versions(loader, game).await
    }

    fn catalog<'a>(&'a self, cancel: &'a CancellationToken) -> Catalog<'a> {
        Catalog {
            net: &self.net,
            dirs: &self.dirs,
            cancel,
        }
    }

    /// Java installations of the system.
    pub async fn detect_java(&self) -> Vec<JavaInstall> {
        java::detect().await
    }

    /// Runs a Java chosen by the user to know its version.
    ///
    /// # Errors
    /// [`AppError::JavaUnavailable`] if it does not work.
    pub async fn check_java(&self, path: &str) -> Result<JavaInstall, AppError> {
        java::probe(std::path::Path::new(path)).await
    }

    /// Stops an installation, a start or a game.
    pub fn stop(&self, id: &str) {
        if let Some(active) = lock(&self.active).get(id) {
            active.stop.cancel();
        }
    }

    fn set_activity(&self, id: &str, activity: Activity) {
        if let Some(active) = lock(&self.active).get_mut(id) {
            active.activity = Some(activity);
        }
    }

    /// Downloads the files of an instance, or checks all of them if `repair`. Ends in the
    /// background; the result arrives as events.
    ///
    /// # Errors
    /// [`AppError::Busy`] if it is in use, or an unknown instance.
    pub fn install(self: &Arc<Self>, id: &str, repair: bool) -> Result<(), AppError> {
        let instance = self.store.get(id)?;
        let task = TaskId::new();
        let stop = self.reserve(id, Some(Activity::Installing { task }))?;
        tokio::spawn(Arc::clone(self).install_task(instance, task, repair, stop));
        Ok(())
    }

    /// Starts the game with the active account, in a world or a server if there is a target.
    /// Continues in the background until it closes.
    ///
    /// # Errors
    /// [`AppError::NoAccount`], [`AppError::Busy`] if it is in use, or an unknown instance or
    /// world.
    pub fn play(self: &Arc<Self>, id: &str, target: Option<PlayTarget>) -> Result<(), AppError> {
        let instance = self.store.get(id)?;
        let target = target.map(|t| self.quick_play(id, t)).transpose()?;
        let account = self.accounts.active()?.ok_or(AppError::NoAccount)?;
        let task = TaskId::new();
        let stop = self.reserve(id, Some(Activity::Starting { task }))?;
        tokio::spawn(Arc::clone(self).play_task(instance, account.id, target, task, stop));
        Ok(())
    }
}
