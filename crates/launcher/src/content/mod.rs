//! Mods, packs and shaders of each instance.
//!
//! Files change only through a [`Change`]: new files are downloaded and checked in a folder of the
//! launcher first, and what they replace is kept there, so it can be undone.

mod export;
mod files;
mod pack;
#[cfg(test)]
mod pack_tests;
mod plan;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
};

use basalt_content::{
    Category, Channel, ContentProvider, Project, ProjectKind, SearchPage, SearchQuery, Source,
    Version, VersionFilter,
};
use basalt_core::{
    error::AppError,
    task::{TaskId, TaskReporter},
};
use basalt_net::{Download, Hash, Verify};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    Activity, Launcher, LoaderVersionId, Reserved, blocking, instance::Instance, lock, now,
    run::Sink,
};
pub use export::{ExportChoices, ExportEntry, ExportRequest};
pub(crate) use files::recover;
use files::{Move, Place, Roots};
pub(crate) use pack::{Opened, PackState};
pub use pack::{PackAction, PackItem, PackLink, PackPlan, PackSource};
pub use plan::{
    Chosen, ContentRequest, GameChange, InstallPlan, OptionalItem, PlanItem, PlanProblem,
    ProjectRef, Stopped, Update,
};

/// Changes that can be undone. The files of older ones are deleted.
const KEPT_CHANGES: usize = 10;

/// What is known about a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// Inside the game folder, with `/` and as if it was enabled.
    pub path: String,
    pub kind: ProjectKind,
    pub size: u64,
    pub modified: u64,
    /// Nothing for folders.
    pub sha1: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub mod_id: Option<String>,
    pub link: Option<LinkTo>,
    /// The sources were asked about it, even if they did not know it.
    pub looked_up: bool,
    pub locked: bool,
}

impl Entry {
    fn new(path: String, kind: ProjectKind, size: u64, modified: u64) -> Self {
        Self {
            path,
            kind,
            size,
            modified,
            sha1: None,
            name: None,
            version: None,
            mod_id: None,
            link: None,
            looked_up: false,
            locked: false,
        }
    }

    fn file(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    fn title(&self) -> String {
        let link = self.link.as_ref().map(|link| link.title.clone());
        link.or_else(|| self.name.clone())
            .unwrap_or_else(|| self.file().into())
    }
}

/// Where a file comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LinkTo {
    pub source: Source,
    pub project: String,
    pub version: String,
    pub number: String,
    pub channel: Channel,
    pub published: String,
    pub title: String,
    pub icon_url: Option<String>,
}

impl LinkTo {
    fn new(version: &Version, project: Option<&Project>) -> Self {
        Self {
            source: Source::Modrinth,
            project: version.project.clone(),
            version: version.id.clone(),
            number: version.number.clone(),
            channel: version.channel,
            published: version.published.clone(),
            title: project.map_or_else(|| version.name.clone(), |p| p.title.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Game {
    pub version: String,
    pub loader: Option<LoaderVersionId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Install,
    Update,
    Remove,
    Import,
    /// Another version of the game or its loader.
    Game,
    /// Another version of its modpack.
    Pack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Change {
    pub kind: ChangeKind,
    pub at: u64,
    pub titles: Vec<String>,
    /// Where its files are kept.
    pub folder: String,
    pub moves: Vec<Move>,
    pub before: Vec<Entry>,
    pub after: Vec<Entry>,
    /// Old and new.
    pub games: Option<(Game, Game)>,
    /// Old and new modpack.
    #[serde(default)]
    pub packs: Option<(Option<PackState>, Option<PackState>)>,
}

/// The last change, as the UI sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ContentChange {
    pub kind: ChangeKind,
    pub at: u64,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ContentItem {
    /// Identifies it inside the instance.
    pub path: String,
    pub file: String,
    pub kind: ProjectKind,
    /// World of a data pack.
    pub world: Option<String>,
    pub title: String,
    pub version: Option<String>,
    pub enabled: bool,
    pub locked: bool,
    pub size: u64,
    pub modified: u64,
    pub icon_url: Option<String>,
    pub project: Option<String>,
    pub version_id: Option<String>,
    /// The modpack of the instance decides about it.
    pub from_pack: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ContentList {
    pub items: Vec<ContentItem>,
    /// Files that the sources were not asked about yet.
    pub unknown: bool,
    /// What would be undone.
    pub last: Option<ContentChange>,
}

fn item((entry, enabled): (Entry, bool), pack: Option<&PackState>) -> ContentItem {
    ContentItem {
        from_pack: pack.is_some_and(|pack| pack.owns(&entry)),
        file: entry.file().into(),
        title: entry.title(),
        kind: entry.kind,
        world: files::world_of(&entry.path).map(Into::into),
        version: entry
            .link
            .as_ref()
            .map(|link| link.number.clone())
            .or(entry.version),
        enabled,
        locked: entry.locked,
        size: entry.size,
        modified: entry.modified,
        icon_url: entry.link.as_ref().and_then(|link| link.icon_url.clone()),
        project: entry.link.as_ref().map(|link| link.project.clone()),
        version_id: entry.link.map(|link| link.version),
        path: entry.path,
    }
}

/// Files that a change adds, removes or disables.
struct Work {
    kind: ChangeKind,
    /// The last value is true if others need it.
    versions: Vec<(ProjectKind, Version, bool)>,
    world: Option<String>,
    imports: Vec<PathBuf>,
    remove: Vec<String>,
    disable: Vec<String>,
    game: Option<Game>,
    pack: Option<pack::PackWork>,
}

impl Work {
    fn new(kind: ChangeKind) -> Self {
        Self {
            kind,
            versions: Vec::new(),
            world: None,
            imports: Vec::new(),
            remove: Vec::new(),
            disable: Vec::new(),
            game: None,
            pack: None,
        }
    }
}

/// A new file that waits in the folder of the change.
struct Arrival {
    place: String,
    entry: Entry,
    needed: bool,
}

fn same_place(entry: &Entry, kind: ProjectKind, world: Option<&str>) -> bool {
    entry.kind == kind && (kind != ProjectKind::DataPack || files::world_of(&entry.path) == world)
}

fn loader_name(instance: &Instance) -> Option<&'static str> {
    instance.loader.as_ref().map(|loader| loader.kind.id())
}

impl Launcher {
    fn new_search(&self) -> CancellationToken {
        let fresh = CancellationToken::new();
        std::mem::replace(&mut *lock(&self.searching), fresh.clone()).cancel();
        fresh
    }

    /// Finds projects. Cancels the previous search.
    ///
    /// # Errors
    /// Network errors or cancellation.
    pub async fn search(&self, query: &SearchQuery) -> Result<SearchPage, AppError> {
        self.modrinth.search(query, &self.new_search()).await
    }

    /// # Errors
    /// Network errors when nothing is stored.
    pub async fn categories(&self) -> Result<Vec<Category>, AppError> {
        let never = CancellationToken::new();
        self.modrinth.categories(&self.dirs, &never).await
    }

    /// # Errors
    /// Network errors or an unknown project.
    pub async fn project(&self, id: &str) -> Result<Project, AppError> {
        self.modrinth.project(id, &CancellationToken::new()).await
    }

    /// Name and icon of some projects, in any order.
    ///
    /// # Errors
    /// Network errors.
    pub async fn project_names(&self, ids: &[String]) -> Result<Vec<ProjectRef>, AppError> {
        let never = CancellationToken::new();
        let found = self.modrinth.projects(ids, &never).await?;
        let found = found.into_iter().map(|project| ProjectRef {
            id: project.id,
            title: project.title,
            icon_url: project.icon_url,
        });
        Ok(found.collect())
    }

    /// Every version of a project, newest first.
    ///
    /// # Errors
    /// Network errors or an unknown project.
    pub async fn project_versions(&self, id: &str) -> Result<Vec<Version>, AppError> {
        let (all, never) = (VersionFilter::default(), CancellationToken::new());
        self.modrinth.versions(id, &all, &never).await
    }

    /// A version with its changes.
    ///
    /// # Errors
    /// Network errors or an unknown version.
    pub async fn project_version(&self, id: &str) -> Result<Version, AppError> {
        self.modrinth.version(id, &CancellationToken::new()).await
    }

    /// Names of the worlds of an instance.
    ///
    /// # Errors
    /// Unknown instance.
    pub async fn worlds(&self, id: &str) -> Result<Vec<String>, AppError> {
        self.store.get(id)?;
        let game = self.dirs.instance(id)?;
        blocking(move || Ok(files::worlds(&game))).await
    }

    /// Reads the folders of an instance and saves what changed. Call it with `moving` taken.
    async fn read_content(&self, instance: &Instance) -> Result<Vec<(Entry, bool)>, AppError> {
        let id = &instance.id;
        let (game, known) = (self.dirs.instance(id)?, self.store.content(id)?);
        let loader = loader_name(instance);
        let scan = blocking(move || files::scan(&game, known, loader)).await?;
        if !scan.gone.is_empty() || !scan.changed.is_empty() {
            self.store.save_content(id, &scan.gone, &scan.changed)?;
        }
        Ok(scan.entries)
    }

    async fn entries(&self, instance: &Instance) -> Result<Vec<(Entry, bool)>, AppError> {
        let _moving = self.moving.lock().await;
        self.read_content(instance).await
    }

    /// Content of an instance. It does not use the network.
    ///
    /// # Errors
    /// Unknown instance, I/O or database errors.
    pub async fn content(&self, id: &str) -> Result<ContentList, AppError> {
        let entries = self.entries(&self.store.get(id)?).await?;
        let last = self.store.changes(id)?.into_iter().next();
        let pack = self.store.pack(id)?;
        Ok(ContentList {
            unknown: entries
                .iter()
                .any(|(entry, _)| !entry.looked_up && entry.sha1.is_some()),
            items: entries
                .into_iter()
                .map(|one| item(one, pack.as_ref()))
                .collect(),
            last: last.map(|(_, change)| ContentChange {
                kind: change.kind,
                at: change.at,
                titles: change.titles,
            }),
        })
    }

    /// Finds out where the files that the user added on their own come from.
    ///
    /// # Errors
    /// Network errors, unknown instance, I/O or database errors.
    pub async fn identify_content(&self, id: &str) -> Result<ContentList, AppError> {
        let instance = self.store.get(id)?;
        let entries = self.entries(&instance).await?.into_iter();
        let mut unknown: Vec<Entry> = entries
            .map(|(entry, _)| entry)
            .filter(|entry| !entry.looked_up && entry.sha1.is_some())
            .collect();
        let hashes: Vec<String> = unknown.iter().filter_map(|e| e.sha1.clone()).collect();
        if !hashes.is_empty() {
            let never = CancellationToken::new();
            let found = self.modrinth.identify(&hashes, &never).await?;
            let names = self.names(found.values(), &never).await?;
            for entry in &mut unknown {
                entry.looked_up = true;
                if let Some(version) = entry.sha1.as_ref().and_then(|hash| found.get(hash)) {
                    entry.link = Some(LinkTo::new(version, names.get(&version.project)));
                }
            }
            let _moving = self.moving.lock().await;
            // Something may have changed while waiting for the answer.
            let now: HashMap<String, Entry> = self
                .store
                .content(id)?
                .into_iter()
                .map(|entry| (entry.path.clone(), entry))
                .collect();
            unknown.retain(|entry| now.get(&entry.path).is_some_and(|e| e.sha1 == entry.sha1));
            self.store.save_content(id, &[], &unknown)?;
        }
        self.content(id).await
    }

    /// Projects of some versions, by identifier.
    async fn names(
        &self,
        versions: impl Iterator<Item = &Version> + Send,
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Project>, AppError> {
        let ids: HashSet<String> = versions.map(|version| version.project.clone()).collect();
        let ids: Vec<String> = ids.into_iter().collect();
        let projects = self.modrinth.projects(&ids, cancel).await?;
        Ok(projects.into_iter().map(|p| (p.id.clone(), p)).collect())
    }

    /// Enables or disables files.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use, or I/O errors. Then nothing changes.
    pub async fn enable_content(
        &self,
        id: &str,
        paths: &[String],
        enabled: bool,
    ) -> Result<ContentList, AppError> {
        self.store.get(id)?;
        self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let _moving = self.moving.lock().await;
            let (game, paths) = (self.dirs.instance(id)?, paths.to_vec());
            blocking(move || {
                let mut moves = Vec::new();
                for path in &paths {
                    let found = files::locate(&game, path)?;
                    let (now, name) = found.ok_or_else(|| AppError::NotFound(path.clone()))?;
                    let plain = name.strip_suffix(".disabled").unwrap_or(&name);
                    let wanted = if enabled {
                        plain.into()
                    } else {
                        files::disabled(plain)
                    };
                    if wanted != name {
                        moves.push((now, basalt_core::paths::safe_join(&game, &wanted)?));
                    }
                }
                files::all_or_none(&moves)
            })
            .await?;
        }
        self.content(id).await
    }

    /// Keeps a file in its version, or lets it be updated again.
    ///
    /// # Errors
    /// Unknown instance or file, or database errors.
    pub async fn lock_content(
        &self,
        id: &str,
        path: &str,
        locked: bool,
    ) -> Result<ContentList, AppError> {
        {
            let _moving = self.moving.lock().await;
            let mut entry = self
                .store
                .content(id)?
                .into_iter()
                .find(|entry| entry.path == path)
                .ok_or_else(|| AppError::NotFound(path.into()))?;
            entry.locked = locked;
            self.store.save_content(id, &[], &[entry])?;
        }
        self.content(id).await
    }

    /// Removes files. It can be undone.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use, or I/O errors. Then nothing changes.
    pub async fn remove_content(
        &self,
        id: &str,
        paths: Vec<String>,
    ) -> Result<ContentList, AppError> {
        let mut work = Work::new(ChangeKind::Remove);
        work.remove = paths;
        self.work(id, work).await
    }

    /// Copies files of the user into an instance.
    ///
    /// # Errors
    /// [`AppError::InvalidInput`] if one is not content, [`AppError::NoWorld`] for a data pack
    /// without a world, [`AppError::Conflict`] if it is already there, or as [`Self::remove_content`].
    pub async fn import_content(
        &self,
        id: &str,
        files: Vec<PathBuf>,
        world: Option<String>,
    ) -> Result<ContentList, AppError> {
        let mut work = Work::new(ChangeKind::Import);
        work.imports = files;
        work.world = world;
        self.work(id, work).await
    }

    /// Installs exactly these versions, instead of the ones of the same projects.
    ///
    /// # Errors
    /// Network errors, cancellation, or as [`Self::import_content`]. Then nothing changes.
    pub async fn install_content(
        &self,
        id: &str,
        chosen: Vec<Chosen>,
        world: Option<String>,
    ) -> Result<ContentList, AppError> {
        let mut work = Work::new(ChangeKind::Install);
        work.versions = self.chosen(chosen).await?;
        work.world = world;
        self.work(id, work).await
    }

    async fn chosen(
        &self,
        chosen: Vec<Chosen>,
    ) -> Result<Vec<(ProjectKind, Version, bool)>, AppError> {
        let ids: Vec<String> = chosen.iter().map(|one| one.version.clone()).collect();
        let never = CancellationToken::new();
        let found = self.modrinth.versions_by_id(&ids, &never).await?;
        let mut found: HashMap<String, Version> =
            found.into_iter().map(|v| (v.id.clone(), v)).collect();
        chosen
            .into_iter()
            .map(|one| {
                let version = found.remove(&one.version);
                let version = version.ok_or(AppError::NotFound(one.version))?;
                Ok((one.kind, version, one.needed))
            })
            .collect()
    }

    /// Changes the game or the loader of an instance, together with its content.
    ///
    /// # Errors
    /// As [`Self::install_content`].
    pub async fn change_game(
        &self,
        id: &str,
        game: &str,
        loader: Option<LoaderVersionId>,
        chosen: Vec<Chosen>,
        disable: Vec<String>,
    ) -> Result<ContentList, AppError> {
        self.check_versions(game, loader.as_ref())?;
        if self.store.get(id)?.pack.is_some() {
            return Err(AppError::InvalidInput(
                "its modpack decides the game".into(),
            ));
        }
        let mut work = Work::new(ChangeKind::Game);
        work.versions = self.chosen(chosen).await?;
        work.disable = disable;
        work.game = Some(Game {
            version: game.into(),
            loader,
        });
        self.work(id, work).await
    }

    async fn work(&self, id: &str, work: Work) -> Result<ContentList, AppError> {
        let instance = self.store.get(id)?;
        let task = TaskId::new();
        let stop = self.reserve(id, Some(Activity::Installing { task }))?;
        let result = {
            let _reserved = Reserved(self, id.into());
            let _ = self.announce(id);
            let sink = Sink(&*self.events);
            let reporter = Mutex::new(TaskReporter::resume(task, &sink));
            let progress = |done, total| lock(&reporter).progress(done, Some(total));
            let folder = Uuid::new_v4().to_string();
            let result = self.apply(&instance, work, &folder, &stop, &progress).await;
            // While a change is written down, its folder may hold the only copy of a file.
            if result.is_err() && !self.store.uses_folder(id, &folder)? {
                let kept = Roots::new(&self.dirs, id, &folder)?.kept;
                blocking(move || {
                    files::remove_folder(&kept);
                    Ok(())
                })
                .await?;
            }
            let reporter = reporter
                .into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // The caller gets the error and tells it once.
            reporter.end(result.as_ref().map(|_| ()).map_err(|_| AppError::Cancelled));
            result
        };
        self.announce(id)?;
        result?;
        self.content(id).await
    }

    async fn apply(
        &self,
        instance: &Instance,
        mut work: Work,
        folder: &str,
        stop: &CancellationToken,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> Result<(), AppError> {
        if let Some(pack) = work.pack.take() {
            return self
                .apply_pack(instance, pack, folder, stop, progress)
                .await;
        }
        let id = &instance.id;
        let roots = Roots::new(&self.dirs, id, folder)?;
        let loader = match &work.game {
            Some(game) => game.loader.as_ref().map(|l| l.kind.id()),
            None => loader_name(instance),
        };
        let names = self
            .names(work.versions.iter().map(|(_, v, _)| v), stop)
            .await?;
        let (mut arrivals, mut downloads) = (Vec::new(), Vec::new());
        for (index, (kind, version, needed)) in work.versions.iter().enumerate() {
            let missing = || AppError::NotFound(format!("file of {}", version.name));
            let file = version.file().ok_or_else(missing)?;
            let path = in_folder(*kind, work.world.as_deref(), &file.name)?;
            let mut entry = Entry::new(path, *kind, file.size, 0);
            entry.link = Some(LinkTo::new(version, names.get(&version.project)));
            entry.looked_up = true;
            let place = format!("new/{index}");
            downloads.push(Download {
                url: file.url.clone(),
                path: basalt_core::paths::safe_join(&roots.kept, &place)?,
                size: Some(file.size),
                hash: Some(Hash::Sha512(file.sha512.clone())),
            });
            arrivals.push(Arrival {
                place,
                entry,
                needed: *needed,
            });
        }
        self.net
            .download_all(downloads, Verify::Hash, stop, progress)
            .await?;

        let kept = roots.kept.clone();
        let (imports, world) = (work.imports.clone(), work.world.clone());
        arrivals = blocking(move || {
            for file in imports {
                let place = format!("new/{}", arrivals.len());
                let kind = files::recognize(&file)?;
                let name = file.file_name().and_then(|name| name.to_str());
                let name = name.ok_or_else(|| AppError::InvalidInput("file name".into()))?;
                let path = in_folder(kind, world.as_deref(), name)?;
                let to = basalt_core::paths::safe_join(&kept, &place)?;
                std::fs::create_dir_all(to.parent().unwrap_or(&kept))?;
                std::fs::copy(&file, to)?;
                let entry = Entry::new(path, kind, 0, 0);
                arrivals.push(Arrival {
                    place,
                    entry,
                    needed: false,
                });
            }
            for one in &mut arrivals {
                let path = basalt_core::paths::safe_join(&kept, &one.place)?;
                files::describe(&path, &mut one.entry, loader)?;
                let meta = std::fs::metadata(&path)?;
                one.entry.size = meta.len();
                let modified = meta.modified().ok();
                let modified = modified.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
                one.entry.modified = modified.map_or(0, |d| d.as_secs());
            }
            Ok(arrivals)
        })
        .await?;
        if stop.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let _moving = self.moving.lock().await;
        let present = self.read_content(instance).await?;
        let change = arrange(instance, work, folder, arrivals, &present, &roots)?;
        self.commit(id, roots, change).await
    }

    /// Moves the files of a change and writes it down. Call it with `moving` taken.
    async fn commit(&self, id: &str, roots: Roots, change: Change) -> Result<(), AppError> {
        if change.moves.is_empty() && change.games.is_none() && change.packs.is_none() {
            files::remove_folder(&roots.kept);
            return Ok(());
        }
        let number = self.store.begin_change(id, &change)?;
        let (change, moved) = blocking(move || {
            let moved = files::forward(&roots, &change.moves);
            Ok((change, moved))
        })
        .await?;
        if let Err(error) = moved.and_then(|()| self.store.end_change(id, number, &change)) {
            recover(&self.store, &self.dirs)?;
            return Err(error);
        }
        // The change is done, whatever happens to the old ones.
        if let Err(error) = self.forget_old(id).await {
            tracing::warn!(%error, "old changes not deleted");
        }
        Ok(())
    }

    async fn forget_old(&self, id: &str) -> Result<(), AppError> {
        for (number, change) in self.store.changes(id)?.into_iter().skip(KEPT_CHANGES) {
            self.store.forget_change(number)?;
            let kept = Roots::new(&self.dirs, id, &change.folder)?.kept;
            blocking(move || {
                files::remove_folder(&kept);
                Ok(())
            })
            .await?;
        }
        Ok(())
    }

    /// Takes back the last change.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if there is none, [`AppError::Conflict`] if another file is now in
    /// that place, or [`AppError::Busy`] if the instance is in use. Then nothing changes.
    pub async fn undo_content(&self, id: &str) -> Result<ContentList, AppError> {
        self.store.get(id)?;
        self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let _moving = self.moving.lock().await;
            let last = self.store.changes(id)?.into_iter().next();
            let (number, change) = last.ok_or_else(|| AppError::NotFound("change".into()))?;
            let roots = Roots::new(&self.dirs, id, &change.folder)?;
            self.store.reopen_change(number)?;
            let (moves, kept) = (change.moves.clone(), roots.kept.clone());
            let aside = change.kind == ChangeKind::Pack;
            if let Err(error) = blocking(move || files::backward(&roots, &moves, aside)).await {
                self.store.finish_again(number)?;
                return Err(error);
            }
            self.store.drop_change(id, number, &change)?;
            blocking(move || {
                files::remove_folder(&kept);
                Ok(())
            })
            .await?;
        }
        self.announce(id)?;
        self.content(id).await
    }
}

/// Path of a file by its name, which comes from outside.
fn in_folder(kind: ProjectKind, world: Option<&str>, name: &str) -> Result<String, AppError> {
    if name.contains(['/', '\\']) || name == "." || files::is_disabled(name) {
        return Err(AppError::UnsafePath(name.into()));
    }
    Ok(format!("{}/{name}", files::folder(kind, world)?))
}

/// Decides every movement, before touching anything.
fn arrange(
    instance: &Instance,
    work: Work,
    folder: &str,
    arrivals: Vec<Arrival>,
    present: &[(Entry, bool)],
    roots: &Roots,
) -> Result<Change, AppError> {
    let world = work.world.as_deref();
    let mut change = Change {
        kind: work.kind,
        at: now(),
        titles: Vec::new(),
        folder: folder.into(),
        moves: Vec::new(),
        before: Vec::new(),
        after: Vec::new(),
        games: work.game.map(|new| {
            let old = Game {
                version: instance.game.clone(),
                loader: instance.loader.clone(),
            };
            (old, new)
        }),
        packs: None,
    };
    let mut leaving: HashSet<&str> = HashSet::new();
    for path in &work.remove {
        let entry = present.iter().find(|(entry, _)| entry.path == *path);
        let (entry, _) = entry.ok_or_else(|| AppError::NotFound(path.clone()))?;
        leaving.insert(&entry.path);
        change.titles.push(entry.title());
    }
    // A new version takes the place of the old one, and stays disabled if it was.
    let (mut coming, mut enable) = (Vec::new(), Vec::new());
    for one in arrivals {
        let project = one.entry.link.as_ref().map(|link| &link.project);
        let old: Vec<_> = present
            .iter()
            .filter(|(entry, _)| {
                project.is_some()
                    && entry.link.as_ref().map(|link| &link.project) == project
                    && same_place(entry, one.entry.kind, world)
            })
            .collect();
        if let Some((entry, enabled)) = old.iter().find(|(e, _)| e.sha1 == one.entry.sha1) {
            // It is already there: asking for it again means wanting it enabled.
            if !enabled {
                change.titles.push(entry.title());
                enable.push(entry.path.as_str());
            }
            continue;
        }
        if change.kind == ChangeKind::Install && !old.is_empty() && coming.is_empty() {
            change.kind = ChangeKind::Update;
        }
        leaving.extend(old.iter().map(|(entry, _)| entry.path.as_str()));
        change.titles.push(one.entry.title());
        let enabled = one.needed || old.is_empty() || old.iter().any(|(_, enabled)| *enabled);
        coming.push((one, enabled));
    }
    let mut taken: HashMap<&str, &str> = HashMap::new();
    for (entry, enabled) in present {
        if leaving.contains(entry.path.as_str()) {
            let now = files::locate(&roots.game, &entry.path)?;
            let (_, name) = now.ok_or_else(|| AppError::NotFound(entry.path.clone()))?;
            change.moves.push(Move {
                from: Place::Game(name),
                to: Place::Kept(format!("old/{}", change.before.len())),
            });
            change.before.push(entry.clone());
        } else if *enabled
            && entry.kind == ProjectKind::Mod
            && !work.disable.contains(&entry.path)
            && let Some(id) = &entry.mod_id
        {
            taken.insert(id, entry.file());
        }
    }
    for path in &work.disable {
        // One that is already disabled, or that has a new version, needs nothing.
        let on = present
            .iter()
            .any(|(entry, enabled)| entry.path == *path && *enabled);
        if on && !leaving.contains(path.as_str()) {
            change.moves.push(Move {
                from: Place::Game(path.clone()),
                to: Place::Game(files::disabled(path)),
            });
        }
    }
    for path in enable {
        let plain = path.strip_suffix(".disabled").unwrap_or(path);
        change.moves.push(Move {
            from: Place::Game(files::disabled(plain)),
            to: Place::Game(plain.into()),
        });
    }
    for (one, enabled) in &coming {
        if *enabled
            && let Some(id) = &one.entry.mod_id
            && let Some(other) = taken.insert(id, one.entry.file())
        {
            return Err(AppError::Conflict(format!("{id} ({other})")));
        }
        let path = &one.entry.path;
        let still = present.iter().any(|(entry, _)| entry.path == *path);
        if still && !leaving.contains(path.as_str()) {
            return Err(AppError::Conflict(one.entry.file().into()));
        }
        change.moves.push(Move {
            from: Place::Kept(one.place.clone()),
            to: Place::Game(if *enabled {
                path.clone()
            } else {
                files::disabled(path)
            }),
        });
    }
    change.after = coming.into_iter().map(|(one, _)| one.entry).collect();
    Ok(change)
}
