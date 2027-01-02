//! Shared files of the game that no instance needs any more.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use basalt_core::{error::AppError, paths::DataDirs};
use basalt_loaders::generated_files;
use basalt_minecraft::{rules::Platform, stored::stored};

use crate::{Launcher, blocking};

fn walk(folder: &Path, all: &mut Vec<(PathBuf, u64)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.metadata() {
            Ok(meta) if meta.is_dir() => walk(&entry.path(), all),
            Ok(meta) if meta.is_file() => all.push((entry.path(), meta.len())),
            _ => {}
        }
    }
}

/// Files that none of the `versions` needs. A version that cannot be read stops it: nobody knows
/// what it needs.
pub(crate) fn find(dirs: &DataDirs, versions: &[String]) -> Result<Vec<(PathBuf, u64)>, AppError> {
    let platform = Platform::current();
    let (mut names, mut files) = (HashSet::new(), HashSet::new());
    for id in versions {
        let one = stored(dirs, &platform, id)?;
        files.extend(generated_files(dirs, id)?);
        names.extend(one.versions);
        files.extend(one.files);
    }
    let mut all = Vec::new();
    for entry in fs::read_dir(dirs.versions())
        .into_iter()
        .flatten()
        .flatten()
    {
        if !entry
            .file_name()
            .to_str()
            .is_some_and(|n| names.contains(n))
        {
            walk(&entry.path(), &mut all);
        }
    }
    walk(&dirs.libraries(), &mut all);
    walk(&dirs.assets().join("objects"), &mut all);
    walk(&dirs.assets().join("indexes"), &mut all);
    all.retain(|(path, _)| !files.contains(path));
    Ok(all)
}

/// Removes the folders that were left empty.
fn tidy(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            tidy(&entry.path());
            // Only works if it is empty.
            let _ = fs::remove_dir(entry.path());
        }
    }
}

impl Launcher {
    /// The versions that the instances use.
    pub(crate) fn used_versions(&self) -> Result<Vec<String>, AppError> {
        let mut used = HashSet::new();
        for one in self.store.list()? {
            if let Some(loader) = &one.loader {
                used.insert(format!("{}-{}-{}", loader.kind, one.game, loader.version));
            }
            used.insert(one.game);
        }
        Ok(used.into_iter().collect())
    }

    /// Removes what [`Self::storage`] counts as unused. Everything can be downloaded again.
    ///
    /// # Errors
    /// [`AppError::Busy`] while something is installed or played; damaged versions; I/O errors.
    pub async fn clear_unused(&self) -> Result<(), AppError> {
        let _paused = self.pause()?;
        let (dirs, used) = (self.dirs.clone(), self.used_versions()?);
        blocking(move || {
            for (file, _) in find(&dirs, &used)? {
                fs::remove_file(file)?;
            }
            for folder in [dirs.versions(), dirs.libraries(), dirs.assets()] {
                tidy(&folder);
            }
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{create, open};

    #[tokio::test]
    async fn only_what_no_instance_uses_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        create(&launcher, "a");
        let game = launcher.store.get("a").unwrap().game;
        let root = dir.path();
        let put = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let (used, unused) = ("ab".repeat(20), "cd".repeat(20));
        let version = serde_json::json!({
            "id": game, "type": "release", "mainClass": "x",
            "assetIndex": { "id": "5", "size": 1, "sha1": used, "url": "https://x.net/5.json" },
            "libraries": [{ "name": "a:used:1", "url": "https://x.net/" }],
        });
        put(
            &format!("versions/{game}/{game}.json"),
            &version.to_string(),
        );
        put(&format!("versions/{game}/{game}.jar"), "jar");
        put("versions/old/old.jar", "12345");
        put("libraries/a/used/1/used-1.jar", "used");
        put("libraries/a/old/1/old-1.jar", "123");
        let index = serde_json::json!({ "objects": { "s": { "hash": used, "size": 1 } } });
        put("assets/indexes/5.json", &index.to_string());
        put(&format!("assets/objects/ab/{used}"), "s");
        put(&format!("assets/objects/cd/{unused}"), "12");

        find(&launcher.dirs, &launcher.used_versions().unwrap()).unwrap();
        assert_eq!(launcher.storage().await.unwrap().unused, 10);
        launcher.clear_unused().await.unwrap();
        let there = |path: &str| root.join(path).exists();
        assert!(there(&format!("versions/{game}/{game}.jar")) && there("assets/indexes/5.json"));
        assert!(
            there("libraries/a/used/1/used-1.jar") && there(&format!("assets/objects/ab/{used}"))
        );
        assert!(!there("versions/old") && !there("libraries/a/old") && !there("assets/objects/cd"));
        assert_eq!(launcher.storage().await.unwrap().unused, 0);

        // With a version that cannot be read, nothing is removed.
        put("libraries/a/old/1/old-1.jar", "123");
        put(&format!("versions/{game}/{game}.json"), "{");
        assert!(launcher.clear_unused().await.is_err());
        assert!(there("libraries/a/old/1/old-1.jar"));
        assert_eq!(launcher.storage().await.unwrap().unused, 0);
    }
}
