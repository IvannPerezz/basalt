//! Files that their authors only let people download from the page of the project.
//!
//! The launcher never looks for another way to get them. It opens that page, waits for the file to
//! appear in the downloads folder, checks its hash and keeps a copy until it is installed.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use basalt_content::{ContentProvider, LinkKind};
use basalt_core::{error::AppError, paths::safe_join};
use basalt_net::{Hash, sha1_file};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::{Launcher, blocking, lock};

/// A file that the user has to download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ManualFile {
    /// Version that it belongs to.
    pub version: String,
    pub title: String,
    pub file: String,
    pub size: u64,
    /// Where to download it.
    pub page: Option<String>,
    /// It was found and it is the right one.
    pub ready: bool,
}

/// The list being shown, and what was already looked at.
#[derive(Default)]
pub(crate) struct Waiting {
    files: Vec<(ManualFile, String)>,
    /// Path, size and time of the files that were not the right ones.
    seen: HashSet<(PathBuf, u64, Option<std::time::SystemTime>)>,
}

/// Where a file waits, by its SHA-1.
pub(crate) fn place(folder: &Path, sha1: &str) -> Result<PathBuf, AppError> {
    safe_join(folder, &sha1.to_lowercase())
}

/// Copies a file if it is the expected one.
fn take(from: &Path, folder: &Path, sha1: &str) -> Result<bool, AppError> {
    fs::create_dir_all(folder)?;
    // The copy is what gets checked, so nobody can change it in between.
    let copy = tempfile::NamedTempFile::new_in(folder)?;
    fs::copy(from, copy.path())?;
    if !sha1_file(copy.path())?.eq_ignore_ascii_case(sha1) {
        return Ok(false);
    }
    copy.persist(place(folder, sha1)?)
        .map_err(|error| AppError::from(error.error))?;
    Ok(true)
}

impl Launcher {
    pub(crate) fn manual_folder(&self) -> PathBuf {
        self.dirs.cache().join("manual")
    }

    /// Starts to wait for the files of some versions, instead of the previous ones.
    ///
    /// # Errors
    /// Network errors, or [`AppError::NotFound`] if the source says nothing to verify one with.
    pub async fn wait_for_files(&self, versions: &[String]) -> Result<Vec<ManualFile>, AppError> {
        let never = CancellationToken::new();
        let found = self.sources().versions_by_id(versions, &never).await?;
        let names = self.names(found.iter(), &never).await?;
        let mut files = Vec::new();
        for version in &found {
            let missing = || AppError::NotFound(format!("file of {}", version.name));
            let file = version.file().ok_or_else(missing)?;
            if file.url.is_some() {
                continue;
            }
            let project = names.get(&version.project);
            let page = project.and_then(|project| {
                let link = project
                    .links
                    .iter()
                    .find(|one| one.kind == LinkKind::Page)?;
                let number = version.id.rsplit(':').next()?;
                Some(format!("{}/files/{number}", link.url.trim_end_matches('/')))
            });
            let wanted = ManualFile {
                version: version.id.clone(),
                title: project.map_or_else(|| version.name.clone(), |p| p.title.clone()),
                file: file.name.clone(),
                size: file.size,
                page,
                ready: false,
            };
            files.push((wanted, file.sha1.clone().ok_or_else(missing)?));
        }
        files.sort_by_key(|(one, _)| one.title.to_lowercase());
        *lock(&self.waiting) = Waiting {
            files,
            seen: HashSet::new(),
        };
        self.look_for_files(Vec::new()).await
    }

    /// Looks in the downloads folder, and in the files that the user chose.
    ///
    /// # Errors
    /// I/O errors.
    pub async fn look_for_files(&self, chosen: Vec<PathBuf>) -> Result<Vec<ManualFile>, AppError> {
        let folder = self.manual_folder();
        let downloads = self.downloads_folder.clone();
        let (mut files, mut seen) = {
            let waiting = lock(&self.waiting);
            (waiting.files.clone(), waiting.seen.clone())
        };
        let (files, seen) = blocking(move || {
            let mut candidates = chosen;
            if let Some(downloads) = downloads {
                let all = fs::read_dir(downloads).into_iter().flatten().flatten();
                candidates.extend(all.map(|entry| entry.path()));
            }
            for (one, sha1) in &mut files {
                one.ready = place(&folder, sha1)?.is_file();
            }
            for path in candidates {
                let Ok(meta) = fs::metadata(&path) else {
                    continue;
                };
                // The browser may still be writing it, or have given it another name.
                let mut wanted = files
                    .iter_mut()
                    .filter(|(one, _)| !one.ready && meta.is_file() && one.size == meta.len())
                    .peekable();
                let key = (path.clone(), meta.len(), meta.modified().ok());
                if wanted.peek().is_none() || seen.contains(&key) {
                    continue;
                }
                for (one, sha1) in wanted {
                    match take(&path, &folder, sha1) {
                        Ok(right) => one.ready = right,
                        // It may be in use for a moment.
                        Err(error) => tracing::warn!(%error, "a downloaded file cannot be read"),
                    }
                    if one.ready {
                        break;
                    }
                }
                seen.insert(key);
            }
            Ok((files, seen))
        })
        .await?;
        let answer = files.iter().map(|(one, _)| one.clone()).collect();
        let mut waiting = lock(&self.waiting);
        // Another list may have replaced it in the meantime.
        let same = waiting.files.len() == files.len()
            && waiting.files.iter().zip(&files).all(|(a, b)| a.1 == b.1);
        if same {
            *waiting = Waiting { files, seen };
        }
        Ok(answer)
    }

    /// The file that the user downloaded, to put it in its place.
    pub(crate) fn taken(&self, hash: Option<&Hash>, name: &str) -> Result<PathBuf, AppError> {
        let missing = || AppError::NotFound(format!("{name}, which is downloaded from its page"));
        let Some(Hash::Sha1(sha1)) = hash else {
            return Err(missing());
        };
        let path = place(&self.manual_folder(), sha1)?;
        path.is_file().then_some(path).ok_or_else(missing)
    }
}
