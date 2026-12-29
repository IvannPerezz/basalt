//! Modpacks: what they would change, installing them and updating them.
//!
//! An instance remembers the hash of every file that its pack put there. With it, a file that is
//! still the same belongs to the pack, and any other one belongs to the user and is not touched.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use basalt_content::{
    Channel, ContentProvider, LocalFile, Project, ProjectKind, Source, Version, VersionFilter,
};
use basalt_core::{
    archive::{Limits, extract_zip},
    error::AppError,
    paths::safe_join,
    task::{TaskId, TaskReporter},
};
use basalt_loaders::Loader;
use basalt_net::{Hash, sha1_file};
use basalt_packs::{Origin, Pack, PackFile};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{Change, ChangeKind, Entry, Game, Move, Place, Roots, Wanted, Work, files};
use crate::{
    InstanceView, Launcher, LoaderVersionId, NewInstance, blocking, instance::Instance, lock, now,
    run::Sink,
};

/// Where a modpack comes from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum PackSource {
    /// Version of a project.
    Version(String),
    /// `.mrpack` or CurseForge ZIP file of the user.
    File(PathBuf),
}

/// Modpack of an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PackLink {
    pub title: String,
    pub number: String,
    /// Nothing if it is not in any source, and then it cannot look for updates.
    pub project: Option<String>,
    pub version: Option<String>,
    pub channel: Channel,
    pub published: Option<String>,
    pub icon_url: Option<String>,
}

/// What a pack put in an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PackState {
    pub link: PackLink,
    pub files: BTreeMap<String, Packed>,
}

impl PackState {
    /// Whether a file is as the pack put it.
    pub fn owns(&self, entry: &Entry) -> bool {
        let packed = self.files.get(&entry.path);
        packed.is_some_and(|packed| Some(&packed.sha1) == entry.sha1.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Packed {
    pub sha1: String,
    pub project: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum PackAction {
    Add,
    Update,
    Remove,
}

/// A mod or a pack that would change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PackItem {
    pub path: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub kind: ProjectKind,
    pub action: PackAction,
    pub from: Option<String>,
    pub to: Option<String>,
    /// The player chooses it.
    pub optional: bool,
    /// It comes inside the pack, so no source checked it.
    pub inside: bool,
    /// Version that the user has to download from its page.
    pub manual: Option<String>,
}

/// What a modpack would do, to show it before doing it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PackPlan {
    /// To accept it.
    pub id: String,
    pub link: PackLink,
    pub summary: Option<String>,
    pub game: String,
    pub loader: Option<LoaderVersionId>,
    pub items: Vec<PackItem>,
    /// Settings and other files that change.
    pub others: u32,
    /// Files that the user changed, and stay as they are.
    pub kept: Vec<String>,
    pub download: u64,
}

/// A pack that was read and waits for an answer. Its file is deleted with it.
pub(crate) struct Opened {
    id: String,
    file: PathBuf,
    pack: Pack,
    link: PackLink,
    loader: Option<LoaderVersionId>,
    /// Projects and versions, by the SHA-1 of the file, if the pack had to ask for them.
    known: Option<Known>,
}

type Known = (HashMap<String, Project>, HashMap<String, Version>);

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// A pack that was accepted.
pub(super) struct PackWork {
    opened: Arc<Opened>,
    off: HashSet<String>,
}

/// A file as it is now.
struct OnDisk {
    enabled: bool,
    sha1: String,
}

struct Arriving {
    /// Position in the pack.
    file: usize,
    enabled: bool,
    /// Files whose place it takes.
    replaces: Vec<String>,
}

#[derive(Default)]
struct Difference {
    arriving: Vec<Arriving>,
    leaving: Vec<String>,
    kept: Vec<String>,
}

fn kind_of(path: &str) -> Option<ProjectKind> {
    let (folder, name) = path.split_once('/')?;
    // What is deeper is a part of something else.
    if name.contains('/') {
        return None;
    }
    let ending = Path::new(name).extension()?.to_str()?.to_lowercase();
    match (folder, ending.as_str()) {
        ("mods", "jar") => Some(ProjectKind::Mod),
        ("resourcepacks", "zip") => Some(ProjectKind::ResourcePack),
        ("shaderpacks", "zip") => Some(ProjectKind::Shader),
        _ => None,
    }
}

fn project_of(file: &PackFile) -> Option<&String> {
    match &file.origin {
        Origin::Remote { project, .. } => project.as_ref(),
        Origin::Inside(_) => None,
    }
}

/// The world where a file is.
fn world_folder(path: &str) -> Option<&str> {
    path.strip_prefix("saves/")?.split('/').next()
}

/// Compares what the pack put, what there is now and what the new version brings.
fn compare(
    files: &[PackFile],
    before: Option<&PackState>,
    disk: &HashMap<String, OnDisk>,
    entries: &[(Entry, bool)],
    worlds: &HashSet<String>,
    off: &HashSet<String>,
) -> Difference {
    let nothing = BTreeMap::new();
    let old = before.map_or(&nothing, |state| &state.files);
    let old_projects: HashMap<&str, &str> = old
        .iter()
        .filter_map(|(path, one)| Some((one.project.as_deref()?, path.as_str())))
        .collect();
    let locked: HashSet<&str> = entries
        .iter()
        .filter(|(entry, _)| entry.locked)
        .map(|(entry, _)| entry.path.as_str())
        .collect();
    let mut result = Difference::default();
    let mut followed: HashSet<&str> = HashSet::new();
    for (index, file) in files.iter().enumerate() {
        let path = file.path.as_str();
        let project = project_of(file);
        let previous = old.get_key_value(path).or_else(|| {
            let place = old_projects.get(project?.as_str())?;
            old.get_key_value(*place)
        });
        followed.extend(previous.map(|(place, _)| place.as_str()));
        if world_folder(path).is_some_and(|world| worlds.contains(world)) {
            continue;
        }
        let here = disk.get(path);
        if here.is_some_and(|now| now.sha1 == file.sha1) {
            // Its old version may still have another name.
            if let Some((place, packed)) = previous
                && place != path
                && disk.get(place).is_some_and(|now| now.sha1 == packed.sha1)
                && !locked.contains(place.as_str())
            {
                result.leaving.push(place.clone());
            }
            continue;
        }
        // Versions of the same project that the user installed instead.
        let own: Vec<&(Entry, bool)> = entries
            .iter()
            .filter(|(entry, _)| {
                let link = entry.link.as_ref().map(|link| &link.project);
                link.is_some()
                    && link == project
                    && old.get(&entry.path).map(|one| &one.sha1) != entry.sha1.as_ref()
            })
            .collect();
        let mut replaces = Vec::new();
        let mut enabled = file.enabled && !off.contains(path);
        if !own.is_empty() {
            if own.iter().any(|(entry, _)| entry.locked) {
                result.kept.extend(own.iter().map(|(e, _)| e.path.clone()));
                continue;
            }
            enabled = own.iter().any(|(_, enabled)| *enabled);
            replaces.extend(own.iter().map(|(entry, _)| entry.path.clone()));
        } else if let Some((place, packed)) = previous {
            // The user deleted it.
            let Some(now) = disk.get(place) else { continue };
            if now.sha1 != packed.sha1 || locked.contains(place.as_str()) {
                result.kept.push(place.clone());
                continue;
            }
            enabled = now.enabled;
            replaces.push(place.clone());
        }
        // Something else of the user has that name.
        if here.is_some() && !replaces.iter().any(|one| one == path) {
            result.kept.push(path.into());
            continue;
        }
        result.arriving.push(Arriving {
            file: index,
            enabled,
            replaces,
        });
    }
    for (path, packed) in old {
        if followed.contains(path.as_str()) || world_folder(path).is_some() {
            continue;
        }
        match disk.get(path) {
            Some(now) if now.sha1 == packed.sha1 && !locked.contains(path.as_str()) => {
                result.leaving.push(path.clone());
            }
            Some(_) => result.kept.push(path.clone()),
            None => {}
        }
    }
    result.kept.sort();
    result.kept.dedup();
    result
}

/// Hash of the files that a pack put or would put.
fn look(game: &Path, paths: HashSet<String>) -> Result<HashMap<String, OnDisk>, AppError> {
    let mut found = HashMap::new();
    for path in paths {
        if let Some((full, name)) = files::locate(game, &path)? {
            let now = OnDisk {
                enabled: name == path,
                // A folder, or something that cannot be read, is not what the pack put.
                sha1: sha1_file(&full).unwrap_or_default(),
            };
            found.insert(path, now);
        }
    }
    Ok(found)
}

impl Launcher {
    fn new_opening(&self) -> CancellationToken {
        let fresh = CancellationToken::new();
        std::mem::replace(&mut *lock(&self.opening), fresh.clone()).cancel();
        fresh
    }

    /// Forgets the pack that was being shown.
    pub fn close_pack(&self) {
        self.new_opening();
        lock(&self.opened).take();
    }

    /// Reads a modpack and tells what it would do: in a new instance, or in one that has it.
    /// Cancels the previous one. `task` reports the download.
    ///
    /// # Errors
    /// Network errors, cancellation, packs that are damaged or not safe, or I/O errors.
    pub async fn plan_pack(
        &self,
        source: PackSource,
        instance: Option<&str>,
        task: TaskId,
    ) -> Result<PackPlan, AppError> {
        let cancel = self.new_opening();
        let instance = instance.map(|id| self.store.get(id)).transpose()?;
        let opened = Arc::new(self.open_pack(source, task, &cancel).await?);
        let plan = self
            .describe_pack(&opened, instance.as_ref(), &cancel)
            .await?;
        let mut current = lock(&self.opened);
        // Another one may have been asked for in the meantime.
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        *current = Some(opened);
        Ok(plan)
    }

    async fn open_pack(
        &self,
        source: PackSource,
        task: TaskId,
        cancel: &CancellationToken,
    ) -> Result<Opened, AppError> {
        let id = Uuid::new_v4().to_string();
        let file = safe_join(&self.packs_folder(), &format!("{id}.mrpack"))?;
        // Deletes the file whatever happens.
        let mut opened = Opened {
            id,
            file: file.clone(),
            pack: Pack {
                name: String::new(),
                version: String::new(),
                summary: None,
                game: String::new(),
                loader: None,
                files: Vec::new(),
                listed: Vec::new(),
            },
            link: PackLink {
                title: String::new(),
                number: String::new(),
                project: None,
                version: None,
                channel: Channel::Release,
                published: None,
                icon_url: None,
            },
            loader: None,
            known: None,
        };
        let version = match source {
            PackSource::Version(version) => {
                let version = self.sources().version(&version, cancel).await?;
                let found = version.files.iter().find(|one| one.primary);
                let found = found.or_else(|| version.file());
                let found = found.ok_or_else(|| AppError::NotFound("file of the pack".into()))?;
                let wanted = Wanted {
                    url: found.url.clone(),
                    path: file.clone(),
                    size: found.size,
                    hash: found.hash(),
                };
                let sink = Sink(&*self.events);
                let reporter = Mutex::new(TaskReporter::resume(task, &sink));
                let progress = |done, total| lock(&reporter).progress(done, Some(total));
                let result = self.fetch(vec![wanted], cancel, &progress).await;
                let reporter = reporter
                    .into_inner()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                reporter.end(result.as_ref().map(|_| ()).map_err(|_| AppError::Cancelled));
                result?;
                Some(version)
            }
            PackSource::File(from) => {
                let to = file.clone();
                let hash = blocking(move || {
                    if let Some(folder) = to.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    std::fs::copy(from, &to)?;
                    Ok(sha1_file(&to)?)
                })
                .await?;
                // It is a guess that only helps to update it later.
                let found = self.identify(vec![(hash.clone(), file.clone())], cancel);
                match found.await {
                    Ok((mut found, _)) => found.remove(&hash),
                    Err(error) => {
                        tracing::warn!(%error, "it is not known where the pack comes from");
                        None
                    }
                }
            }
        };
        let hosts = self.pack_hosts;
        opened.pack = blocking(move || basalt_packs::read(&file, &hosts)).await?;
        if !opened.pack.listed.is_empty() {
            opened.known = Some(self.find_listed(&mut opened.pack, cancel).await?);
        }
        let pack = &opened.pack;
        opened.link.title.clone_from(&pack.name);
        opened.link.number.clone_from(&pack.version);
        if let Some(version) = version {
            // Of CurseForge only the identifiers can be saved. The file already has a name.
            if Source::of(&version.project) == Source::CurseForge {
                opened.link.project = Some(version.project);
                opened.link.version = Some(version.id);
            } else {
                let names = self.names(std::iter::once(&version), cancel).await?;
                if let Some(project) = names.get(&version.project) {
                    opened.link.title.clone_from(&project.title);
                    opened.link.icon_url.clone_from(&project.icon_url);
                }
                opened.link.number = version.number;
                opened.link.channel = version.channel;
                opened.link.project = Some(version.project);
                opened.link.version = Some(version.id);
                opened.link.published = Some(version.published);
            }
        }
        if let Some((kind, version)) = &pack.loader {
            opened.loader = Some(LoaderVersionId {
                kind: *kind,
                version: self
                    .known_version(*kind, &pack.game, version, cancel)
                    .await?,
            });
        }
        self.check_versions(&pack.game, opened.loader.as_ref())?;
        Ok(opened)
    }

    /// Finds out what the files of a pack of `CurseForge` are.
    async fn find_listed(
        &self,
        pack: &mut Pack,
        cancel: &CancellationToken,
    ) -> Result<Known, AppError> {
        let sources = self.sources();
        if sources.curseforge.is_none() {
            return Err(AppError::NoKey("CurseForge".into()));
        }
        let id = |number: u32| format!("curseforge:{number}");
        let ids: Vec<String> = pack.listed.iter().map(|one| id(one.file)).collect();
        let versions = sources.versions_by_id(&ids, cancel).await?;
        let names = self.names(versions.iter(), cancel).await?;
        let versions: HashMap<&str, &Version> =
            versions.iter().map(|one| (one.id.as_str(), one)).collect();
        let mut taken: HashSet<String> = pack
            .files
            .iter()
            .map(|one| one.path.to_lowercase())
            .collect();
        let mut known = HashMap::new();
        for one in &pack.listed {
            let missing = || {
                let project = names.get(&id(one.project));
                let name = project.map_or_else(|| id(one.project), |p| p.title.clone());
                AppError::NotFound(format!("file {} of {name}", one.file))
            };
            let version = versions.get(id(one.file).as_str()).ok_or_else(missing)?;
            let file = version.file().ok_or_else(missing)?;
            let kind = names.get(&version.project).and_then(|p| p.kinds.first());
            let path = match kind.ok_or_else(missing)? {
                // Packs with a mod that loads them in every world.
                ProjectKind::DataPack => super::in_folder(ProjectKind::Mod, None, &file.name)?
                    .replacen("mods", "datapacks", 1),
                kind => super::in_folder(*kind, None, &file.name)?,
            };
            // Without a hash there is no way to know if it is the right file.
            let sha1 = file.sha1.clone().ok_or_else(missing)?;
            known.insert(sha1.clone(), (*version).clone());
            // What comes inside the pack wins.
            if taken.insert(path.to_lowercase()) {
                pack.files.push(PackFile {
                    path,
                    enabled: one.required,
                    optional: false,
                    sha1,
                    size: file.size,
                    origin: Origin::Remote {
                        url: file.url.clone(),
                        sha512: file.sha512.clone(),
                        project: Some(version.project.clone()),
                    },
                });
            }
        }
        pack.files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok((names, known))
    }

    pub(crate) fn packs_folder(&self) -> PathBuf {
        self.dirs.cache().join("packs")
    }

    /// Some old versions of Forge have the version of the game in their name.
    pub(crate) async fn known_version(
        &self,
        kind: Loader,
        game: &str,
        version: &str,
        cancel: &CancellationToken,
    ) -> Result<String, AppError> {
        if !matches!(kind, Loader::Forge | Loader::NeoForge) {
            return Ok(version.into());
        }
        let all = self.catalog(cancel).versions(kind, game).await?;
        let plain = version
            .strip_prefix(game)
            .and_then(|rest| rest.strip_prefix('-'))
            .unwrap_or(version);
        let long = format!("{plain}-{game}");
        let known = all
            .into_iter()
            .find(|one| one.version == plain || one.version == long);
        known
            .map(|one| one.version)
            .ok_or_else(|| AppError::NotFound(format!("{kind} {version} for {game}")))
    }

    async fn difference(
        &self,
        instance: &Instance,
        opened: &Opened,
        off: &HashSet<String>,
        entries: &[(Entry, bool)],
        before: Option<&PackState>,
    ) -> Result<Difference, AppError> {
        let game = self.dirs.instance(&instance.id)?;
        let mut paths: HashSet<String> = opened.pack.files.iter().map(|f| f.path.clone()).collect();
        paths.extend(before.iter().flat_map(|state| state.files.keys().cloned()));
        let (disk, worlds) = blocking(move || {
            let saves = std::fs::read_dir(game.join("saves"));
            let worlds: HashSet<String> = saves
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect();
            Ok((look(&game, paths)?, worlds))
        })
        .await?;
        let files = &opened.pack.files;
        Ok(compare(files, before, &disk, entries, &worlds, off))
    }

    async fn describe_pack(
        &self,
        opened: &Opened,
        instance: Option<&Instance>,
        cancel: &CancellationToken,
    ) -> Result<PackPlan, AppError> {
        let files = &opened.pack.files;
        let (difference, entries) = if let Some(instance) = instance {
            // To know which mods of the user are also in the pack.
            if let Err(error) = self.identify_content(&instance.id).await {
                tracing::warn!(%error, "the content was not identified");
            }
            let entries = self.entries(instance).await?;
            let before = self.store.pack(&instance.id)?;
            let off = HashSet::new();
            let found = self.difference(instance, opened, &off, &entries, before.as_ref());
            (found.await?, entries)
        } else {
            let (nothing, off) = (HashMap::new(), HashSet::new());
            let found = compare(files, None, &nothing, &[], &HashSet::new(), &off);
            (found, Vec::new())
        };
        let (names, versions) = self.pack_names(opened, &difference, cancel).await;
        let present: HashMap<&str, &Entry> = entries
            .iter()
            .map(|(entry, _)| (entry.path.as_str(), entry))
            .collect();
        let (mut items, mut others, mut download) = (Vec::new(), 0, 0);
        for one in &difference.arriving {
            let file = &files[one.file];
            let inside = matches!(file.origin, Origin::Inside(_));
            if !inside {
                download += file.size;
            }
            let Some(kind) = kind_of(&file.path) else {
                others += 1;
                continue;
            };
            let version = versions.get(&file.sha1).filter(|_| !inside);
            let project = version.and_then(|version| names.get(&version.project));
            let old = one
                .replaces
                .iter()
                .find_map(|path| present.get(path.as_str()));
            items.push(PackItem {
                path: file.path.clone(),
                title: project.map_or_else(|| file_name(&file.path), |p| p.title.clone()),
                icon_url: project.and_then(|p| p.icon_url.clone()),
                kind,
                action: if old.is_some() {
                    PackAction::Update
                } else {
                    PackAction::Add
                },
                from: old.and_then(|entry| entry.number()),
                to: version.map(|version| version.number.clone()),
                // Whoever has it already chose.
                optional: file.optional && one.replaces.is_empty(),
                inside,
                manual: match file.origin {
                    Origin::Remote { url: None, .. } => version.map(|version| version.id.clone()),
                    _ => None,
                },
            });
        }
        for path in &difference.leaving {
            let Some(kind) = kind_of(path) else {
                others += 1;
                continue;
            };
            let entry = present.get(path.as_str());
            items.push(PackItem {
                path: path.clone(),
                title: entry.map_or_else(|| file_name(path), |entry| entry.title()),
                icon_url: entry.and_then(|e| e.link.as_ref()?.icon_url.clone()),
                kind,
                action: PackAction::Remove,
                from: entry.and_then(|entry| entry.number()),
                to: None,
                optional: false,
                inside: false,
                manual: None,
            });
        }
        items.sort_by_key(|item| item.title.to_lowercase());
        Ok(PackPlan {
            id: opened.id.clone(),
            link: opened.link.clone(),
            summary: opened.pack.summary.clone(),
            game: opened.pack.game.clone(),
            loader: opened.loader.clone(),
            items,
            others,
            kept: difference.kept,
            download,
        })
    }

    /// Names of what arrives. Without them the names of the files are shown.
    async fn pack_names(
        &self,
        opened: &Opened,
        difference: &Difference,
        cancel: &CancellationToken,
    ) -> (HashMap<String, Project>, HashMap<String, Version>) {
        if let Some(known) = &opened.known {
            return known.clone();
        }
        // By their hash: some old addresses have a number instead of an identifier.
        let files: Vec<LocalFile> = difference
            .arriving
            .iter()
            .map(|one| &opened.pack.files[one.file])
            .filter(|file| matches!(file.origin, Origin::Remote { .. }))
            .map(|file| LocalFile {
                sha1: file.sha1.clone(),
                ..LocalFile::default()
            })
            .collect();
        let found = async {
            let versions = self.modrinth.identify(&files, cancel).await?;
            let names = self.names(versions.values(), cancel).await?;
            Ok::<_, AppError>((names, versions))
        };
        found.await.unwrap_or_else(|error| {
            tracing::warn!(%error, "the names of the pack are not known");
            Default::default()
        })
    }

    /// Takes the pack that was shown, so closing or opening another one does not affect it.
    fn accepted(&self, plan: &str, off: Vec<String>) -> Result<PackWork, AppError> {
        let opened = lock(&self.opened)
            .take_if(|opened| opened.id == plan)
            .ok_or_else(|| AppError::NotFound("modpack".into()))?;
        Ok(PackWork {
            opened,
            off: off.into_iter().collect(),
        })
    }

    /// Creates an instance with a pack that was shown, without the optional files `off`, and
    /// starts to download its game. Nothing stays if it fails.
    ///
    /// # Errors
    /// Invalid values, network errors, cancellation, or I/O and database errors.
    pub async fn create_pack(
        self: &Arc<Self>,
        plan: &str,
        name: String,
        icon: Option<String>,
        off: Vec<String>,
    ) -> Result<InstanceView, AppError> {
        let pack = self.accepted(plan, off)?;
        let new = NewInstance {
            name,
            icon,
            game: pack.opened.pack.game.clone(),
            loader: pack.opened.loader.clone(),
        };
        let mut work = Work::new(ChangeKind::Pack);
        work.pack = Some(pack);
        let id = self.create_unfinished(new)?.id;
        let result = self.work(&id, work).await;
        self.finish_new(&id, result.map(|_| ())).await
    }

    /// Changes the version of the pack of an instance. It can be undone.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use, network errors, cancellation, or I/O and
    /// database errors. Then nothing changes.
    pub async fn update_pack(
        &self,
        id: &str,
        plan: &str,
        off: Vec<String>,
    ) -> Result<super::ContentList, AppError> {
        let mut work = Work::new(ChangeKind::Pack);
        work.pack = Some(self.accepted(plan, off)?);
        self.work(id, work).await
    }

    /// Everything stays as it is, but the pack no longer decides about it.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use, or database errors.
    pub fn unlink_pack(&self, id: &str) -> Result<InstanceView, AppError> {
        self.store.get(id)?;
        self.reserve(id, None)?;
        {
            let _reserved = crate::Reserved(self, id.into());
            self.store.set_pack(id, None)?;
        }
        self.announce(id)
    }

    /// Newest version of the pack of an instance, if it is newer than the one it has.
    ///
    /// # Errors
    /// Network errors, unknown instance or database errors.
    pub async fn pack_update(&self, id: &str) -> Result<Option<Version>, AppError> {
        let Some(link) = self.store.get(id)?.pack else {
            return Ok(None);
        };
        let Some(project) = link.project else {
            return Ok(None);
        };
        let (sources, never) = (self.sources(), CancellationToken::new());
        let (published, channel) = match (link.published, link.version) {
            (Some(published), _) => (published, link.channel),
            (None, Some(version)) if sources.curseforge.is_some() => {
                let now = sources.versions_by_id(&[version], &never).await?;
                let Some(now) = now.into_iter().next() else {
                    return Ok(None);
                };
                (now.published, now.channel)
            }
            _ => return Ok(None),
        };
        let channels = channel.max(self.store.settings()?.channel).and_better();
        let all = VersionFilter::default();
        let versions = sources.versions(&project, &all, &never).await?;
        Ok(versions
            .into_iter()
            .filter(|one| channels.contains(&one.channel) && one.published > published)
            .max_by(|a, b| a.published.cmp(&b.published)))
    }

    pub(super) async fn apply_pack(
        &self,
        instance: &Instance,
        work: PackWork,
        folder: &str,
        stop: &CancellationToken,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> Result<(), AppError> {
        let PackWork { opened, off } = work;
        let id = &instance.id;
        let roots = Roots::new(&self.dirs, id, folder)?;
        let before = self.store.pack(id)?;
        let entries = self.entries(instance).await?;
        let difference = self
            .difference(instance, &opened, &off, &entries, before.as_ref())
            .await?;
        let pack = &opened.pack;

        let (mut downloads, mut inside) = (Vec::new(), HashSet::new());
        // Each arriving file with the place where it waits.
        let mut places = Vec::new();
        for (index, one) in difference.arriving.iter().enumerate() {
            let file = &pack.files[one.file];
            places.push(match &file.origin {
                Origin::Remote { url, sha512, .. } => {
                    let place = format!("new/{index}");
                    let sha512 = sha512.clone().map(Hash::Sha512);
                    downloads.push(Wanted {
                        url: url.clone(),
                        path: safe_join(&roots.kept, &place)?,
                        size: file.size,
                        hash: sha512.or_else(|| Some(Hash::Sha1(file.sha1.clone()))),
                    });
                    place
                }
                Origin::Inside(name) => {
                    inside.insert(name.clone());
                    format!("in/{name}")
                }
            });
        }
        self.fetch(downloads, stop, progress).await?;
        let (from, to) = (opened.file.clone(), roots.kept.join("in"));
        blocking(move || extract_zip(&from, &to, Limits::default(), |name| inside.contains(name)))
            .await?;

        // Mods of the user that the loader would refuse to load together with the ones of the pack.
        let mods: Vec<(PathBuf, String)> = difference
            .arriving
            .iter()
            .zip(&places)
            .filter(|(one, _)| {
                one.enabled && kind_of(&pack.files[one.file].path) == Some(ProjectKind::Mod)
            })
            .map(|(one, place)| {
                let path = safe_join(&roots.kept, place)?;
                Ok((path, pack.files[one.file].path.clone()))
            })
            .collect::<Result<_, AppError>>()?;
        let loader = opened.loader.as_ref().map(|loader| loader.kind.id());
        let ids: HashSet<String> = blocking(move || {
            let infos = mods
                .iter()
                .filter_map(|(path, _)| basalt_content::read_mod(path, loader).ok().flatten());
            Ok(infos
                .map(|info| info.id)
                .filter(|id| !id.is_empty())
                .collect())
        })
        .await?;
        if stop.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let _moving = self.moving.lock().await;
        let change = pack_change(
            instance,
            &opened,
            folder,
            &difference,
            &places,
            &entries,
            before,
            &ids,
            &roots.game,
        )?;
        self.commit(id, roots, change).await
    }
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).into()
}

/// Decides every movement, before touching anything.
#[allow(clippy::too_many_arguments)]
fn pack_change(
    instance: &Instance,
    opened: &Opened,
    folder: &str,
    difference: &Difference,
    places: &[String],
    entries: &[(Entry, bool)],
    before: Option<PackState>,
    ids: &HashSet<String>,
    game: &Path,
) -> Result<Change, AppError> {
    let pack = &opened.pack;
    let mut leaving: Vec<&String> = difference.leaving.iter().collect();
    leaving.extend(difference.arriving.iter().flat_map(|one| &one.replaces));
    leaving.sort();
    leaving.dedup();
    let mut moves = Vec::new();
    for (index, path) in leaving.iter().enumerate() {
        let now = files::locate(game, path)?;
        let (_, name) = now.ok_or_else(|| AppError::NotFound((*path).clone()))?;
        moves.push(Move {
            from: Place::Game(name),
            to: Place::Kept(format!("old/{index}")),
        });
    }
    let gone = |path: &String| leaving.contains(&path);
    for (entry, enabled) in entries {
        let same = entry.mod_id.as_ref().is_some_and(|id| ids.contains(id));
        if *enabled && same && !gone(&entry.path) {
            moves.push(Move {
                from: Place::Game(entry.path.clone()),
                to: Place::Game(files::disabled(&entry.path)),
            });
        }
    }
    for (one, place) in difference.arriving.iter().zip(places) {
        let path = &pack.files[one.file].path;
        moves.push(Move {
            from: Place::Kept(place.clone()),
            to: Place::Game(if one.enabled {
                path.clone()
            } else {
                files::disabled(path)
            }),
        });
    }
    let files = pack.files.iter().map(|file| {
        let packed = Packed {
            sha1: file.sha1.clone(),
            project: project_of(file).cloned(),
        };
        (file.path.clone(), packed)
    });
    let after = PackState {
        link: opened.link.clone(),
        files: files.collect(),
    };
    let same_game = instance.game == pack.game && instance.loader == opened.loader;
    Ok(Change {
        kind: ChangeKind::Pack,
        at: now(),
        titles: vec![format!("{} {}", after.link.title, after.link.number)],
        folder: folder.into(),
        moves,
        before: entries
            .iter()
            .map(|(entry, _)| entry)
            .filter(|entry| gone(&entry.path))
            .cloned()
            .collect(),
        // They are read the next time.
        after: Vec::new(),
        games: (!same_game).then(|| {
            let old = Game {
                version: instance.game.clone(),
                loader: instance.loader.clone(),
            };
            let new = Game {
                version: pack.game.clone(),
                loader: opened.loader.clone(),
            };
            (old, new)
        }),
        packs: Some((before, Some(after))),
    })
}
