//! Instances of other launchers. They are only read, and what is brought is a copy.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use basalt_core::{
    error::AppError,
    task::{TaskId, TaskReporter},
};
use basalt_loaders::Loader;
use basalt_minecraft::manifest::VersionManifest;
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio_util::sync::CancellationToken;

use crate::{
    Activity, GameOptions, Hooks, InstanceView, Launcher, LoaderVersionId, NewInstance, Reserved,
    blocking, lock, run::Sink,
};

/// Bigger pictures are not icons.
const MAX_ICON: u64 = 2 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum OtherLauncher {
    /// Or MultiMC, which has the same files.
    Prism,
    ModrinthApp,
    CurseForge,
    AtLauncher,
    Official,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OtherInstance {
    /// Identifies it inside its launcher.
    pub id: String,
    pub name: String,
    pub game: String,
    pub loader: Option<LoaderVersionId>,
    /// Picture as a `data:` address, of any size.
    pub icon: Option<String>,
    /// How many mods it has, also those that are disabled.
    pub mods: u32,
    /// Memory, and commands that must be accepted.
    pub options: GameOptions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OtherInstances {
    pub launcher: OtherLauncher,
    pub folder: PathBuf,
    pub items: Vec<OtherInstance>,
}

struct Found {
    shown: OtherInstance,
    game_folder: PathBuf,
}

fn count_mods(game: &Path) -> u32 {
    let files = fs::read_dir(game.join("mods"))
        .into_iter()
        .flatten()
        .flatten();
    let mods = files.filter(|file| {
        let name = file.file_name().to_string_lossy().to_lowercase();
        name.trim_end_matches(".disabled").ends_with(".jar") && file.path().is_file()
    });
    u32::try_from(mods.count()).unwrap_or(u32::MAX)
}

fn invalid(why: impl std::fmt::Display) -> AppError {
    AppError::InvalidData(why.to_string())
}

fn text(path: &Path) -> Result<String, AppError> {
    Ok(String::from_utf8_lossy(&fs::read(path)?)
        .trim_start_matches('\u{feff}')
        .to_owned())
}

fn json<T: DeserializeOwned>(path: &Path) -> Result<T, AppError> {
    serde_json::from_str(&text(path)?).map_err(invalid)
}

fn picture(path: &Path) -> Option<String> {
    let kind = match path.extension()?.to_str()?.to_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "webp" => "webp",
        "gif" => "gif",
        _ => return None,
    };
    let small = fs::metadata(path).ok()?.len() <= MAX_ICON;
    let bytes = small.then(|| fs::read(path).ok()).flatten()?;
    Some(format!(
        "data:image/{kind};base64,{}",
        STANDARD.encode(bytes)
    ))
}

fn loader(name: &str, version: Option<String>) -> Result<Option<LoaderVersionId>, AppError> {
    let name = name.to_lowercase();
    if matches!(name.as_str(), "" | "vanilla") {
        return Ok(None);
    }
    let kind: Loader = name.parse()?;
    let version = version.filter(|version| !version.is_empty());
    let version = version.ok_or_else(|| invalid(format!("version of {name}")))?;
    Ok(Some(LoaderVersionId { kind, version }))
}

fn folders(root: &Path) -> Vec<(String, PathBuf)> {
    let entries = fs::read_dir(root).into_iter().flatten().flatten();
    let mut found: Vec<(String, PathBuf)> = entries
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .collect();
    found.sort_by_key(|(name, _)| name.to_lowercase());
    found
}

/// `key=value` lines. Sections do not matter: these files only have one.
fn ini(text: &str) -> HashMap<&str, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| {
            let value = value.trim();
            let quoted = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            let value = quoted.map_or_else(
                || value.replace("\\\\", "\\"),
                |v| v.replace("\\\"", "\"").replace("\\\\", "\\"),
            );
            (key.trim(), value)
        })
        .collect()
}

#[derive(Deserialize)]
struct MmcPack {
    components: Vec<MmcComponent>,
}
#[derive(Deserialize)]
struct MmcComponent {
    uid: String,
    version: Option<String>,
    #[serde(default)]
    disabled: bool,
}

fn prism(root: &Path, id: &str, folder: &Path) -> Result<Found, AppError> {
    let pack: MmcPack = json(&folder.join("mmc-pack.json"))?;
    let config = text(&folder.join("instance.cfg"))?;
    let config = ini(&config);
    let on = |key: &str| config.get(key).is_some_and(|value| value == "true");
    let value = |key: &str| config.get(key).filter(|v| !v.is_empty()).cloned();
    let version = |uid: &str| {
        let mut all = pack.components.iter().filter(|one| !one.disabled);
        all.find(|one| one.uid == uid)?.version.clone()
    };
    let found = [
        (Loader::Fabric, "net.fabricmc.fabric-loader"),
        (Loader::Quilt, "org.quiltmc.quilt-loader"),
        (Loader::Forge, "net.minecraftforge"),
        (Loader::NeoForge, "net.neoforged"),
    ]
    .into_iter()
    .find_map(|(kind, uid)| {
        let version = version(uid)?;
        Some(LoaderVersionId { kind, version })
    });
    let hooks = Hooks {
        before: value("PreLaunchCommand").unwrap_or_default(),
        wrapper: value("WrapperCommand").unwrap_or_default(),
        after: value("PostExitCommand").unwrap_or_default(),
    };
    let icon = value("iconKey").and_then(|key| {
        let icons = fs::read_dir(root.join("icons")).ok()?.flatten();
        let mut paths = icons.map(|entry| entry.path());
        paths.find_map(|path| {
            let same = path.file_stem().is_some_and(|stem| stem == key.as_str());
            same.then(|| picture(&path)).flatten()
        })
    });
    let new = folder.join("minecraft");
    Ok(Found {
        shown: OtherInstance {
            id: id.into(),
            name: value("name").unwrap_or_else(|| id.into()),
            game: version("net.minecraft").ok_or_else(|| invalid("no version of the game"))?,
            loader: found,
            icon,
            mods: 0,
            options: GameOptions {
                memory_mb: value("MaxMemAlloc")
                    .filter(|_| on("OverrideMemory"))
                    .and_then(|text| text.parse().ok()),
                jvm_args: value("JvmArgs").filter(|_| on("OverrideJavaArgs")),
                hooks: Some(hooks).filter(|h| on("OverrideCommands") && *h != Hooks::default()),
                ..GameOptions::default()
            },
        },
        game_folder: if new.is_dir() {
            new
        } else {
            folder.join(".minecraft")
        },
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseInstance {
    name: Option<String>,
    game_version: String,
    base_mod_loader: Option<CurseLoader>,
    profile_image_path: Option<PathBuf>,
    #[serde(default)]
    is_memory_override: bool,
    allocated_memory: Option<u32>,
    java_args_override: Option<String>,
}
#[derive(Deserialize)]
struct CurseLoader {
    name: String,
}

fn curseforge(id: &str, folder: &Path) -> Result<Found, AppError> {
    let read: CurseInstance = json(&folder.join("minecraftinstance.json"))?;
    let game = read.game_version;
    let loader = match read.base_mod_loader {
        Some(one) => {
            let (name, version) = one.name.split_once('-').unwrap_or((&one.name, ""));
            // `fabric-0.16.9-1.21.1` and `neoforge-1.20.1-47.1.106`.
            let version = version.strip_prefix(&format!("{game}-")).unwrap_or(version);
            let version = version.strip_suffix(&format!("-{game}")).unwrap_or(version);
            loader(name, Some(version.into()))?
        }
        None => None,
    };
    Ok(Found {
        shown: OtherInstance {
            id: id.into(),
            name: read.name.unwrap_or_else(|| id.into()),
            game,
            loader,
            icon: read.profile_image_path.as_deref().and_then(picture),
            mods: 0,
            options: GameOptions {
                memory_mb: read.allocated_memory.filter(|_| read.is_memory_override),
                jvm_args: read.java_args_override.filter(|args| !args.is_empty()),
                ..GameOptions::default()
            },
        },
        game_folder: folder.into(),
    })
}

#[derive(Deserialize)]
struct AtInstance {
    id: String,
    launcher: AtDetails,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtDetails {
    name: String,
    loader_version: Option<AtLoader>,
    maximum_memory: Option<u32>,
    java_arguments: Option<String>,
}
#[derive(Deserialize)]
struct AtLoader {
    #[serde(rename = "type")]
    kind: String,
    version: String,
}

fn atlauncher(id: &str, folder: &Path) -> Result<Found, AppError> {
    let read: AtInstance = json(&folder.join("instance.json"))?;
    let details = read.launcher;
    let loader = match details.loader_version {
        Some(one) => loader(&one.kind, Some(one.version))?,
        None => None,
    };
    Ok(Found {
        shown: OtherInstance {
            id: id.into(),
            name: details.name,
            game: read.id,
            loader,
            icon: picture(&folder.join("instance.png")),
            mods: 0,
            options: GameOptions {
                memory_mb: details.maximum_memory,
                jvm_args: details.java_arguments.filter(|args| !args.is_empty()),
                ..GameOptions::default()
            },
        },
        game_folder: folder.into(),
    })
}

/// The database also has the sessions of that launcher, so it is read where it is and never copied.
fn modrinth_app(root: &Path) -> Result<Vec<Found>, AppError> {
    #[allow(clippy::needless_pass_by_value)] // For `map_err`.
    fn failed(error: rusqlite::Error) -> AppError {
        invalid(format!("Modrinth App: {error}"))
    }
    let path = root.join("app.db");
    // Without a log nobody has it open, and then reading must not create one.
    let mode = if root.join("app.db-wal").exists() {
        "mode=ro"
    } else {
        "immutable=1"
    };
    let mut address = reqwest::Url::from_file_path(&path).map_err(|()| invalid("path"))?;
    address.set_query(Some(mode));
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    let db = Connection::open_with_flags(address.as_str(), flags).map_err(failed)?;
    let current = "SELECT i.path, i.name, i.icon_path, s.game_version, s.loader, s.loader_version
         FROM instances i JOIN instance_content_sets s ON s.id = i.applied_content_set_id
         ORDER BY i.name";
    let before = "SELECT path, name, icon_path, game_version, mod_loader, mod_loader_version
         FROM profiles ORDER BY name";
    let mut query = db
        .prepare(current)
        .or_else(|_| db.prepare(before))
        .map_err(failed)?;
    let rows = query
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(failed)?;
    let mut found = Vec::new();
    for row in rows {
        let (path, name, icon, game, kind, version) = row.map_err(failed)?;
        let folder = basalt_core::paths::safe_join(&root.join("profiles"), &path)?;
        if !folder.is_dir() {
            continue;
        }
        let loader = match loader(&kind, version) {
            Ok(loader) => loader,
            Err(error) => {
                tracing::warn!(%error, path, "instance left out");
                continue;
            }
        };
        found.push(Found {
            shown: OtherInstance {
                id: path,
                name,
                game,
                loader,
                // An absolute one replaces the root.
                icon: icon.and_then(|icon| picture(&root.join(icon))),
                mods: 0,
                options: GameOptions::default(),
            },
            game_folder: folder,
        });
    }
    Ok(found)
}

#[derive(Deserialize)]
struct OfficialProfiles {
    profiles: HashMap<String, OfficialProfile>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfficialProfile {
    name: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    last_version_id: String,
    game_dir: Option<PathBuf>,
    java_args: Option<String>,
    icon: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfficialVersion {
    inherits_from: Option<String>,
    #[serde(default)]
    libraries: Vec<OfficialLibrary>,
}
#[derive(Deserialize)]
struct OfficialLibrary {
    name: String,
}

/// What an installed version is, by the libraries that it has.
fn official_version(root: &Path, id: &str) -> Result<(String, Option<LoaderVersionId>), AppError> {
    let folder = basalt_core::paths::safe_join(&root.join("versions"), id)?;
    let Ok(read) = json::<OfficialVersion>(&folder.join(format!("{id}.json"))) else {
        // It was never downloaded, so it can only be one of Mojang.
        return Ok((id.into(), None));
    };
    let Some(game) = read.inherits_from else {
        return Ok((id.into(), None));
    };
    let found = read.libraries.iter().find_map(|library| {
        let mut parts = library.name.splitn(4, ':');
        let (group, name, version) = (parts.next()?, parts.next()?, parts.next()?);
        let kind = match (group, name) {
            ("net.fabricmc", "fabric-loader") => Loader::Fabric,
            ("org.quiltmc", "quilt-loader") => Loader::Quilt,
            ("net.minecraftforge", "forge" | "fmlloader") => Loader::Forge,
            _ => return None,
        };
        let version = version.strip_prefix(&format!("{game}-")).unwrap_or(version);
        Some(LoaderVersionId {
            kind,
            version: version.into(),
        })
    });
    // Its version is only in the name.
    let found = found.or_else(|| {
        Some(LoaderVersionId {
            kind: Loader::NeoForge,
            version: id.strip_prefix("neoforge-")?.into(),
        })
    });
    let found = found.ok_or_else(|| invalid(format!("unknown kind of version {id}")))?;
    Ok((game, Some(found)))
}

fn official(root: &Path, latest: Option<&(String, String)>) -> Result<Vec<Found>, AppError> {
    let names = [
        "launcher_profiles.json",
        "launcher_profiles_microsoft_store.json",
    ];
    let path = names
        .map(|name| root.join(name))
        .into_iter()
        .find(|p| p.is_file());
    let path = path.ok_or_else(|| AppError::NotFound("profiles".into()))?;
    let mut found = Vec::new();
    for (id, one) in json::<OfficialProfiles>(&path)?.profiles {
        let version = match (one.last_version_id.as_str(), latest) {
            ("latest-release", Some((release, _))) => release,
            ("latest-snapshot", Some((_, snapshot))) => snapshot,
            ("latest-release" | "latest-snapshot", None) => continue,
            (version, _) => version,
        };
        let (game, loader) = match official_version(root, version) {
            Ok(found) => found,
            Err(error) => {
                tracing::warn!(%error, id, "profile left out");
                continue;
            }
        };
        let name = one.name.filter(|name| !name.trim().is_empty());
        let usual = match one.kind.as_deref() {
            Some("latest-snapshot") => "Snapshot",
            _ => "Minecraft",
        };
        let icon = one.icon.filter(|icon| icon.starts_with("data:image/"));
        found.push(Found {
            shown: OtherInstance {
                id,
                name: name.unwrap_or_else(|| usual.into()),
                game,
                loader,
                icon: icon.filter(|icon| icon.len() as u64 <= MAX_ICON * 2),
                mods: 0,
                options: GameOptions {
                    jvm_args: one.java_args.filter(|args| !args.is_empty()),
                    ..GameOptions::default()
                },
            },
            game_folder: one.game_dir.unwrap_or_else(|| root.into()),
        });
    }
    found.sort_by_key(|one| one.shown.name.to_lowercase());
    Ok(found)
}

/// Which launcher a folder belongs to, and its root.
fn recognize(folder: &Path) -> Option<(OtherLauncher, PathBuf)> {
    let is = |name: &str| folder.join(name).is_file();
    let parent = |up: usize| folder.ancestors().nth(up).map(Path::to_path_buf);
    let any = |file: &str| {
        folders(folder)
            .iter()
            .any(|(_, one)| one.join(file).is_file())
    };
    if is("app.db") {
        Some((OtherLauncher::ModrinthApp, folder.into()))
    } else if is("prismlauncher.cfg") || is("multimc.cfg") {
        Some((OtherLauncher::Prism, folder.into()))
    } else if is("launcher_profiles.json") || is("launcher_profiles_microsoft_store.json") {
        Some((OtherLauncher::Official, folder.into()))
    } else if is("mmc-pack.json") {
        // One instance, or the folder that has them all.
        Some((OtherLauncher::Prism, parent(2)?))
    } else if any("mmc-pack.json") {
        Some((OtherLauncher::Prism, parent(1)?))
    } else if is("minecraftinstance.json") {
        Some((OtherLauncher::CurseForge, parent(1)?))
    } else if any("minecraftinstance.json") {
        Some((OtherLauncher::CurseForge, folder.into()))
    } else {
        let instances = folder.join("instances");
        let inside = folders(&instances);
        let has = |file: &str| inside.iter().any(|(_, one)| one.join(file).is_file());
        if has("mmc-pack.json") {
            Some((OtherLauncher::Prism, folder.into()))
        } else if has("instance.json") {
            Some((OtherLauncher::AtLauncher, folder.into()))
        } else {
            None
        }
    }
}

fn read(
    launcher: OtherLauncher,
    root: &Path,
    latest: Option<&(String, String)>,
) -> Result<Vec<Found>, AppError> {
    let each = |folder: PathBuf, read: &dyn Fn(&str, &Path) -> Result<Found, AppError>| {
        let mut found = Vec::new();
        for (name, path) in folders(&folder) {
            match read(&name, &path) {
                Ok(one) => found.push(one),
                // Every launcher has other folders there.
                Err(error) => tracing::debug!(%error, name, "it is not an instance"),
            }
        }
        found
    };
    let mut found = match launcher {
        OtherLauncher::ModrinthApp => modrinth_app(root)?,
        OtherLauncher::Official => official(root, latest)?,
        OtherLauncher::CurseForge => each(root.into(), &curseforge),
        OtherLauncher::AtLauncher => each(root.join("instances"), &atlauncher),
        OtherLauncher::Prism => {
            let config = ["prismlauncher.cfg", "multimc.cfg"]
                .iter()
                .find_map(|name| text(&root.join(name)).ok());
            let place = config.and_then(|text| ini(&text).get("InstanceDir").cloned());
            let place = place.filter(|place| !place.is_empty());
            // An absolute one replaces the root.
            let folder = root.join(place.unwrap_or_else(|| "instances".into()));
            each(folder, &|id, path| prism(root, id, path))
        }
    };
    for one in &mut found {
        one.shown.mods = count_mods(&one.game_folder);
    }
    Ok(found)
}

/// Where each launcher keeps its files, if nobody moved them.
fn usual_places() -> Vec<PathBuf> {
    // To look at invented ones during development.
    if cfg!(debug_assertions)
        && let Some(root) = std::env::var_os("BASALT_OTHER_LAUNCHERS")
    {
        return folders(Path::new(&root))
            .into_iter()
            .map(|(_, p)| p)
            .collect();
    }
    let mut places = Vec::new();
    if let Some(data) = dirs::data_dir() {
        for name in ["PrismLauncher", "multimc", "ModrinthApp", "ATLauncher"] {
            places.push(data.join(name));
        }
        places.push(data.join(if cfg!(target_os = "macos") {
            "minecraft"
        } else {
            ".minecraft"
        }));
    }
    if let Some(home) = dirs::home_dir() {
        places.push(home.join(".minecraft"));
        places.push(home.join("curseforge/minecraft/Instances"));
        places.push(home.join("Documents/curseforge/minecraft/Instances"));
    }
    places
}

/// Files of a launcher, not of the game. Some have its accounts.
fn belongs_to_launcher(name: &str) -> bool {
    name.starts_with("launcher_")
        || matches!(
            name,
            ".curseclient"
                | "assets"
                | "bin"
                | "crash-reports"
                | "instance.json"
                | "libraries"
                | "logs"
                | "minecraftinstance.json"
                | "natives"
                | "runtime"
                | "versions"
                | "webcache"
                | "webcache2"
        )
}

/// Files to copy, with their size.
fn list(from: &Path, inner: &Path, all: &mut Vec<(PathBuf, u64)>) -> Result<(), AppError> {
    for entry in fs::read_dir(from.join(inner))? {
        let entry = entry?;
        let name = entry.file_name();
        let root = inner.as_os_str().is_empty();
        if root && name.to_str().is_some_and(belongs_to_launcher) {
            continue;
        }
        let (kind, path) = (entry.file_type()?, inner.join(name));
        if kind.is_dir() {
            list(from, &path, all)?;
        } else if kind.is_file() {
            all.push((path, entry.metadata()?.len()));
        }
    }
    Ok(())
}

impl Launcher {
    async fn latest(&self) -> Option<(String, String)> {
        let never = CancellationToken::new();
        let manifest = VersionManifest::load(&self.net, &self.dirs, &never).await;
        let latest = manifest.ok()?.latest;
        Some((latest.release, latest.snapshot))
    }

    async fn read_other(
        &self,
        folder: PathBuf,
    ) -> Result<(OtherLauncher, PathBuf, Vec<Found>), AppError> {
        let found = blocking(move || Ok(recognize(&folder))).await?;
        let (launcher, root) = found.ok_or_else(|| AppError::NotFound("launcher".into()))?;
        let latest = match launcher {
            OtherLauncher::Official => self.latest().await,
            _ => None,
        };
        blocking(move || {
            let items = read(launcher, &root, latest.as_ref())?;
            Ok((launcher, root, items))
        })
        .await
    }

    /// Launchers of this computer that have instances.
    pub async fn other_launchers(&self) -> Vec<OtherInstances> {
        let mut found = Vec::new();
        for place in usual_places() {
            match self.other_instances(place).await {
                Ok(one) if !one.items.is_empty() => found.push(one),
                Ok(_) | Err(AppError::NotFound(_)) => {}
                Err(error) => tracing::warn!(%error, "a launcher could not be read"),
            }
        }
        found
    }

    /// Instances of the launcher that uses a folder.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if it is not from a known launcher, or I/O errors.
    pub async fn other_instances(&self, folder: PathBuf) -> Result<OtherInstances, AppError> {
        let (launcher, folder, found) = self.read_other(folder).await?;
        Ok(OtherInstances {
            launcher,
            folder,
            items: found.into_iter().map(|one| one.shown).collect(),
        })
    }

    /// Copies an instance of another launcher and starts to download its game. Its commands and
    /// Java arguments are only copied with `commands`, because they can run anything.
    ///
    /// # Errors
    /// Unknown instance, cancellation, network errors for the version of the loader, or I/O and
    /// database errors. Then nothing stays.
    pub async fn import_instance(
        self: &Arc<Self>,
        folder: PathBuf,
        id: &str,
        icon: Option<String>,
        commands: bool,
    ) -> Result<InstanceView, AppError> {
        let (_, _, found) = self.read_other(folder).await?;
        let found = found.into_iter().find(|one| one.shown.id == id);
        let found = found.ok_or_else(|| AppError::NotFound(id.into()))?;
        let mut shown = found.shown;
        if let Some(loader) = &mut shown.loader {
            let never = CancellationToken::new();
            let version = &loader.version;
            let known = self.known_version(loader.kind, &shown.game, version, &never);
            loader.version = known.await?;
        }
        let name: String = shown
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        let new = self
            .create_unfinished(NewInstance {
                name,
                icon,
                game: shown.game,
                loader: shown.loader,
            })?
            .id;
        let mut options = shown.options;
        if !commands {
            options.hooks = None;
            options.jvm_args = None;
        }
        let result = self.bring(&new, found.game_folder, options).await;
        self.finish_new(&new, result).await
    }

    async fn bring(&self, id: &str, from: PathBuf, options: GameOptions) -> Result<(), AppError> {
        let mut instance = self.store.get(id)?;
        if options.check().is_ok() {
            instance.options = options;
            self.store.edit(&instance)?;
        }
        let task = TaskId::new();
        let stop = self.reserve(id, Some(Activity::Installing { task }))?;
        let _reserved = Reserved(self, id.into());
        self.announce(id)?;
        let to = self.dirs.instance(id)?;
        let sink = Sink(&*self.events);
        let reporter = Mutex::new(TaskReporter::resume(task, &sink));
        let source = from.clone();
        let result = async {
            let files = blocking(move || {
                let mut files = Vec::new();
                if source.is_dir() {
                    list(&source, Path::new(""), &mut files)?;
                }
                Ok(files)
            })
            .await?;
            let total = files.iter().map(|(_, size)| size).sum();
            let mut done = 0;
            // In groups, to tell the progress and stop in the middle.
            for group in files.chunks(64) {
                if stop.is_cancelled() {
                    return Err(AppError::Cancelled);
                }
                let (from, to) = (from.clone(), to.clone());
                let paths: Vec<PathBuf> = group.iter().map(|(path, _)| path.clone()).collect();
                blocking(move || {
                    for path in paths {
                        let target = to.join(&path);
                        if let Some(folder) = target.parent() {
                            fs::create_dir_all(folder)?;
                        }
                        fs::copy(from.join(&path), target)?;
                    }
                    Ok(())
                })
                .await?;
                done += group.iter().map(|(_, size)| size).sum::<u64>();
                lock(&reporter).progress(done, Some(total));
            }
            Ok(())
        }
        .await;
        let reporter = reporter
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reporter.end(result.as_ref().map(|_| ()).map_err(|_| AppError::Cancelled));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn see(folder: &Path) -> (OtherLauncher, Vec<Found>) {
        let (launcher, root) = recognize(folder).unwrap();
        let latest = ("26.4.1".to_owned(), "26.5-snapshot-1".to_owned());
        (launcher, read(launcher, &root, Some(&latest)).unwrap())
    }

    fn with(kind: Loader, version: &str) -> Option<LoaderVersionId> {
        Some(LoaderVersionId {
            kind,
            version: version.into(),
        })
    }

    #[test]
    fn reads_prism() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(root, "prismlauncher.cfg", "[General]\nInstanceDir=mine\n");
        put(root, "icons/cat.png", "png");
        put(
            root,
            "mine/a/instance.cfg",
            "[General]\nname=Bosque ñ\niconKey=cat\nOverrideMemory=true\nMaxMemAlloc=6144\n\
             OverrideCommands=true\nPreLaunchCommand=\"cmd \\\"a b\\\"\"\nJvmArgs=-Xss4m\n",
        );
        put(
            root,
            "mine/a/mmc-pack.json",
            r#"{"formatVersion":1,"components":[{"uid":"org.lwjgl3","version":"3"},
            {"uid":"net.minecraft","version":"1.20.1"},
            {"uid":"net.minecraftforge","version":"47.2.0"}]}"#,
        );
        put(root, "mine/a/.minecraft/options.txt", "");
        for name in ["a.jar", "b.JAR.disabled", "notes.txt", "folder.jar/x"] {
            put(root, &format!("mine/a/.minecraft/mods/{name}"), "");
        }
        put(root, "mine/.tmp/x", "");
        let (launcher, found) = see(root);
        assert_eq!((launcher, found.len()), (OtherLauncher::Prism, 1));
        let one = &found[0].shown;
        assert_eq!(
            (one.name.as_str(), one.game.as_str()),
            ("Bosque ñ", "1.20.1")
        );
        assert_eq!(one.loader, with(Loader::Forge, "47.2.0"));
        assert_eq!(one.options.memory_mb, Some(6144));
        assert_eq!(one.options.hooks.as_ref().unwrap().before, "cmd \"a b\"");
        // They are written, but not in use.
        assert_eq!(one.options.jvm_args, None);
        assert_eq!(one.mods, 2);
        assert!(one.icon.is_some());
        assert!(found[0].game_folder.ends_with(".minecraft"));
    }

    #[test]
    fn reads_curseforge_and_atlauncher() {
        let dir = tempfile::tempdir().unwrap();
        for (name, loader) in [
            ("a", r#"{"name":"fabric-0.16.9-1.21.1"}"#),
            ("b", r#"{"name":"neoforge-21.1.72"}"#),
            ("c", "null"),
        ] {
            let text =
                format!(r#"{{"name":"{name}","gameVersion":"1.21.1","baseModLoader":{loader}}}"#);
            put(dir.path(), &format!("{name}/minecraftinstance.json"), &text);
        }
        let (launcher, found) = see(dir.path());
        assert_eq!(launcher, OtherLauncher::CurseForge);
        let loaders: Vec<_> = found.into_iter().map(|one| one.shown.loader).collect();
        assert_eq!(
            loaders,
            [
                with(Loader::Fabric, "0.16.9"),
                with(Loader::NeoForge, "21.1.72"),
                None
            ]
        );

        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "instances/Pack/instance.json",
            r#"{"id":"1.20.1","launcher":{"name":"Pack","maximumMemory":4096,
            "loaderVersion":{"type":"Quilt","version":"0.26.0"}}}"#,
        );
        let (launcher, found) = see(dir.path());
        assert_eq!(launcher, OtherLauncher::AtLauncher);
        assert_eq!(found[0].shown.loader, with(Loader::Quilt, "0.26.0"));
        assert_eq!(found[0].shown.options.memory_mb, Some(4096));
    }

    #[test]
    fn reads_modrinth_app_without_touching_it() {
        for (tables, rows) in [
            (
                "CREATE TABLE profiles (path, name, icon_path, game_version, mod_loader,
                 mod_loader_version);",
                "INSERT INTO profiles VALUES ('A b', 'A', NULL, '1.21.1', 'fabric', '0.16.9'),
                 ('gone', 'B', NULL, '1.21.1', 'vanilla', NULL);",
            ),
            (
                "CREATE TABLE instances (id, path, name, icon_path, applied_content_set_id);
                 CREATE TABLE instance_content_sets (id, game_version, loader, loader_version);",
                "INSERT INTO instances VALUES (1, 'A b', 'A', NULL, 5);
                 INSERT INTO instance_content_sets VALUES (5, '1.21.1', 'fabric', '0.16.9');",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("Modrinth ñ #1");
            fs::create_dir_all(root.join("profiles/A b")).unwrap();
            let db = Connection::open(root.join("app.db")).unwrap();
            db.execute_batch(tables).unwrap();
            db.execute_batch(rows).unwrap();
            drop(db);
            let before = fs::read(root.join("app.db")).unwrap();
            let (launcher, found) = see(&root);
            assert_eq!((launcher, found.len()), (OtherLauncher::ModrinthApp, 1));
            assert_eq!(found[0].shown.loader, with(Loader::Fabric, "0.16.9"));
            assert_eq!(fs::read(root.join("app.db")).unwrap(), before);
            assert_eq!(fs::read_dir(&root).unwrap().count(), 2, "nothing new");
        }
    }

    #[test]
    fn reads_the_official_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(
            root,
            "launcher_profiles.json",
            r#"{"profiles":{
            "1":{"name":"","type":"latest-release","lastVersionId":"latest-release"},
            "2":{"name":"Mods","type":"custom","lastVersionId":"fabric-loader-0.16.9-1.21.1"},
            "3":{"name":"Neo","type":"custom","lastVersionId":"neoforge-21.1.72"},
            "4":{"name":"Odd","type":"custom","lastVersionId":"optifine"}}}"#,
        );
        let version = |id: &str, library: &str| {
            let text =
                format!(r#"{{"inheritsFrom":"1.21.1","libraries":[{{"name":"{library}"}}]}}"#);
            put(root, &format!("versions/{id}/{id}.json"), &text);
        };
        version(
            "fabric-loader-0.16.9-1.21.1",
            "net.fabricmc:fabric-loader:0.16.9",
        );
        version("neoforge-21.1.72", "net.neoforged.fancymodloader:loader:4");
        version("optifine", "optifine:OptiFine:1");
        let (launcher, found) = see(root);
        assert_eq!(launcher, OtherLauncher::Official);
        let seen: Vec<_> = found
            .iter()
            .map(|one| {
                (
                    one.shown.name.as_str(),
                    one.shown.game.as_str(),
                    &one.shown.loader,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("Minecraft", "26.4.1", &None),
                ("Mods", "1.21.1", &with(Loader::Fabric, "0.16.9")),
                ("Neo", "1.21.1", &with(Loader::NeoForge, "21.1.72")),
            ]
        );
    }

    #[test]
    fn accounts_and_shared_files_are_not_copied() {
        let dir = tempfile::tempdir().unwrap();
        for path in [
            "launcher_accounts.json",
            "versions/1/1.jar",
            "logs/latest.log",
            "saves/A/level.dat",
            "config/versions/a.txt",
        ] {
            put(dir.path(), path, "x");
        }
        let mut files = Vec::new();
        list(dir.path(), Path::new(""), &mut files).unwrap();
        let mut names: Vec<_> = files
            .iter()
            .map(|(path, _)| path.to_str().unwrap().replace('\\', "/"))
            .collect();
        names.sort();
        assert_eq!(names, ["config/versions/a.txt", "saves/A/level.dat"]);
    }
}
