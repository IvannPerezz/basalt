//! Disk use, and what can be removed because it can be downloaded again.

use std::{fs, path::Path};

use basalt_core::error::AppError;
use serde::Serialize;

use crate::{Launcher, blocking, unused};

/// Bytes of each part of the data folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StorageUse {
    pub instances: u64,
    /// Versions, libraries, sounds and textures, shared by every instance.
    pub game_files: u64,
    /// The ones that no instance uses. They are not in `game_files`.
    pub unused: u64,
    pub cache: u64,
    pub java: Vec<JavaRuntime>,
}

/// Java downloaded by the launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct JavaRuntime {
    /// Its folder, relative to the one for Java.
    pub id: String,
    pub size: u64,
}

pub(crate) fn size_of(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => size_of(&entry.path()),
            Ok(meta) if meta.is_file() => meta.len(),
            _ => 0,
        })
        .sum()
}

fn folders(root: &Path, prefix: &str) -> Vec<String> {
    let entries = fs::read_dir(root.join(prefix))
        .into_iter()
        .flatten()
        .flatten();
    let mut names: Vec<String> = entries
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|entry| Some(format!("{prefix}/{}", entry.file_name().to_str()?)))
        .collect();
    names.sort();
    names
}

/// `mojang/<component>/<release>` and `adoptium/<release>`.
fn runtimes(java: &Path) -> Vec<String> {
    let mojang = folders(java, "mojang");
    let mut found: Vec<String> = mojang.iter().flat_map(|c| folders(java, c)).collect();
    found.extend(folders(java, "adoptium"));
    found
}

/// Copies files and folders. Links are left out: they could lead anywhere.
pub(crate) fn copy_folder(from: &Path, to: &Path) -> Result<(), AppError> {
    fs::create_dir_all(to)?;
    if !from.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

impl Launcher {
    /// # Errors
    /// Only if the work cannot run. Folders that cannot be read count as empty.
    pub async fn storage(&self) -> Result<StorageUse, AppError> {
        let (dirs, used) = (self.dirs.clone(), self.used_versions()?);
        blocking(move || {
            let java = dirs.java();
            let unused = unused::find(&dirs, &used).unwrap_or_else(|error| {
                tracing::warn!(%error, "what is not used is unknown");
                Vec::new()
            });
            let unused = unused.iter().map(|(_, size)| size).sum();
            let shared = [dirs.versions(), dirs.libraries(), dirs.assets()];
            Ok(StorageUse {
                instances: size_of(&dirs.root().join("instances"))
                    + size_of(&dirs.root().join("previous")),
                game_files: shared
                    .iter()
                    .map(|dir| size_of(dir))
                    .sum::<u64>()
                    .saturating_sub(unused),
                unused,
                cache: size_of(&dirs.cache()),
                java: runtimes(&java)
                    .into_iter()
                    .map(|id| JavaRuntime {
                        size: size_of(&java.join(&id)),
                        id,
                    })
                    .collect(),
            })
        })
        .await
    }

    /// Removes a Java listed by [`Self::storage`]. It is downloaded again if it is needed.
    ///
    /// # Errors
    /// [`AppError::Busy`] while something is installed or played; unknown folder or I/O errors.
    pub async fn remove_java(&self, id: &str) -> Result<(), AppError> {
        let _paused = self.pause()?;
        let (java, id) = (self.dirs.java(), id.to_owned());
        blocking(move || {
            // Only names from the list: `id` never becomes a path otherwise.
            let known = runtimes(&java).into_iter().find(|name| *name == id);
            let name = known.ok_or_else(|| AppError::NotFound(format!("Java {id}")))?;
            Ok(fs::remove_dir_all(java.join(name))?)
        })
        .await
    }

    /// Removes the stored lists and skins.
    ///
    /// # Errors
    /// [`AppError::Busy`] while something is installed or played; I/O errors.
    pub async fn clear_cache(&self) -> Result<(), AppError> {
        let _paused = self.pause()?;
        let cache = self.dirs.cache();
        blocking(move || match fs::remove_dir_all(cache) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        })
        .await
    }
}
