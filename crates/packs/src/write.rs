//! Writing `.mrpack` files.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufWriter},
    path::{Path, PathBuf},
};

use basalt_core::error::AppError;
use basalt_loaders::Loader;
use serde_json::json;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::INDEX;

/// A file that others will download from its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub sha512: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub name: String,
    pub version: String,
    pub summary: Option<String>,
    pub game: String,
    pub loader: Option<(Loader, String)>,
    pub remote: Vec<RemoteFile>,
    /// Files that are copied into the pack, with their place in the game folder.
    pub inside: Vec<(PathBuf, String)>,
}

fn failed(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("modpack: {error}"))
}

/// Writes a pack. The file appears only when it is complete.
///
/// # Errors
/// I/O errors.
pub fn write(pack: &Export, to: &Path) -> Result<(), AppError> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = fill(pack, &part).and_then(|()| Ok(fs::rename(&part, to)?));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn fill(pack: &Export, to: &Path) -> Result<(), AppError> {
    let mut needs = BTreeMap::from([("minecraft", pack.game.as_str())]);
    if let Some((kind, version)) = &pack.loader {
        let name = match kind {
            Loader::Fabric => "fabric-loader",
            Loader::Quilt => "quilt-loader",
            Loader::Forge => "forge",
            Loader::NeoForge => "neoforge",
        };
        needs.insert(name, version);
    }
    let files: Vec<_> = pack
        .remote
        .iter()
        .map(|file| {
            json!({
                "path": file.path,
                "hashes": { "sha1": file.sha1, "sha512": file.sha512 },
                "downloads": [file.url],
                "fileSize": file.size,
            })
        })
        .collect();
    let mut index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": pack.version,
        "name": pack.name,
        "files": files,
        "dependencies": needs,
    });
    if let Some(summary) = &pack.summary {
        index["summary"] = json!(summary);
    }
    let mut zip = ZipWriter::new(BufWriter::new(File::create(to)?));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);
    zip.start_file(INDEX, options).map_err(failed)?;
    serde_json::to_writer_pretty(&mut zip, &index).map_err(failed)?;
    for (from, path) in &pack.inside {
        zip.start_file(format!("overrides/{path}"), options)
            .map_err(failed)?;
        io::copy(&mut File::open(from)?, &mut zip)?;
    }
    let file = zip.finish().map_err(failed)?;
    file.into_inner()
        .map_err(|e| AppError::from(e.into_error()))?
        .sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Origin, is_allowed, read};

    #[test]
    fn what_is_written_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let options = dir.path().join("o.txt");
        fs::write(&options, "fov:1").unwrap();
        let mut export = Export {
            name: "Bosque ñ".into(),
            version: "2".into(),
            summary: None,
            game: "26.4.1".into(),
            loader: Some((Loader::NeoForge, "26.4.1.7-beta".into())),
            remote: vec![RemoteFile {
                path: "mods/a.jar".into(),
                url: "https://cdn.modrinth.com/data/a/versions/b/a.jar".into(),
                sha1: "a".repeat(40),
                sha512: "b".repeat(128),
                size: 7,
            }],
            inside: vec![(options, "options.txt".into())],
        };
        let to = dir.path().join("p.mrpack");
        write(&export, &to).unwrap();
        let pack = read(&to, &is_allowed).unwrap();
        assert_eq!((pack.name, pack.version), (export.name.clone(), "2".into()));
        assert_eq!(pack.loader, export.loader);
        assert_eq!(pack.files.len(), 2);
        assert!(matches!(pack.files[0].origin, Origin::Remote { .. }));
        assert_eq!(pack.files[1].path, "options.txt");

        // A failure does not damage the one that was there.
        export.inside[0].0 = dir.path().join("missing");
        assert!(write(&export, &to).is_err());
        assert!(read(&to, &is_allowed).is_ok());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
