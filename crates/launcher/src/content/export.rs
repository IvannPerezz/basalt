//! Turning an instance into a modpack.

use std::{collections::HashMap, fs, path::Path, path::PathBuf};

use basalt_content::{ContentProvider, ProjectKind, Version};
use basalt_core::{error::AppError, paths::safe_join};
use basalt_packs::{Export, RemoteFile};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{Entry, files};
use crate::{Launcher, Reserved, blocking};

/// What a pack usually has. The rest is offered, but not chosen.
const USUAL: &[&str] = &[
    "config",
    "configureddefaults",
    "defaultconfigs",
    "kubejs",
    "mods",
    "resourcepacks",
    "scripts",
    "shaderpacks",
];
/// Only useful, or only true, in this computer.
const PRIVATE: &[&str] = &[
    "crash-reports",
    "logs",
    "natives",
    "usercache.json",
    "usernamecache.json",
];

/// A file or folder at the root of an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ExportEntry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub usual: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ExportChoices {
    pub entries: Vec<ExportEntry>,
    /// Mods and packs that are not in Modrinth. They would be copied into the pack.
    pub copied: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ExportRequest {
    pub name: String,
    pub version: String,
    pub summary: Option<String>,
    /// Names of [`ExportEntry`].
    pub entries: Vec<String>,
}

fn is_private(name: &str) -> bool {
    name.starts_with('.') || PRIVATE.contains(&name)
}

/// Files inside `path`, which can be a file. Links are left out: they could lead anywhere.
fn walk(root: &Path, path: &str, found: &mut Vec<(PathBuf, String)>) -> Result<(), AppError> {
    let full = root.join(path);
    let kind = fs::symlink_metadata(&full)?.file_type();
    if kind.is_file() {
        found.push((full, path.into()));
    } else if kind.is_dir() {
        for entry in fs::read_dir(full)? {
            // Names that other systems cannot have would make the pack unusable.
            if let Ok(name) = entry?.file_name().into_string() {
                walk(root, &format!("{path}/{name}"), found)?;
            }
        }
    }
    Ok(())
}

/// Something that others can download from its source.
fn remote(entry: &Entry, versions: &HashMap<String, Version>) -> Option<RemoteFile> {
    if entry.kind == ProjectKind::DataPack {
        return None;
    }
    let (link, sha1) = (entry.link.as_ref()?, entry.sha1.as_ref()?);
    let file = versions.get(&link.version)?;
    let known = file
        .files
        .iter()
        .find(|file| file.sha1.as_ref() == Some(sha1));
    // The format needs both hashes, and does not allow the servers of CurseForge.
    let (file, sha512) = known.and_then(|file| Some((file, file.sha512.clone()?)))?;
    Some(RemoteFile {
        path: entry.path.clone(),
        url: file.url.clone()?,
        sha1: sha1.clone(),
        sha512,
        size: file.size,
    })
}

impl Launcher {
    async fn known_versions(
        &self,
        entries: &[(Entry, bool)],
    ) -> Result<HashMap<String, Version>, AppError> {
        let links = entries.iter().filter_map(|(entry, _)| entry.link.as_ref());
        let ids: Vec<String> = links.map(|link| link.version.clone()).collect();
        let never = CancellationToken::new();
        let found = self.sources().versions_by_id(&ids, &never).await?;
        Ok(found.into_iter().map(|v| (v.id.clone(), v)).collect())
    }

    /// What can go in a modpack made from an instance.
    ///
    /// # Errors
    /// Network errors, unknown instance, I/O or database errors.
    pub async fn export_choices(&self, id: &str) -> Result<ExportChoices, AppError> {
        let instance = self.store.get(id)?;
        self.identify_content(id).await?;
        let entries = self.entries(&instance).await?;
        let versions = self.known_versions(&entries).await?;
        let copied = entries
            .iter()
            .filter(|(entry, enabled)| *enabled && entry.kind != ProjectKind::DataPack)
            .filter(|(entry, _)| remote(entry, &versions).is_none())
            .map(|(entry, _)| entry.title());
        let game = self.dirs.instance(id)?;
        let found = blocking(move || {
            let mut found = Vec::new();
            for entry in fs::read_dir(game)? {
                let entry = entry?;
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                let kind = entry.file_type()?;
                if is_private(&name) || kind.is_symlink() {
                    continue;
                }
                found.push(ExportEntry {
                    folder: kind.is_dir(),
                    size: if kind.is_dir() {
                        crate::storage::size_of(&entry.path())
                    } else {
                        entry.metadata()?.len()
                    },
                    usual: USUAL.contains(&name.as_str()),
                    name,
                });
            }
            found.sort_by_key(|one| (!one.usual, !one.folder, one.name.to_lowercase()));
            Ok(found)
        });
        Ok(ExportChoices {
            copied: copied.collect(),
            entries: found.await?,
        })
    }

    /// Writes a modpack with some parts of an instance. Disabled content is left out.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use, network errors, or I/O and database errors.
    pub async fn export_pack(
        &self,
        id: &str,
        request: ExportRequest,
        to: PathBuf,
    ) -> Result<(), AppError> {
        let instance = self.store.get(id)?;
        let name = crate::instance::clean_name(&request.name)?;
        let version = crate::instance::clean_name(&request.version)?;
        self.reserve(id, None)?;
        let _reserved = Reserved(self, id.into());
        let entries = self.entries(&instance).await?;
        let versions = self.known_versions(&entries).await?;
        let game = self.dirs.instance(id)?;
        let chosen = request.entries;
        blocking(move || {
            let mut inside = Vec::new();
            for name in &chosen {
                safe_join(&game, name)?;
                if is_private(name) || name.contains(['/', '\\']) {
                    return Err(AppError::UnsafePath(name.clone()));
                }
                walk(&game, name, &mut inside)?;
            }
            let remote: Vec<RemoteFile> = entries
                .iter()
                .filter(|(entry, enabled)| {
                    *enabled && inside.iter().any(|(_, path)| *path == entry.path)
                })
                .filter_map(|(entry, _)| remote(entry, &versions))
                .collect();
            let off: Vec<String> = entries
                .iter()
                .filter(|(_, enabled)| !enabled)
                .map(|(entry, _)| files::disabled(&entry.path))
                .collect();
            inside.retain(|(_, path)| {
                !off.contains(path) && !remote.iter().any(|one| one.path == *path)
            });
            inside.sort_by(|a, b| a.1.cmp(&b.1));
            let export = Export {
                name,
                version,
                summary: request.summary.filter(|text| !text.trim().is_empty()),
                game: instance.game,
                loader: instance.loader.map(|loader| (loader.kind, loader.version)),
                remote,
                inside,
            };
            basalt_packs::write(&export, &to)
        })
        .await
    }
}
