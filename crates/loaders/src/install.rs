//! Installs a loader on top of a version of the game.

use std::{
    fs,
    path::{Path, PathBuf},
};

use basalt_core::{
    error::AppError,
    paths::{DataDirs, safe_join},
};
use basalt_minecraft::install::{Installed, Installer};
use basalt_net::{Hash, Verify};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Loader,
    catalog::{forge_problem, meta, url},
    profile::normalize,
};

/// Installs game and loader together. Running it again only checks the files.
pub struct LoaderInstaller<'a> {
    pub game: &'a Installer<'a>,
}

/// File made on this computer. It cannot be downloaded again, only generated.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Generated {
    /// Relative to the libraries folder.
    pub path: String,
    pub sha1: String,
    pub size: u64,
}

/// Files that the installer of `id` made or brought. None if it has no loader.
///
/// # Errors
/// A list that cannot be read: those files cannot be downloaded again.
pub fn generated_files(dirs: &DataDirs, id: &str) -> Result<Vec<PathBuf>, AppError> {
    let path = safe_join(&dirs.versions(), &format!("{id}/generated.json"))?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let list: Vec<Generated> = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::InvalidData(format!("{}: {e}", path.display())))?;
    let libraries = dirs.libraries();
    list.iter()
        .map(|one| safe_join(&libraries, &one.path))
        .collect()
}

impl LoaderInstaller<'_> {
    /// Installs `version` of `loader` for `game`. `java` overrides the runtime.
    ///
    /// # Errors
    /// Unknown versions, network, disk or verification errors, a failed installation step, or
    /// cancellation.
    pub async fn install(
        &self,
        loader: Loader,
        game: &str,
        version: &str,
        java: Option<&Path>,
    ) -> Result<Installed, AppError> {
        let number = version.split('-').next().unwrap_or(version);
        if loader == Loader::Forge && forge_problem(number).is_some() {
            return Err(AppError::InvalidInput(format!(
                "Forge {version} has no installer this launcher can use"
            )));
        }
        let id = format!("{loader}-{game}-{version}");
        let folder = safe_join(&self.game.dirs.versions(), &id)?;
        let mut before = basalt_net::Summary::default();
        if !self.is_ready(&folder, &id)? {
            match loader {
                Loader::Fabric | Loader::Quilt => {
                    let url = url(meta(loader), &["loader", game, version, "profile", "json"])?;
                    let profile: Value = self.game.net.get_json(&url, self.game.cancel).await?;
                    self.save(profile, &folder, &id, game, &[]).await?;
                }
                Loader::Forge | Loader::NeoForge => {
                    before = self
                        .install_forge(loader, game, version, java, &folder, &id)
                        .await?;
                }
            }
        }
        let mut installed = self.game.install(&id, java).await?;
        installed.summary.add(before);
        Ok(installed)
    }

    /// The version file is written last, so if it exists the installation finished.
    fn is_ready(&self, folder: &Path, id: &str) -> Result<bool, AppError> {
        let repair = self.game.verify == Verify::Hash;
        if !folder.join(format!("{id}.json")).is_file() {
            return Ok(false);
        }
        let Ok(list) = fs::read(folder.join("generated.json")) else {
            return Ok(false);
        };
        let Ok(files) = serde_json::from_slice::<Vec<Generated>>(&list) else {
            return Ok(false);
        };
        // Nothing generated: downloading the profile again is all a repair can do.
        if files.is_empty() {
            return Ok(!repair);
        }
        for file in files {
            let path = safe_join(&self.game.dirs.libraries(), &file.path)?;
            let good = fs::metadata(&path).is_ok_and(|m| m.len() == file.size)
                && (!repair || Hash::Sha1(file.sha1).verify_file(&path)?);
            if !good {
                tracing::warn!(path = file.path, "generated file missing or damaged");
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(crate) async fn save(
        &self,
        version: Value,
        folder: &Path,
        id: &str,
        game: &str,
        generated: &[Generated],
    ) -> Result<(), AppError> {
        let version = normalize(version, id, game, self.game.net, self.game.cancel).await?;
        fs::create_dir_all(folder)?;
        write(&folder.join("generated.json"), &generated)?;
        write(&folder.join(format!("{id}.json")), &version)
    }
}

fn write(path: &Path, value: &impl Serialize) -> Result<(), AppError> {
    let text = serde_json::to_vec_pretty(value).map_err(|e| AppError::Internal(e.to_string()))?;
    let temp: PathBuf = path.with_extension("part");
    fs::write(&temp, text)?;
    fs::rename(temp, path)?;
    Ok(())
}
