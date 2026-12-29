//! Content on the disk: finding it, knowing what it is and moving it.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use basalt_content::{ProjectKind, read_mod, read_plugin};
use basalt_core::{
    error::AppError,
    paths::{DataDirs, safe_join},
};
use basalt_net::sha1_file;
use serde::{Deserialize, Serialize};

use super::{Change, ChangeKind, Entry};
use crate::store::Store;

/// The loaders ignore files with this ending.
const DISABLED: &str = ".disabled";

/// Folder of the game for each kind of content. `None` for what an instance cannot use.
pub(super) fn folder(kind: ProjectKind, world: Option<&str>) -> Result<String, AppError> {
    Ok(match kind {
        ProjectKind::Mod => "mods".into(),
        ProjectKind::ResourcePack => "resourcepacks".into(),
        ProjectKind::Shader => "shaderpacks".into(),
        ProjectKind::DataPack => {
            let world = world.ok_or(AppError::NoWorld)?;
            if world.contains(['/', '\\']) {
                return Err(AppError::UnsafePath(world.into()));
            }
            format!("saves/{world}/datapacks")
        }
        ProjectKind::Modpack | ProjectKind::Plugin => {
            return Err(AppError::InvalidInput(format!(
                "{kind:?} cannot be installed in an instance"
            )));
        }
    })
}

/// World of a data pack.
pub(super) fn world_of(path: &str) -> Option<&str> {
    path.strip_prefix("saves/")?.split('/').next()
}

/// Worlds of an instance: the folders that the game would list.
pub(crate) fn worlds(game: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(game.join("saves"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("level.dat").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// A file or folder with content.
struct Found {
    path: String,
    enabled: bool,
    kind: ProjectKind,
    folder: bool,
    size: u64,
    modified: u64,
}

fn list(game: &Path, folder: &str, kind: ProjectKind, found: &mut Vec<Found>) {
    let mut files: Vec<Found> = fs::read_dir(game.join(folder))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let plain = name.strip_suffix(DISABLED).unwrap_or(&name);
            // Follows links: some people share their packs like that.
            let meta = fs::metadata(entry.path()).ok()?;
            let ending = Path::new(plain).extension().and_then(|e| e.to_str());
            let ending = ending.map(str::to_ascii_lowercase);
            let wanted = match kind {
                ProjectKind::Mod | ProjectKind::Plugin => {
                    meta.is_file() && ending.as_deref() == Some("jar")
                }
                ProjectKind::Shader => meta.is_dir() || ending.as_deref() == Some("zip"),
                _ => {
                    ending.as_deref() == Some("zip") && meta.is_file()
                        || entry.path().join("pack.mcmeta").is_file()
                }
            };
            wanted.then(|| Found {
                path: format!("{folder}/{plain}"),
                enabled: plain == name,
                kind,
                folder: meta.is_dir(),
                size: if meta.is_file() { meta.len() } else { 0 },
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs()),
            })
        })
        .collect();
    // The same file twice, on and off: each one needs its own name.
    let on: HashSet<String> = files
        .iter()
        .filter(|f| f.enabled)
        .map(|f| f.path.clone())
        .collect();
    for file in files.iter_mut().filter(|f| !f.enabled) {
        if on.contains(&file.path) {
            file.path.push_str(DISABLED);
        }
    }
    found.extend(files);
}

/// Where something is now, enabled or not.
pub(super) fn locate(game: &Path, path: &str) -> Result<Option<(PathBuf, String)>, AppError> {
    for name in [path.to_owned(), format!("{path}{DISABLED}")] {
        let full = safe_join(game, &name)?;
        if fs::symlink_metadata(&full).is_ok() {
            return Ok(Some((full, name)));
        }
    }
    Ok(None)
}

pub(crate) fn disabled(path: &str) -> String {
    format!("{path}{DISABLED}")
}

pub(super) fn is_disabled(name: &str) -> bool {
    name.ends_with(DISABLED)
}

pub(super) fn describe(
    path: &Path,
    entry: &mut Entry,
    loader: Option<&str>,
) -> Result<(), AppError> {
    entry.sha1 = Some(sha1_file(path)?);
    let read = match entry.kind {
        ProjectKind::Mod => Some(read_mod(path, loader)),
        ProjectKind::Plugin => Some(read_plugin(path, loader)),
        _ => None,
    };
    if let Some(info) = read {
        // A damaged file is shown too, so it can be removed.
        let info = info.ok().flatten().unwrap_or_default();
        entry.name = info.name;
        entry.version = info.version;
        entry.mod_id = Some(info.id).filter(|id| !id.is_empty());
    }
    Ok(())
}

/// Reads the folders of an instance. What did not change since `known` is not read again.
///
/// Returns the content and whether each one is enabled, what must be saved and what is gone.
pub(super) fn scan(game: &Path, known: Vec<Entry>, loader: Option<&str>) -> Result<Scan, AppError> {
    let mut found = Vec::new();
    for kind in [
        ProjectKind::Mod,
        ProjectKind::ResourcePack,
        ProjectKind::Shader,
    ] {
        list(game, &folder(kind, None)?, kind, &mut found);
    }
    for entry in fs::read_dir(game.join("saves"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if let Ok(world) = entry.file_name().into_string() {
            let place = format!("saves/{world}/datapacks");
            list(game, &place, ProjectKind::DataPack, &mut found);
        }
    }
    Ok(compare(game, found, known, loader))
}

/// Reads the plugins of a server, as [`scan`] does with an instance.
pub(super) fn scan_plugins(
    parent: &Path,
    folder: &str,
    known: Vec<Entry>,
    software: &str,
) -> Vec<(Entry, bool)> {
    let mut found = Vec::new();
    list(parent, folder, ProjectKind::Plugin, &mut found);
    compare(parent, found, known, Some(software)).entries
}

fn compare(game: &Path, mut found: Vec<Found>, known: Vec<Entry>, loader: Option<&str>) -> Scan {
    // Only Windows lists folders in order.
    found.sort_by(|a, b| a.path.cmp(&b.path));
    let mut known: HashMap<String, Entry> = known
        .into_iter()
        .map(|entry| (entry.path.clone(), entry))
        .collect();
    let mut scan = Scan::default();
    for file in found {
        let before = known.remove(&file.path);
        if let Some(entry) = &before
            && entry.size == file.size
            && entry.modified == file.modified
        {
            scan.entries.push((entry.clone(), file.enabled));
            continue;
        }
        let mut entry = Entry::new(file.path.clone(), file.kind, file.size, file.modified);
        if !file.folder {
            let name = if file.enabled {
                file.path
            } else {
                disabled(&file.path)
            };
            // It may disappear while it is being read, or be in use.
            if let Err(error) = describe(&game.join(name), &mut entry, loader) {
                tracing::warn!(%error, "content not read");
            }
        }
        if let Some(before) = before
            && before.sha1.is_some()
            && before.sha1 == entry.sha1
        {
            entry.link = before.link;
            entry.looked_up = before.looked_up;
            entry.locked = before.locked;
        }
        scan.changed.push(entry.clone());
        scan.entries.push((entry, file.enabled));
    }
    scan.gone = known.into_keys().collect();
    scan
}

#[derive(Default)]
pub(super) struct Scan {
    pub entries: Vec<(Entry, bool)>,
    pub changed: Vec<Entry>,
    pub gone: Vec<String>,
}

/// What a file that the user brings is.
pub(super) fn recognize(path: &Path) -> Result<ProjectKind, AppError> {
    let unknown = || AppError::InvalidInput("it is not a mod or a pack".into());
    let ending = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if ending.as_deref() == Some("jar") {
        return Ok(ProjectKind::Mod);
    }
    if ending.as_deref() != Some("zip") {
        return Err(unknown());
    }
    let zip = zip::ZipArchive::new(fs::File::open(path)?)
        .map_err(|e| AppError::InvalidData(format!("not a ZIP: {e}")))?;
    let has = |start: &str| {
        zip.file_names()
            .any(|name| name.is_ok_and(|name| name.starts_with(start)))
    };
    if has("shaders/") {
        Ok(ProjectKind::Shader)
    } else if has("pack.mcmeta") && has("assets/") {
        Ok(ProjectKind::ResourcePack)
    } else if has("pack.mcmeta") && has("data/") {
        Ok(ProjectKind::DataPack)
    } else {
        Err(unknown())
    }
}

/// A place that a change knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Place {
    /// Inside the game folder.
    Game(String),
    /// Kept by the launcher, outside the game.
    Kept(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Move {
    pub from: Place,
    pub to: Place,
}

/// Folders where the places of a change are.
pub(super) struct Roots {
    pub game: PathBuf,
    pub kept: PathBuf,
}

impl Roots {
    pub fn new(dirs: &DataDirs, instance: &str, change: &str) -> Result<Self, AppError> {
        Ok(Self {
            game: dirs.instance(instance)?,
            kept: safe_join(&dirs.previous(instance)?, change)?,
        })
    }

    fn path(&self, place: &Place) -> Result<PathBuf, AppError> {
        match place {
            Place::Game(path) => safe_join(&self.game, path),
            Place::Kept(path) => safe_join(&self.kept, path),
        }
    }

    /// Where a file is, also if the user enabled or disabled it since.
    fn find(&self, place: &Place) -> Result<Option<PathBuf>, AppError> {
        let path = self.path(place)?;
        if fs::symlink_metadata(&path).is_ok() {
            return Ok(Some(path));
        }
        let Place::Game(name) = place else {
            return Ok(None);
        };
        let plain = name.strip_suffix(DISABLED).unwrap_or(name);
        Ok(locate(&self.game, plain)?.map(|(path, _)| path))
    }
}

/// Antivirus software can briefly keep new files open on Windows.
fn rename(from: &Path, to: &Path) -> Result<(), AppError> {
    if fs::symlink_metadata(to).is_ok() {
        let name = to.file_name().unwrap_or_default().to_string_lossy();
        return Err(AppError::Conflict(name.into_owned()));
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < 6 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(40 * tries));
            }
            result => return Ok(result?),
        }
    }
}

/// Moves every file or none.
pub(super) fn all_or_none(moves: &[(PathBuf, PathBuf)]) -> Result<(), AppError> {
    for (index, (from, to)) in moves.iter().enumerate() {
        if let Err(error) = rename(from, to) {
            for (from, to) in moves[..index].iter().rev() {
                if let Err(error) = rename(to, from) {
                    tracing::error!(%error, "a file did not return to its place");
                }
            }
            return Err(error);
        }
    }
    Ok(())
}

pub(super) fn forward(roots: &Roots, moves: &[Move]) -> Result<(), AppError> {
    let moves: Vec<_> = moves
        .iter()
        .map(|one| Ok((roots.path(&one.from)?, roots.path(&one.to)?)))
        .collect::<Result<_, AppError>>()?;
    all_or_none(&moves)
}

/// Puts everything back. Files that are no longer there are left out: the user deleted them, or the
/// change was interrupted before moving them.
///
/// With `aside`, settings that the game wrote again meanwhile get another name instead of being in
/// the way.
pub(super) fn backward(roots: &Roots, moves: &[Move], aside: bool) -> Result<(), AppError> {
    let mut back = Vec::new();
    for one in moves.iter().rev() {
        // When it was never moved, it is still at the beginning.
        if let Place::Kept(_) = one.from
            && roots.find(&one.from)?.is_some()
        {
            continue;
        }
        if let Some(now) = roots.find(&one.to)? {
            let to = roots.path(&one.from)?;
            if now != to {
                back.push((now, to));
            }
        }
    }
    if aside {
        let leaving: HashSet<PathBuf> = back.iter().map(|(from, _)| from.clone()).collect();
        let blocked: Vec<_> = back
            .iter()
            .map(|(_, to)| to)
            .filter(|to| to.is_file() && !leaving.contains(*to))
            .filter(|to| !to.extension().is_some_and(|e| e == "jar" || e == "zip"))
            .map(|to| (to.clone(), free_name(to)))
            .collect();
        back.splice(0..0, blocked);
    }
    all_or_none(&back)
}

fn free_name(path: &Path) -> PathBuf {
    let mut number = 1;
    loop {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{number}.bak"));
        let name = PathBuf::from(name);
        if fs::symlink_metadata(&name).is_err() {
            return name;
        }
        number += 1;
    }
}

/// Deletes a folder. A download that was cancelled may still be closing its file, so it insists.
pub(super) fn remove_folder(path: &Path) {
    for left in (0..5).rev() {
        match fs::remove_dir_all(path) {
            Ok(()) => return,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) if left == 0 => tracing::warn!(%error, "previous files not deleted"),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(40)),
        }
    }
}

/// Takes back the changes that something interrupted, such as a power cut.
pub(crate) fn recover(store: &Store, dirs: &DataDirs) -> Result<(), AppError> {
    for (instance, number, change) in store.unfinished()? {
        let Change {
            folder,
            moves,
            kind,
            ..
        } = &change;
        let roots = Roots::new(dirs, &instance, folder)?;
        match backward(&roots, moves, *kind == ChangeKind::Pack) {
            Ok(()) => {
                store.drop_change(&instance, number, &change)?;
                remove_folder(&roots.kept);
            }
            // The launcher must open anyway. It tries again the next time.
            Err(error) => tracing::error!(%error, instance, "a change could not be taken back"),
        }
    }
    Ok(())
}
