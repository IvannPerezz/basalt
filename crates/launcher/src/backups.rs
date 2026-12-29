//! Backups of worlds: those of the game and ours, which are ZIP files with the folder of a world.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use basalt_core::{
    archive::{Limits, extract_zip, read_zip},
    error::AppError,
};
use serde::Serialize;

use crate::{Launcher, blocking, files::inside, logs::modified, nbt};

const FOLDER: &str = "backups";
/// Worlds are larger than what is accepted from other places, and these files are of the user.
const LIMITS: Limits = Limits {
    entries: 1_000_000,
    total_bytes: 512 << 30,
    // Empty regions are almost only zeros.
    ratio: 2000,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Backup {
    pub file: String,
    pub size: u64,
    /// Unix time in seconds.
    pub modified: u64,
}

fn list(game: &Path) -> Vec<Backup> {
    let files = fs::read_dir(game.join(FOLDER)).into_iter().flatten();
    let mut all: Vec<_> = files
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            let file = entry.file_name().into_string().ok()?;
            let is_zip = Path::new(&file).extension()?.eq_ignore_ascii_case("zip");
            is_zip.then(|| Backup {
                file,
                size: meta.len(),
                modified: modified(&meta),
            })
        })
        .collect();
    all.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.file.cmp(&a.file)));
    all
}

fn free_folder(saves: &Path, name: &str) -> Result<PathBuf, AppError> {
    (1..10_000)
        .map(|number| match number {
            1 => name.to_owned(),
            _ => format!("{name} ({number})"),
        })
        .map(|name| saves.join(name))
        .find(|path| fs::symlink_metadata(path).is_err())
        .ok_or_else(|| AppError::Conflict(name.into()))
}

/// Puts a backup back as another world. Returns the name of its folder.
fn restore(game: &Path, file: &str) -> Result<String, AppError> {
    if !list(game).iter().any(|backup| backup.file == file) {
        return Err(AppError::NotFound(format!("backup {file}")));
    }
    let archive = inside(game, &format!("{FOLDER}/{file}"))?;
    let mut found = None;
    read_zip(
        &archive,
        LIMITS,
        |name| name.replace('\\', "/").ends_with("/level.dat"),
        |name, _| {
            let name = name.replace('\\', "/");
            let folder = name.trim_end_matches("/level.dat");
            // Data packs could have a file with the same name deeper inside.
            if !folder.contains('/') {
                found = Some(folder.to_owned());
            }
            Ok(())
        },
    )?;
    let world = found.ok_or_else(|| AppError::InvalidData(format!("{file} has no world")))?;
    let saves = game.join("saves");
    fs::create_dir_all(&saves)?;
    // Apart until it is complete. The game does not look inside of this folder.
    let place = tempfile::Builder::new()
        .prefix(".restoring-")
        .tempdir_in(game)?;
    let prefix = format!("{world}/");
    extract_zip(&archive, place.path(), LIMITS, |name| {
        name.replace('\\', "/").starts_with(&prefix)
    })?;
    // The name of the folder comes from the file, and it was already checked when extracting.
    let from = place.path().join(&world);
    let to = free_folder(&saves, &world)?;
    if to != saves.join(&world) {
        rename_world(&from, &to)?;
    }
    fs::rename(&from, &to)?;
    let name = to.file_name().unwrap_or_default();
    Ok(name.to_string_lossy().into_owned())
}

/// Two worlds with the same name could not be told apart. One that cannot be read keeps its own.
fn rename_world(world: &Path, to: &Path) -> Result<(), AppError> {
    let file = world.join("level.dat");
    let Ok(mut root) = fs::read(&file)
        .map_err(AppError::from)
        .and_then(|b| nbt::read(&b))
    else {
        return Ok(());
    };
    let Some(mut data) = root.compound("Data").cloned() else {
        return Ok(());
    };
    let number = to.file_name().and_then(|n| n.to_str()?.rsplit_once(" ("));
    if let (Some(name), Some((_, number))) = (data.text("LevelName"), number) {
        data.set("LevelName", nbt::text(&format!("{name} ({number}")));
        root.set("Data", nbt::Tag::Compound(data));
        let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        io::Write::write_all(&mut out, &nbt::write(&root)?)?;
        fs::write(&file, out.finish()?)?;
    }
    Ok(())
}

impl Launcher {
    /// Backups of worlds of an instance, the newest first.
    ///
    /// # Errors
    /// Unknown instance.
    pub async fn backups(&self, id: &str) -> Result<Vec<Backup>, AppError> {
        self.store.get(id)?;
        let game = self.dirs.instance(id)?;
        blocking(move || Ok(list(&game))).await
    }

    /// Restores a backup as another world, so nothing is replaced. Returns the name of its folder.
    ///
    /// # Errors
    /// [`AppError::Busy`] while playing, an unknown backup, one without a world, or I/O errors.
    pub async fn restore_backup(&self, id: &str, file: String) -> Result<String, AppError> {
        self.on_files(id, move |game| restore(game, &file)).await
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::tests::{create, open};

    #[tokio::test]
    async fn backups_come_back_as_another_world() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "A").id;
        let game = launcher.folder(&id).unwrap();
        let world = game.join("saves/Mi mundo");
        fs::create_dir_all(world.join("region")).unwrap();
        let mut data = nbt::Compound::default();
        data.set("LevelName", nbt::text("Uno"));
        let mut root = nbt::Compound::default();
        root.set("Data", nbt::Tag::Compound(data));
        fs::write(world.join("level.dat"), nbt::write(&root).unwrap()).unwrap();
        fs::write(world.join("region/r.mca"), vec![0; 3 << 20]).unwrap();
        let file = launcher
            .back_up_world(&id, "Mi mundo".into())
            .await
            .unwrap();
        fs::write(world.join("region/r.mca"), "new").unwrap();

        assert_eq!(launcher.backups(&id).await.unwrap()[0].file, file);
        let restored = launcher.restore_backup(&id, file.clone()).await.unwrap();
        assert_eq!(restored, "Mi mundo (2)");
        let copy = game.join("saves").join(&restored);
        assert_eq!(fs::read(copy.join("region/r.mca")).unwrap().len(), 3 << 20);
        assert_eq!(fs::read(world.join("region/r.mca")).unwrap(), b"new");
        let level = nbt::read(&fs::read(copy.join("level.dat")).unwrap()).unwrap();
        let name = level.compound("Data").unwrap().text("LevelName");
        assert_eq!(name.as_deref(), Some("Uno (2)"));
        // Without the original, it has its name again.
        launcher.delete_world(&id, "Mi mundo".into()).await.unwrap();
        assert_eq!(
            launcher.restore_backup(&id, file).await.unwrap(),
            "Mi mundo"
        );

        let bad = |name: &str, entries: &[&str]| {
            let mut zip =
                zip::ZipWriter::new(fs::File::create(game.join("backups").join(name)).unwrap());
            for entry in entries {
                zip.start_file(*entry, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
        };
        bad("empty.zip", &["a/b.txt"]);
        bad("out.zip", &["w/level.dat", "w/../../x"]);
        for name in ["empty.zip", "out.zip", "../backups/empty.zip", "gone.zip"] {
            assert!(
                launcher.restore_backup(&id, name.into()).await.is_err(),
                "{name}"
            );
        }
        assert_eq!(fs::read_dir(game.join("saves")).unwrap().count(), 2);
        let left = fs::read_dir(&game).unwrap().flatten();
        assert_eq!(left.count(), 2);
    }
}
