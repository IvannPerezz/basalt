//! Which files of the shared folders a version needs, without asking the network.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use basalt_core::{error::AppError, paths::DataDirs, paths::safe_join};
use serde::de::DeserializeOwned;

use crate::{
    assets::AssetIndex, install::MAX_PARENTS, library, rules::Platform, version::VersionJson,
};

/// Files of a version, if it is installed.
#[derive(Debug, Default)]
pub struct Stored {
    /// Names of its folders in the one of the versions.
    pub versions: Vec<String>,
    pub files: Vec<PathBuf>,
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, AppError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| AppError::InvalidData(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// # Errors
/// Damaged files: then nobody can know what the version needs.
pub fn stored(dirs: &DataDirs, platform: &Platform, id: &str) -> Result<Stored, AppError> {
    let mut stored = Stored::default();
    let mut version: Option<VersionJson> = None;
    let mut next = Some(id.to_owned());
    while let Some(id) = next.take() {
        if stored.versions.len() == MAX_PARENTS {
            return Err(AppError::InvalidData(format!(
                "{id}: too many inherited versions"
            )));
        }
        let path = safe_join(&dirs.versions(), &format!("{id}/{id}.json"))?;
        stored.versions.push(id);
        let Some(one) = read::<VersionJson>(&path)? else {
            break;
        };
        next.clone_from(&one.inherits_from);
        version = Some(match version {
            Some(child) => child.on_top_of(one),
            None => one,
        });
    }
    let Some(version) = version else {
        return Ok(stored);
    };
    stored.versions.extend(version.jar.clone());
    let platform = library::game_platform(&version.libraries, platform);
    let chosen = library::select(&version.libraries, &platform, &dirs.libraries())?;
    stored
        .files
        .extend(chosen.classpath.into_iter().map(|one| one.path));
    stored
        .files
        .extend(chosen.natives.into_iter().map(|one| one.file.path));
    if let Some(reference) = &version.asset_index {
        let assets = dirs.assets();
        let path = safe_join(&assets.join("indexes"), &format!("{}.json", reference.id))?;
        if let Some(index) = read::<AssetIndex>(&path)? {
            let objects = index.downloads(&assets)?;
            stored.files.extend(objects.into_iter().map(|one| one.path));
        }
        stored.files.push(path);
    }
    Ok(stored)
}
