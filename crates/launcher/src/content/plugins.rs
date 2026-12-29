//! Plugins of the servers of the user.
//!
//! An instance cannot use them. The user says where each server is, and only its folder of plugins is
//! touched.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use basalt_content::{ProjectKind, Target, Version};
use basalt_core::{error::AppError, paths::safe_join};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{
    ChangeKind, Chosen, ContentChange, ContentList, ContentRequest, Entry, InstallPlan, Update,
    Wanted, files, item,
};
use crate::{Launcher, Reserved, blocking, lock, now};

/// A plugin as it was the last time.
pub(crate) type Known = Entry;

/// Name of a file that is about to leave. A server does not load it.
const LEAVING: &str = ".replaced";
const MAX_NAME: usize = 64;

/// What a server runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Software {
    Paper,
    Purpur,
    Folia,
    Spigot,
    Bukkit,
    Sponge,
    Velocity,
    Waterfall,
    BungeeCord,
}

impl Software {
    const ALL: [Self; 9] = [
        Self::Paper,
        Self::Purpur,
        Self::Folia,
        Self::Spigot,
        Self::Bukkit,
        Self::Sponge,
        Self::Velocity,
        Self::Waterfall,
        Self::BungeeCord,
    ];

    /// Its name in the sources.
    fn id(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Purpur => "purpur",
            Self::Folia => "folia",
            Self::Spigot => "spigot",
            Self::Bukkit => "bukkit",
            Self::Sponge => "sponge",
            Self::Velocity => "velocity",
            Self::Waterfall => "waterfall",
            Self::BungeeCord => "bungeecord",
        }
    }

    /// Players of any version go through it, so its plugins are not for one of them.
    fn is_proxy(self) -> bool {
        matches!(self, Self::Velocity | Self::Waterfall | Self::BungeeCord)
    }
}

/// What the user says about a server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ServerForm {
    pub name: String,
    pub folder: PathBuf,
    /// Where its plugins go.
    pub plugins: PathBuf,
    pub software: Software,
    /// Nothing for a proxy.
    pub game: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PluginServer {
    pub id: String,
    pub name: String,
    pub folder: PathBuf,
    pub plugins: PathBuf,
    pub software: Software,
    pub game: Option<String>,
}

/// What a folder seems to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ServerGuess {
    pub name: String,
    pub plugins: PathBuf,
    pub software: Option<Software>,
    pub game: Option<String>,
}

/// The last change of the plugins of a server.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Last {
    kind: ChangeKind,
    at: u64,
    titles: Vec<String>,
    /// Folder with the files that left, numbered as in `gone`.
    kept: String,
    /// Names in the folder of plugins.
    gone: Vec<String>,
    added: Vec<String>,
}

/// `1.21.4` in `paper-1.21.4-232.jar`.
fn version_in(name: &str) -> Option<String> {
    name.trim_end_matches(".jar")
        .split(['-', '_', ' '])
        .find(|part| {
            part.contains('.')
                && part
                    .split('.')
                    .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .map(Into::into)
}

/// Paper writes the version that it runs: `1.21.4-232-abc (MC: 1.21.4)`.
fn version_of_paper(folder: &Path) -> Option<String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct History {
        current_version: String,
    }
    let text = fs::read(folder.join("version_history.json")).ok()?;
    let history: History = serde_json::from_slice(&text).ok()?;
    let (_, rest) = history.current_version.split_once("(MC: ")?;
    Some(rest.split(')').next()?.trim().into())
}

fn guess(folder: &Path) -> ServerGuess {
    let jars: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .map(|name| name.to_lowercase())
        .filter(|name| Path::new(name).extension().is_some_and(|e| e == "jar"))
        .collect();
    let has = |name: &str| folder.join(name).exists();
    let named = |software: Software| jars.iter().find(|name| name.starts_with(software.id()));
    // The last ones are also in the servers that come from them.
    let software = if has("velocity.toml") {
        Some(Software::Velocity)
    } else if has("waterfall.yml") {
        Some(Software::Waterfall)
    } else if has("config.yml") && has("modules") {
        Some(Software::BungeeCord)
    } else if named(Software::Folia).is_some() {
        Some(Software::Folia)
    } else if has("purpur.yml") {
        Some(Software::Purpur)
    } else if has("config/paper-global.yml") || has("paper.yml") {
        Some(Software::Paper)
    } else if has("config/sponge") {
        Some(Software::Sponge)
    } else if let Some(software) = Software::ALL.into_iter().find(|one| named(*one).is_some()) {
        // Before it runs for the first time there is only a JAR.
        Some(software)
    } else if has("spigot.yml") {
        Some(Software::Spigot)
    } else {
        has("bukkit.yml").then_some(Software::Bukkit)
    };
    let jar = software.and_then(named).or(jars.first());
    let game = version_of_paper(folder).or_else(|| version_in(jar?));
    ServerGuess {
        name: folder
            .file_name()
            .map(|name| name.to_string_lossy().chars().take(MAX_NAME).collect())
            .unwrap_or_default(),
        plugins: folder.join("plugins"),
        software,
        game: game.filter(|_| !software.is_some_and(Software::is_proxy)),
    }
}

impl PluginServer {
    /// Where the folder of plugins is, and its name.
    fn place(&self) -> Result<(PathBuf, String), AppError> {
        let wrong = || AppError::InvalidInput("folder of plugins".into());
        let parent = self.plugins.parent().ok_or_else(wrong)?;
        let name = self.plugins.file_name().and_then(|name| name.to_str());
        Ok((parent.into(), name.ok_or_else(wrong)?.into()))
    }

    fn target(&self, channel: basalt_content::Channel) -> Target {
        Target {
            game: self.game.clone().unwrap_or_default(),
            loader: Some(self.software.id().into()),
            channel,
        }
    }
}

fn in_use(error: AppError, name: &str) -> AppError {
    match error {
        // 32 is what Windows says of a file that a program has open.
        AppError::Io(e)
            if (cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied)
                || e.raw_os_error() == Some(32) =>
        {
            AppError::FileInUse(name.into())
        }
        error => error,
    }
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Changes some files for others, or nothing. What leaves is copied to `kept` first, if it is said.
fn swap(
    plugins: &Path,
    leaving: &[String],
    arriving: &[(PathBuf, String)],
    kept: Option<&Path>,
) -> Result<(), AppError> {
    fs::create_dir_all(plugins)?;
    let mut moves = Vec::new();
    for (index, name) in leaving.iter().enumerate() {
        let from = safe_join(plugins, name)?;
        if let Some(kept) = kept {
            fs::create_dir_all(kept)?;
            fs::copy(&from, kept.join(index.to_string()))?;
        }
        moves.push((from, safe_join(plugins, &format!("{name}{LEAVING}"))?));
    }
    let mut copies = Vec::new();
    for (from, name) in arriving {
        let to = safe_join(plugins, name)?;
        let free = leaving.iter().any(|one| one.eq_ignore_ascii_case(name));
        if !free && exists(&to) {
            return Err(AppError::Conflict(name.clone()));
        }
        // It can be another disk, and a server must never see half a file.
        let copy = tempfile::NamedTempFile::new_in(plugins)?.into_temp_path();
        fs::copy(from, &copy)?;
        moves.push((copy.to_path_buf(), to));
        copies.push(copy);
    }
    files::all_or_none(&moves).map_err(|error| in_use(error, &leaving.join(", ")))?;
    for name in leaving {
        if let Err(error) = fs::remove_file(safe_join(plugins, &format!("{name}{LEAVING}"))?) {
            tracing::warn!(%error, "a replaced plugin was not deleted");
        }
    }
    Ok(())
}

/// Finishes what was interrupted: without its new version, the old one comes back.
fn repair(plugins: &Path) {
    for entry in fs::read_dir(plugins).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(plain) = name.strip_suffix(LEAVING).filter(|n| n.contains(".jar")) else {
            continue;
        };
        let to = plugins.join(plain);
        let done = if exists(&to) {
            fs::remove_file(entry.path())
        } else {
            fs::rename(entry.path(), to)
        };
        if let Err(error) = done {
            tracing::warn!(%error, "an interrupted change of plugins stays");
        }
    }
}

fn jar_name(name: &str) -> Result<(), AppError> {
    let jar = Path::new(name)
        .extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("jar"));
    if !jar || name.contains(['/', '\\']) {
        return Err(AppError::InvalidInput(format!("{name} is not a plugin")));
    }
    Ok(())
}

/// A file that waits to enter in a server.
struct Coming {
    from: PathBuf,
    entry: Entry,
    needed: bool,
}

impl Launcher {
    /// # Errors
    /// Database errors.
    pub fn plugin_servers(&self) -> Result<Vec<PluginServer>, AppError> {
        let mut servers: Vec<PluginServer> = self
            .store
            .plugin_servers::<_, Last>()?
            .into_iter()
            .map(|(server, _)| server)
            .collect();
        servers.sort_by_key(|one: &PluginServer| one.name.to_lowercase());
        Ok(servers)
    }

    fn plugin_server(&self, id: &str) -> Result<(PluginServer, Option<Last>), AppError> {
        self.store
            .plugin_servers()?
            .into_iter()
            .find(|(server, _): &(PluginServer, _)| server.id == id)
            .ok_or_else(|| AppError::NotFound(format!("server {id}")))
    }

    /// Where a server is.
    ///
    /// # Errors
    /// Unknown server.
    pub fn plugin_server_folder(&self, id: &str) -> Result<PathBuf, AppError> {
        Ok(self.plugin_server(id)?.0.folder)
    }

    /// Looks at what a folder seems to have.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if it is not a folder.
    pub async fn guess_server(&self, folder: PathBuf) -> Result<ServerGuess, AppError> {
        blocking(move || {
            if !folder.is_dir() {
                return Err(AppError::NotFound(folder.display().to_string()));
            }
            Ok(guess(&folder))
        })
        .await
    }

    /// Registers a server, or changes one. Nothing of its folder changes.
    ///
    /// # Errors
    /// [`AppError::InvalidInput`] for a folder that is not of a server, such as the one of an
    /// instance; [`AppError::NotFound`]; database errors.
    pub fn save_plugin_server(
        &self,
        id: Option<&str>,
        form: ServerForm,
    ) -> Result<PluginServer, AppError> {
        let wrong = |what: &str| Err(AppError::InvalidInput(what.into()));
        let name = form.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return wrong("name of the server");
        }
        if !form.folder.is_absolute() || !form.plugins.is_absolute() {
            return wrong("folder of the server");
        }
        if !form.folder.is_dir() {
            return Err(AppError::NotFound(form.folder.display().to_string()));
        }
        // The files of the launcher are not a server, and plugins do nothing in an instance.
        let real = |path: &Path| {
            let known = path
                .ancestors()
                .find_map(|one| Some((one, fs::canonicalize(one).ok()?)));
            known.map_or_else(
                || path.to_path_buf(),
                |(one, real)| real.join(path.strip_prefix(one).unwrap_or(Path::new(""))),
            )
        };
        let own = real(self.dirs.root());
        if [&form.folder, &form.plugins]
            .iter()
            .any(|one| real(one).starts_with(&own))
        {
            return wrong("a server cannot be inside the launcher");
        }
        let game = form.game.filter(|_| !form.software.is_proxy());
        if game.is_none() && !form.software.is_proxy() {
            return wrong("version of the server");
        }
        if let Some(id) = id {
            self.plugin_server(id)?;
        }
        let server = PluginServer {
            id: id.map_or_else(|| Uuid::new_v4().to_string(), Into::into),
            name: name.into(),
            folder: form.folder,
            plugins: form.plugins,
            software: form.software,
            game,
        };
        server.place()?;
        self.store.save_plugin_server(&server.id, &server)?;
        lock(&self.plugins).remove(&server.id);
        Ok(server)
    }

    /// Forgets a server. Its folder stays as it is.
    ///
    /// # Errors
    /// [`AppError::Busy`] while its plugins change; I/O or database errors.
    pub fn forget_plugin_server(&self, id: &str) -> Result<(), AppError> {
        self.plugin_server(id)?;
        self.reserve(id, None)?;
        let _reserved = Reserved(self, id.into());
        self.store.remove_plugin_server(id)?;
        lock(&self.plugins).remove(id);
        crate::remove_all(&self.dirs.previous(id)?)
    }

    /// Reads the folder. What did not change is not read again.
    async fn read_plugins(&self, server: &PluginServer) -> Result<Vec<(Entry, bool)>, AppError> {
        let known = lock(&self.plugins).get(&server.id).cloned();
        let (place, folder) = (server.place()?, server.folder.clone());
        let software = server.software.id();
        let entries = blocking(move || {
            if !folder.is_dir() {
                return Err(AppError::NotFound(folder.display().to_string()));
            }
            let (parent, name) = place;
            Ok(files::scan_plugins(
                &parent,
                &name,
                known.unwrap_or_default(),
                software,
            ))
        })
        .await?;
        let plain = entries.iter().map(|(entry, _)| entry.clone()).collect();
        lock(&self.plugins).insert(server.id.clone(), plain);
        Ok(entries)
    }

    /// Plugins of a server. It does not use the network.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if the server or its folder is not there; I/O or database errors.
    pub async fn plugins(&self, id: &str) -> Result<ContentList, AppError> {
        let (server, last) = self.plugin_server(id)?;
        // While something changes, its files are not where they will be.
        if self.reserve(id, None).is_ok() {
            let _reserved = Reserved(self, id.into());
            let folder = server.plugins.clone();
            blocking(move || {
                repair(&folder);
                Ok(())
            })
            .await?;
        }
        let entries = self.read_plugins(&server).await?;
        Ok(ContentList {
            unknown: entries
                .iter()
                .any(|(entry, _)| !entry.looked_up && entry.sha1.is_some()),
            items: entries.into_iter().map(|one| item(one, None)).collect(),
            last: last.map(|last| ContentChange {
                kind: last.kind,
                at: last.at,
                titles: last.titles,
            }),
        })
    }

    /// Finds out which projects the plugins of a server are.
    ///
    /// # Errors
    /// Network errors, or as [`Self::plugins`].
    pub async fn identify_plugins(&self, id: &str) -> Result<ContentList, AppError> {
        let (server, _) = self.plugin_server(id)?;
        self.known_plugins(&server).await?;
        self.plugins(id).await
    }

    /// Plugins of a server, after asking the sources about the new ones.
    async fn known_plugins(&self, server: &PluginServer) -> Result<Vec<(Entry, bool)>, AppError> {
        let mut entries = self.read_plugins(server).await?;
        let mut unknown: Vec<Entry> = entries
            .iter()
            .map(|(entry, _)| entry.clone())
            .filter(|entry| !entry.looked_up && entry.sha1.is_some())
            .collect();
        if !self.look_up(&server.place()?.0, &mut unknown).await? {
            return Ok(entries);
        }
        let found: HashMap<String, Entry> = unknown
            .into_iter()
            .map(|entry| (entry.path.clone(), entry))
            .collect();
        let mut saved = lock(&self.plugins);
        let saved = saved.entry(server.id.clone()).or_default();
        for entry in entries.iter_mut().map(|(entry, _)| entry).chain(saved) {
            if let Some(new) = found.get(&entry.path).filter(|new| new.sha1 == entry.sha1) {
                *entry = new.clone();
            }
        }
        Ok(entries)
    }

    /// Everything that installing some plugins means for a server.
    ///
    /// # Errors
    /// Something that is not a plugin, network errors, or as [`Self::plugins`].
    pub async fn plan_plugins(
        &self,
        id: &str,
        requests: Vec<ContentRequest>,
    ) -> Result<InstallPlan, AppError> {
        if requests.iter().any(|one| one.kind != ProjectKind::Plugin) {
            return Err(AppError::InvalidInput("only plugins go in a server".into()));
        }
        let (server, _) = self.plugin_server(id)?;
        let entries = self.known_plugins(&server).await?;
        let target = server.target(self.store.settings()?.channel);
        self.resolve_plan(&target, requests, &entries, None).await
    }

    /// Newer versions of the plugins of a server.
    ///
    /// # Errors
    /// Network errors, or as [`Self::plugins`].
    pub async fn plugin_updates(&self, id: &str) -> Result<Vec<Update>, AppError> {
        let (server, _) = self.plugin_server(id)?;
        let entries = self.known_plugins(&server).await?;
        let target = server.target(self.store.settings()?.channel);
        let all: Vec<&Entry> = entries.iter().map(|(entry, _)| entry).collect();
        self.updates_of(&target, &entries, &all).await
    }

    /// Installs exactly these versions, instead of the ones of the same projects.
    ///
    /// # Errors
    /// Network errors, [`AppError::FileInUse`] if the server is running, or
    /// [`AppError::Conflict`]. Then nothing changes.
    pub async fn install_plugins(
        &self,
        id: &str,
        chosen: Vec<Chosen>,
    ) -> Result<ContentList, AppError> {
        if chosen.iter().any(|one| one.kind != ProjectKind::Plugin) {
            return Err(AppError::InvalidInput("only plugins go in a server".into()));
        }
        let versions = self.chosen(chosen).await?;
        let (server, _) = self.plugin_server(id)?;
        let stop = self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let fresh = tempfile::tempdir_in(self.dirs.root())?.keep();
            let done = async {
                let coming = self.fetch_plugins(&versions, &fresh, &stop).await?;
                self.enter(&server, ChangeKind::Install, coming).await
            }
            .await;
            blocking(move || {
                files::remove_folder(&fresh);
                Ok(())
            })
            .await?;
            done?;
        }
        self.plugins(id).await
    }

    async fn fetch_plugins(
        &self,
        versions: &[(ProjectKind, Version, bool)],
        folder: &Path,
        stop: &CancellationToken,
    ) -> Result<Vec<Coming>, AppError> {
        let names = self.names(versions.iter().map(|(_, v, _)| v), stop).await?;
        let (mut coming, mut wanted) = (Vec::new(), Vec::new());
        for (index, (kind, version, needed)) in versions.iter().enumerate() {
            let missing = || AppError::NotFound(format!("file of {}", version.name));
            let file = version.file().ok_or_else(missing)?;
            jar_name(&file.name)?;
            let mut entry = Entry::new(file.name.clone(), *kind, file.size, 0);
            entry.link = Some(self.link(version, names.get(&version.project)));
            entry.looked_up = true;
            let from = folder.join(index.to_string());
            wanted.push(Wanted {
                url: file.url.clone(),
                path: from.clone(),
                size: file.size,
                hash: file.hash(),
            });
            coming.push(Coming {
                from,
                entry,
                needed: *needed,
            });
        }
        self.fetch(wanted, stop, &|_, _| ()).await?;
        Ok(coming)
    }

    /// Copies files of the user into a server. One of a plugin that is already there replaces it.
    ///
    /// # Errors
    /// [`AppError::InvalidInput`] if one is not a JAR, or as [`Self::install_plugins`].
    pub async fn import_plugins(
        &self,
        id: &str,
        files: Vec<PathBuf>,
    ) -> Result<ContentList, AppError> {
        let (server, _) = self.plugin_server(id)?;
        self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let mut coming = Vec::new();
            for from in files {
                let name = from.file_name().and_then(|name| name.to_str());
                let name = name.ok_or_else(|| AppError::InvalidInput("file name".into()))?;
                jar_name(name)?;
                coming.push(Coming {
                    entry: Entry::new(name.into(), ProjectKind::Plugin, 0, 0),
                    from,
                    needed: false,
                });
            }
            self.enter(&server, ChangeKind::Import, coming).await?;
        }
        self.plugins(id).await
    }

    /// Decides what each new file replaces and puts them in their place.
    async fn enter(
        &self,
        server: &PluginServer,
        kind: ChangeKind,
        mut coming: Vec<Coming>,
    ) -> Result<(), AppError> {
        let present = self.known_or_read(server).await?;
        let software = server.software.id();
        coming = blocking(move || {
            for one in &mut coming {
                files::describe(&one.from, &mut one.entry, Some(software))?;
                if one.entry.mod_id.is_none() {
                    let name = one.entry.path.clone();
                    return Err(AppError::InvalidInput(format!("{name} is not a plugin")));
                }
            }
            Ok(coming)
        })
        .await?;
        let project = |entry: &Entry| entry.link.as_ref().map(|link| link.project.clone());
        let mut change = Change::new(kind);
        let mut leaving = HashSet::new();
        for one in &coming {
            let name = &one.entry.path;
            let mut place = (name.clone(), true);
            let mut there = false;
            for (old, enabled) in &present {
                let same_project = project(old).is_some() && project(old) == project(&one.entry);
                let same_id = old.mod_id.is_some() && old.mod_id == one.entry.mod_id;
                if !same_project && !same_id {
                    continue;
                }
                if old.sha1 == one.entry.sha1 && *enabled {
                    there = true;
                    continue;
                }
                // What others need is already there, from another source.
                if !same_project && one.needed && *enabled {
                    there = true;
                    continue;
                }
                if !same_project && kind == ChangeKind::Install && *enabled {
                    return Err(AppError::Conflict(old.file().into()));
                }
                if leaving.insert(old.path.clone()) {
                    change.leave(old, *enabled);
                }
                // One that was disabled stays like that, unless it is asked for again.
                place.1 &= *enabled || one.needed || old.sha1 == one.entry.sha1;
            }
            if there {
                continue;
            }
            if !place.1 {
                place.0 = files::disabled(&place.0);
            }
            change.titles.push(one.entry.saved_title());
            change.arriving.push((one.from.clone(), place.0));
        }
        if kind == ChangeKind::Install && !change.leaving.is_empty() {
            change.kind = ChangeKind::Update;
        }
        self.do_change(server, change).await?;
        // The sources do not need to be asked again about what they just gave.
        let folder = server.place()?.1;
        let news = coming.into_iter().map(|mut one| {
            one.entry.path = format!("{folder}/{}", one.entry.path);
            // Its size and time are read with the folder, and its hash says that it is this one.
            one.entry.size = u64::MAX;
            one.entry
        });
        let mut saved = lock(&self.plugins);
        let saved = saved.entry(server.id.clone()).or_default();
        for new in news {
            saved.retain(|entry| entry.path != new.path);
            saved.push(new);
        }
        Ok(())
    }

    /// Without connection, a file can still be added by its name.
    async fn known_or_read(&self, server: &PluginServer) -> Result<Vec<(Entry, bool)>, AppError> {
        match self.known_plugins(server).await {
            Err(AppError::Network { .. }) => self.read_plugins(server).await,
            other => other,
        }
    }

    async fn do_change(&self, server: &PluginServer, change: Change) -> Result<(), AppError> {
        if change.leaving.is_empty() && change.arriving.is_empty() {
            return Ok(());
        }
        let folder = Uuid::new_v4().to_string();
        let previous = self.dirs.previous(&server.id)?;
        let kept = safe_join(&previous, &folder)?;
        let last = Last {
            kind: change.kind,
            at: now(),
            titles: change.titles,
            kept: folder.clone(),
            gone: change.leaving,
            added: change
                .arriving
                .iter()
                .map(|(_, name)| name.clone())
                .collect(),
        };
        let before = self.plugin_server(&server.id)?.1;
        // It is written down first: what can be undone must never point to files that left.
        self.store.set_plugin_change(&server.id, Some(&last))?;
        let (plugins, gone, place) = (server.plugins.clone(), last.gone, kept.clone());
        let done = blocking(move || swap(&plugins, &gone, &change.arriving, Some(&place))).await;
        let old = if done.is_ok() {
            Some(folder)
        } else {
            // Nothing changed, so what could be undone still can.
            self.store.set_plugin_change(&server.id, before.as_ref())?;
            before.map(|last| last.kept)
        };
        // Only the last change can be undone.
        blocking(move || {
            for entry in fs::read_dir(&previous).into_iter().flatten().flatten() {
                if old.as_ref().is_none_or(|old| entry.file_name() != **old) {
                    files::remove_folder(&entry.path());
                }
            }
            Ok(())
        })
        .await?;
        done
    }

    /// Removes plugins, but not what they saved. It can be undone.
    ///
    /// # Errors
    /// As [`Self::install_plugins`].
    pub async fn remove_plugins(
        &self,
        id: &str,
        paths: &[String],
    ) -> Result<ContentList, AppError> {
        let (server, _) = self.plugin_server(id)?;
        self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let present = self.read_plugins(&server).await?;
            let mut change = Change::new(ChangeKind::Remove);
            for path in paths {
                let found = present.iter().find(|(entry, _)| entry.path == *path);
                let (entry, enabled) = found.ok_or_else(|| AppError::NotFound(path.clone()))?;
                change.titles.push(entry.saved_title());
                change.leave(entry, *enabled);
            }
            self.do_change(&server, change).await?;
        }
        self.plugins(id).await
    }

    /// Enables or disables plugins. The server reads it when it starts.
    ///
    /// # Errors
    /// As [`Self::install_plugins`].
    pub async fn enable_plugins(
        &self,
        id: &str,
        paths: &[String],
        enabled: bool,
    ) -> Result<ContentList, AppError> {
        let (server, _) = self.plugin_server(id)?;
        self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let ((parent, _), paths) = (server.place()?, paths.to_vec());
            blocking(move || {
                let mut moves = Vec::new();
                for path in &paths {
                    let found = files::locate(&parent, path)?;
                    let (from, name) = found.ok_or_else(|| AppError::NotFound(path.clone()))?;
                    let plain = name.strip_suffix(".disabled").unwrap_or(&name);
                    let wanted = if enabled {
                        plain.into()
                    } else {
                        files::disabled(plain)
                    };
                    if wanted != name {
                        moves.push((from, safe_join(&parent, &wanted)?));
                    }
                }
                files::all_or_none(&moves).map_err(|error| in_use(error, &paths.join(", ")))
            })
            .await?;
        }
        self.plugins(id).await
    }

    /// Takes back the last change of the plugins of a server.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if there is none, or as [`Self::install_plugins`].
    pub async fn undo_plugins(&self, id: &str) -> Result<ContentList, AppError> {
        let (server, last) = self.plugin_server(id)?;
        let last = last.ok_or_else(|| AppError::NotFound("change".into()))?;
        self.reserve(id, None)?;
        {
            let _reserved = Reserved(self, id.into());
            let kept = safe_join(&self.dirs.previous(id)?, &last.kept)?;
            let plugins = server.plugins.clone();
            blocking(move || {
                let mut leaving = Vec::new();
                for name in &last.added {
                    // The user may have enabled, disabled or deleted it since.
                    let plain = name.strip_suffix(".disabled").unwrap_or(name);
                    if let Some((_, now)) = files::locate(&plugins, plain)? {
                        leaving.push(now);
                    }
                }
                let back: Vec<_> = last
                    .gone
                    .iter()
                    .enumerate()
                    .map(|(index, name)| (kept.join(index.to_string()), name.clone()))
                    .collect();
                swap(&plugins, &leaving, &back, None)?;
                files::remove_folder(&kept);
                Ok(())
            })
            .await?;
            self.store.set_plugin_change(id, None::<&Last>)?;
        }
        self.plugins(id).await
    }
}

/// What is going to change in the folder of plugins.
struct Change {
    kind: ChangeKind,
    titles: Vec<String>,
    /// Names of files.
    leaving: Vec<String>,
    arriving: Vec<(PathBuf, String)>,
}

impl Change {
    fn new(kind: ChangeKind) -> Self {
        Self {
            kind,
            titles: Vec::new(),
            leaving: Vec::new(),
            arriving: Vec::new(),
        }
    }

    fn leave(&mut self, entry: &Entry, enabled: bool) {
        let name = entry.file();
        // The same file twice, on and off, already has its whole name.
        self.leaving.push(if enabled || files::is_disabled(name) {
            name.into()
        } else {
            files::disabled(name)
        });
    }
}
