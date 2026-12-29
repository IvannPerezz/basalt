//! Files of an instance: looks at them, edits the ones with text and shows the pictures. Nothing here
//! can leave the game folder.

use std::{
    cmp::Reverse,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use basalt_core::{error::AppError, paths::safe_join};
use base64::{Engine, engine::general_purpose::STANDARD};
use png::{ColorType, Transformations};
use serde::Serialize;

use crate::{Launcher, blocking, logs::modified, storage::copy_folder};

/// Longer texts are not comfortable in an editor.
const MAX_TEXT: u64 = 2 << 20;
const MAX_PICTURE: u64 = 64 << 20;
/// Enough for a picture of 8K.
const MAX_PIXELS: u64 = 8192 * 8192;
/// Width of the small pictures.
const SMALL: usize = 480;
const SCREENSHOTS: &str = "screenshots";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FileEntry {
    pub name: String,
    pub folder: bool,
    /// Zero for folders.
    pub size: u64,
    /// Unix time in seconds.
    pub modified: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TextFile {
    pub text: String,
    /// Logs are only read: what they show is not exactly what they have, because their secrets are
    /// hidden.
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Screenshot {
    /// Identifier of its instance.
    pub instance: String,
    pub name: String,
    pub size: u64,
    /// Unix time in seconds.
    pub modified: u64,
}

/// Path of something of the instance. Links are refused, because they could lead out of it.
pub(crate) fn inside(game: &Path, path: &str) -> Result<PathBuf, AppError> {
    let full = safe_join(game, path)?;
    for step in full.ancestors().take_while(|step| *step != game) {
        match fs::symlink_metadata(step) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(AppError::UnsafePath(format!("a link: {path}")));
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    if full == game {
        return Err(AppError::UnsafePath("the folder of the instance".into()));
    }
    Ok(full)
}

/// Like [`inside`], but an empty path is the folder of the instance.
fn folder(game: &Path, path: &str) -> Result<PathBuf, AppError> {
    if path.is_empty() {
        return Ok(game.into());
    }
    let folder = inside(game, path)?;
    if !folder.is_dir() {
        return Err(AppError::NotFound(format!("folder {path}")));
    }
    Ok(folder)
}

fn list(folder: &Path) -> Result<Vec<FileEntry>, AppError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        // Nothing was installed yet.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut list: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let meta = entry.metadata().ok()?;
            // What could not be opened later is not listed.
            let usable = !meta.file_type().is_symlink() && safe_join(folder, &name).is_ok();
            usable.then(|| FileEntry {
                folder: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
                modified: modified(&meta),
                name,
            })
        })
        .collect();
    list.sort_by_cached_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    Ok(list)
}

/// Whether the game or a mod wrote it for reading only.
fn is_log(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut parts = path.split(['/', '\\']);
    parts.any(|p| p == "logs" || p == "crash-reports" || p.strip_suffix(".log").is_some())
}

pub(crate) fn read_text(file: &Path) -> Result<String, AppError> {
    let not_text = || AppError::NotText(file.display().to_string());
    let handle = fs::File::open(file)?;
    if !handle.metadata()?.is_file() {
        return Err(not_text());
    }
    let mut bytes = Vec::new();
    handle.take(MAX_TEXT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_TEXT || bytes.contains(&0) {
        return Err(not_text());
    }
    String::from_utf8(bytes).map_err(|_| not_text())
}

pub(crate) fn write_text(file: &Path, before: Option<&str>, text: &str) -> Result<(), AppError> {
    if text.len() as u64 > MAX_TEXT {
        return Err(AppError::NotText("too long".into()));
    }
    let meta = fs::metadata(file)?;
    if !meta.is_file() {
        return Err(AppError::NotFound("file".into()));
    }
    if before.is_some_and(|before| read_text(file).ok().as_deref() != Some(before)) {
        return Err(AppError::Changed(file.display().to_string()));
    }
    let folder = file
        .parent()
        .ok_or_else(|| AppError::Internal("a file without folder".into()))?;
    let mut copy = tempfile::NamedTempFile::new_in(folder)?;
    copy.write_all(text.as_bytes())?;
    copy.as_file().sync_all()?;
    fs::set_permissions(copy.path(), meta.permissions())?;
    copy.persist(file).map_err(|e| e.error)?;
    Ok(())
}

/// The new path of something that changes its name inside its folder.
fn renamed(from: &Path, name: &str) -> Result<PathBuf, AppError> {
    let folder = from
        .parent()
        .ok_or_else(|| AppError::Internal("a file without folder".into()))?;
    if name.contains(['/', '\\']) || name == "." {
        return Err(AppError::InvalidInput("name of the file".into()));
    }
    let to = safe_join(folder, name).map_err(|_| AppError::InvalidInput("name".into()))?;
    // Changing only the capital letters finds the same file on some systems.
    if to.exists() && fs::canonicalize(&to)? != fs::canonicalize(from)? {
        return Err(AppError::Conflict(name.into()));
    }
    Ok(to)
}

fn bring(folder: &Path, files: &[PathBuf]) -> Result<(), AppError> {
    let mut work: Vec<(&Path, PathBuf)> = Vec::new();
    for from in files {
        let name = from.file_name().and_then(|name| name.to_str());
        let name = name.ok_or_else(|| AppError::InvalidInput("name of the file".into()))?;
        let to = safe_join(folder, name)?;
        if fs::symlink_metadata(&to).is_ok() || work.iter().any(|(_, other)| *other == to) {
            return Err(AppError::Conflict(name.into()));
        }
        // A folder inside itself would never end.
        if fs::canonicalize(folder)?.starts_with(fs::canonicalize(from)?) {
            return Err(AppError::InvalidInput("a folder inside itself".into()));
        }
        work.push((from, to));
    }
    // Hidden and in the same disk, so each one arrives complete.
    let waiting = tempfile::Builder::new()
        .prefix(".arriving-")
        .tempdir_in(folder)?;
    let copy = |to: &Path| waiting.path().join(to.file_name().unwrap_or_default());
    for (from, to) in &work {
        if from.is_dir() {
            copy_folder(from, &copy(to))?;
        } else {
            fs::copy(from, copy(to))?;
        }
    }
    for (_, to) in &work {
        fs::rename(copy(to), to)?;
    }
    Ok(())
}

fn remove(path: &Path) -> Result<(), AppError> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

/// Reduces a picture to the average of the pixels that each new one covers.
fn shrink(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
    let invalid = |e: png::DecodingError| AppError::InvalidData(format!("picture: {e}"));
    let mut decoder = png::Decoder::new(io::Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(invalid)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| AppError::InvalidData("picture too large".into()))?;
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels).map_err(invalid)?;
    let (width, height) = (info.width as usize, info.height as usize);
    if width <= SMALL {
        return Ok(bytes.to_vec());
    }
    let channels = info.color_type.samples();
    let new_height = (height * SMALL / width).max(1);
    let mut small = Vec::with_capacity(SMALL * new_height * channels);
    for y in 0..new_height {
        let rows = y * height / new_height..((y + 1) * height / new_height).max(1);
        for x in 0..SMALL {
            let columns = x * width / SMALL..(x + 1) * width / SMALL;
            let count = (rows.len() * columns.len()).max(1);
            for channel in 0..channels {
                let sum: usize = rows
                    .clone()
                    .map(|row| {
                        let line = row * info.line_size;
                        let of = |column| pixels[line + column * channels + channel];
                        columns.clone().map(|c| usize::from(of(c))).sum::<usize>()
                    })
                    .sum();
                small.push(u8::try_from(sum / count).unwrap_or(u8::MAX));
            }
        }
    }
    let mut out = Vec::new();
    let side = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let mut encoder = png::Encoder::new(&mut out, side(SMALL), side(new_height));
    encoder.set_color(match info.color_type {
        ColorType::Indexed => ColorType::Rgb,
        other => other,
    });
    let failed = |e: png::EncodingError| AppError::Internal(e.to_string());
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(&small).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(out)
}

fn read_picture(file: &Path, small: bool) -> Result<String, AppError> {
    let handle = fs::File::open(file)?;
    if handle.metadata()?.len() > MAX_PICTURE {
        return Err(AppError::InvalidData("picture too large".into()));
    }
    let mut bytes = Vec::new();
    handle.take(MAX_PICTURE).read_to_end(&mut bytes)?;
    // Only the size is read here, so a small file cannot ask for all the memory.
    let reader = png::Decoder::new(io::Cursor::new(&bytes)).read_info();
    let reader = reader.map_err(|e| AppError::InvalidData(format!("picture: {e}")))?;
    let pixels = u64::from(reader.info().width) * u64::from(reader.info().height);
    if pixels > MAX_PIXELS {
        return Err(AppError::InvalidData("picture too large".into()));
    }
    drop(reader);
    Ok(data_url(&if small { shrink(&bytes)? } else { bytes }))
}

fn pictures(game: &Path, instance: &str) -> Vec<Screenshot> {
    let Ok(folder) = inside(game, SCREENSHOTS) else {
        return Vec::new();
    };
    let is_png = |name: &str| Path::new(name).extension().is_some_and(|e| e == "png");
    let files = list(&folder).unwrap_or_default().into_iter();
    files
        .filter(|file| !file.folder && is_png(&file.name))
        .map(|file| Screenshot {
            instance: instance.into(),
            name: file.name,
            size: file.size,
            modified: file.modified,
        })
        .collect()
}

impl Launcher {
    /// Reads without waiting for anything else that uses the instance.
    async fn look<T: Send + 'static>(
        &self,
        id: &str,
        work: impl FnOnce(&Path) -> Result<T, AppError> + Send + 'static,
    ) -> Result<T, AppError> {
        self.store.get(id)?;
        let game = self.dirs.instance(id)?;
        blocking(move || work(&game)).await
    }

    /// What there is in a folder of an instance. An empty path is its game folder.
    ///
    /// # Errors
    /// Unknown instance or folder, a path that leaves the instance or I/O errors.
    pub async fn list_files(&self, id: &str, path: String) -> Result<Vec<FileEntry>, AppError> {
        self.look(id, move |game| list(&folder(game, &path)?)).await
    }

    /// Path of a folder of an instance, to open it outside.
    ///
    /// # Errors
    /// Like [`Self::list_files`].
    pub async fn folder_of(&self, id: &str, path: String) -> Result<PathBuf, AppError> {
        self.look(id, move |game| folder(game, &path)).await
    }

    /// Copies files and folders of the user into a folder of an instance.
    ///
    /// # Errors
    /// [`AppError::Conflict`] if one is already there, and then nothing is copied;
    /// [`AppError::Busy`] if the instance is in use; like [`Self::list_files`].
    pub async fn bring_files(
        &self,
        id: &str,
        path: String,
        files: Vec<PathBuf>,
    ) -> Result<(), AppError> {
        self.on_files(id, move |game| bring(&folder(game, &path)?, &files))
            .await
    }

    /// # Errors
    /// [`AppError::NotText`] if it is too long or it is something else; like [`Self::list_files`].
    pub async fn read_file(&self, id: &str, path: String) -> Result<TextFile, AppError> {
        let log = is_log(&path);
        let text = self
            .look(id, move |game| read_text(&inside(game, &path)?))
            .await?;
        Ok(TextFile {
            text: if log {
                self.redactor.clean(&text)
            } else {
                text
            },
            editable: !log,
        })
    }

    /// Replaces the text of a file, also while playing, because some mods read their settings again.
    /// `before` is what it said when it was opened. Without it, any other change is lost.
    ///
    /// # Errors
    /// [`AppError::Changed`] if it no longer says `before`; like [`Self::read_file`].
    pub async fn save_file(
        &self,
        id: &str,
        path: String,
        before: Option<String>,
        text: String,
    ) -> Result<(), AppError> {
        if is_log(&path) {
            return Err(AppError::InvalidInput("logs are only read".into()));
        }
        let _moving = self.moving.lock().await;
        self.look(id, move |game| {
            write_text(&inside(game, &path)?, before.as_deref(), &text)
        })
        .await
    }

    /// Makes an empty file or a folder.
    ///
    /// # Errors
    /// [`AppError::Conflict`] if there is something with that name; [`AppError::Busy`] if the instance
    /// is in use; like [`Self::list_files`].
    pub async fn create_file(&self, id: &str, path: String, folder: bool) -> Result<(), AppError> {
        self.on_files(id, move |game| {
            let new = inside(game, &path)?;
            let made = if folder {
                fs::create_dir(&new)
            } else {
                fs::File::create_new(&new).map(drop)
            };
            made.map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => AppError::Conflict(path),
                _ => e.into(),
            })
        })
        .await
    }

    /// Changes the name of a file or folder, which stays where it is.
    ///
    /// # Errors
    /// Like [`Self::create_file`].
    pub async fn rename_file(&self, id: &str, path: String, name: String) -> Result<(), AppError> {
        self.on_files(id, move |game| {
            let from = inside(game, &path)?;
            Ok(fs::rename(&from, renamed(&from, name.trim())?)?)
        })
        .await
    }

    /// Deletes a file, or a folder with everything in it. The pictures of the game can go at any time.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use; like [`Self::list_files`].
    pub async fn delete_file(&self, id: &str, path: String) -> Result<(), AppError> {
        let picture = path.starts_with(&format!("{SCREENSHOTS}/"));
        let work = move |game: &Path| remove(&inside(game, &path)?);
        if picture {
            self.look(id, work).await
        } else {
            self.on_files(id, work).await
        }
    }

    /// `data:` address of a PNG of an instance, complete or small.
    ///
    /// # Errors
    /// [`AppError::InvalidData`] if it is not a PNG or it is too large; like [`Self::list_files`].
    pub async fn read_picture(
        &self,
        id: &str,
        path: String,
        small: bool,
    ) -> Result<String, AppError> {
        self.look(id, move |game| read_picture(&inside(game, &path)?, small))
            .await
    }

    /// Pictures taken in an instance, or in all of them. The newest are first.
    ///
    /// # Errors
    /// Unknown instance or database errors.
    pub async fn screenshots(&self, id: Option<&str>) -> Result<Vec<Screenshot>, AppError> {
        let ids = match id {
            Some(id) => vec![self.store.get(id)?.id],
            None => self.store.list()?.into_iter().map(|i| i.id).collect(),
        };
        let mut games = Vec::new();
        for id in ids {
            games.push((self.dirs.instance(&id)?, id));
        }
        blocking(move || {
            let mut all: Vec<_> = games
                .iter()
                .flat_map(|(game, id)| pictures(game, id))
                .collect();
            all.sort_by(|a, b| {
                (Reverse(a.modified), Reverse(&a.name))
                    .cmp(&(Reverse(b.modified), Reverse(&b.name)))
            });
            Ok(all)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{create, open};

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        let pixels: Vec<u8> = (0..width * height).flat_map(|_| [200, 100, 50]).collect();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        out
    }

    #[tokio::test]
    async fn files_are_listed_edited_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "Uno").id;
        let game = launcher.folder(&id).unwrap();
        fs::create_dir_all(game.join("config")).unwrap();
        fs::write(game.join("Zeta.txt"), "a\r\nñ").unwrap();
        fs::write(game.join("binary.dat"), b"a\0b").unwrap();

        let names = |list: Vec<FileEntry>| list.into_iter().map(|f| f.name).collect::<Vec<_>>();
        let root = names(launcher.list_files(&id, String::new()).await.unwrap());
        assert_eq!(root, ["config", "binary.dat", "Zeta.txt"]);

        let file = launcher.read_file(&id, "Zeta.txt".into()).await.unwrap();
        assert!(file.editable && file.text == "a\r\nñ");
        let binary = launcher.read_file(&id, "binary.dat".into()).await;
        assert!(matches!(binary, Err(AppError::NotText(_))));

        let save = |before: Option<&str>, text: &str| {
            launcher.save_file(&id, "Zeta.txt".into(), before.map(Into::into), text.into())
        };
        save(Some("a\r\nñ"), "two").await.unwrap();
        let late = save(Some("a\r\nñ"), "three").await;
        assert!(matches!(late, Err(AppError::Changed(_))));
        assert_eq!(fs::read_to_string(game.join("Zeta.txt")).unwrap(), "two");
        save(None, "three").await.unwrap();
        assert_eq!(fs::read_to_string(game.join("Zeta.txt")).unwrap(), "three");

        let create = |path: &str, folder| launcher.create_file(&id, path.into(), folder);
        create("config/new.toml", false).await.unwrap();
        create("config/more", true).await.unwrap();
        let again = create("config/new.toml", false).await;
        assert!(matches!(again, Err(AppError::Conflict(_))));

        let rename = |path: &str, name: &str| launcher.rename_file(&id, path.into(), name.into());
        rename("config/new.toml", "New.toml").await.unwrap();
        let taken = rename("config/New.toml", "more").await;
        assert!(matches!(taken, Err(AppError::Conflict(_))));
        let away = rename("config/New.toml", "../x").await;
        assert!(matches!(away, Err(AppError::InvalidInput(_))));
        let inner = names(launcher.list_files(&id, "config".into()).await.unwrap());
        assert_eq!(inner, ["more", "New.toml"]);

        launcher.delete_file(&id, "config".into()).await.unwrap();
        assert!(!game.join("config").exists());
    }

    #[tokio::test]
    async fn nothing_leaves_the_instance() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "Uno").id;
        let game = launcher.folder(&id).unwrap();
        let outside = dir.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&game).unwrap();
        fs::write(outside.join("secret.txt"), "x").unwrap();

        for bad in ["../outside/secret.txt", "..", "/etc/passwd", "C:\\x", "."] {
            let read = launcher.read_file(&id, bad.into()).await;
            assert!(matches!(read, Err(AppError::UnsafePath(_))), "{bad}");
            let gone = launcher.delete_file(&id, bad.into()).await;
            assert!(matches!(gone, Err(AppError::UnsafePath(_))), "{bad}");
        }
        assert!(launcher.delete_file(&id, String::new()).await.is_err());
        let trick = "screenshots/../../../outside/secret.txt";
        assert!(launcher.delete_file(&id, trick.into()).await.is_err());

        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&outside, game.join("link")).is_ok();
        // Junctions need no permission, unlike the links of Windows.
        #[cfg(windows)]
        let linked = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([game.join("link"), outside.clone()])
            .output()
            .is_ok_and(|out| out.status.success());
        assert!(linked);
        assert!(
            launcher
                .list_files(&id, String::new())
                .await
                .unwrap()
                .is_empty()
        );
        for result in [
            launcher.list_files(&id, "link".into()).await.map(drop),
            launcher
                .read_file(&id, "link/secret.txt".into())
                .await
                .map(drop),
            launcher.delete_file(&id, "link".into()).await,
        ] {
            assert!(matches!(result, Err(AppError::UnsafePath(_))));
        }
        assert!(outside.join("secret.txt").exists());
    }

    #[tokio::test]
    async fn logs_hide_their_secrets_and_are_only_read() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "Uno").id;
        let logs = launcher.folder(&id).unwrap().join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("latest.log"), "--accessToken abcdef end").unwrap();

        let path = || "logs/latest.log".to_owned();
        let file = launcher.read_file(&id, path()).await.unwrap();
        assert!(!file.editable && !file.text.contains("abcdef"));
        let saved = launcher.save_file(&id, path(), None, "x".into()).await;
        assert!(matches!(saved, Err(AppError::InvalidInput(_))));
    }

    #[tokio::test]
    async fn screenshots_of_every_instance() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let ids = ["Uno", "Dos"].map(|name| create(&launcher, name).id);
        for id in &ids {
            let folder = launcher.folder(id).unwrap().join(SCREENSHOTS);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(format!("{id}.png")), png(960, 540)).unwrap();
            fs::write(folder.join("notes.txt"), "x").unwrap();
        }
        assert_eq!(launcher.screenshots(None).await.unwrap().len(), 2);
        let [one] = &launcher.screenshots(Some(&ids[0])).await.unwrap()[..] else {
            panic!("only one is expected")
        };
        let path = || format!("{SCREENSHOTS}/{}", one.name);
        let small = launcher.read_picture(&ids[0], path(), true).await.unwrap();
        let small = STANDARD
            .decode(small.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let mut reader = png::Decoder::new(io::Cursor::new(&small))
            .read_info()
            .unwrap();
        assert_eq!((reader.info().width, reader.info().height), (480, 270));
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        assert!(pixels.chunks(3).all(|pixel| pixel == [200, 100, 50]));

        let text = format!("{SCREENSHOTS}/notes.txt");
        let other = launcher.read_picture(&ids[0], text, false).await;
        assert!(matches!(other, Err(AppError::InvalidData(_))));

        // One can go while playing.
        launcher.reserve(&ids[0], None).unwrap();
        launcher.delete_file(&ids[0], path()).await.unwrap();
        let busy = launcher.delete_file(&ids[0], "logs".into()).await;
        assert!(matches!(busy, Err(AppError::Busy(_))));
    }

    #[tokio::test]
    async fn files_of_the_user_are_copied_all_or_none() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = crate::tests::open(dir.path());
        let id = crate::tests::create(&launcher, "A").id;
        let game = launcher.folder(&id).unwrap();
        fs::create_dir_all(game.join("config")).unwrap();
        let mine = dir.path().join("mine");
        fs::create_dir_all(mine.join("folder/deep")).unwrap();
        fs::write(mine.join("folder/deep/a.txt"), "a").unwrap();
        fs::write(mine.join("b.txt"), "b").unwrap();
        let bring = |names: &[&str]| {
            let files = names.iter().map(|name| mine.join(name)).collect();
            launcher.bring_files(&id, "config".into(), files)
        };
        bring(&["folder", "b.txt"]).await.unwrap();
        let config = game.join("config");
        assert_eq!(fs::read(config.join("folder/deep/a.txt")).unwrap(), b"a");
        fs::write(mine.join("c.txt"), "c").unwrap();
        let again = bring(&["c.txt", "b.txt"]).await;
        assert!(matches!(again, Err(AppError::Conflict(_))));
        let itself = launcher.bring_files(&id, "config".into(), vec![game]);
        assert!(itself.await.is_err());
        assert_eq!(fs::read_dir(config).unwrap().count(), 2);
    }
}
