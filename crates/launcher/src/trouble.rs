//! What helps when something goes wrong: copies of the database and a file with the diagnosis.

use std::{
    fmt::Write as _,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use basalt_core::error::AppError;
use rusqlite::{Connection, OpenFlags};
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{Launcher, blocking, logs::LogKind, total_memory_mb, upload::hide_addresses};

const FOLDER: &str = "backups";
/// One for each day that the app was opened.
const COPIES: usize = 7;
/// Of each log, only its end.
const MAX_LOG: u64 = 2 << 20;
/// The last ones that were played.
const INSTANCES: usize = 5;

fn database(error: rusqlite::Error) -> AppError {
    AppError::Internal(format!("backup: {error}"))
}

/// Copies the database once a day, before anything changes it.
pub(crate) fn back_up(root: &Path) -> Result<(), AppError> {
    let source = root.join("launcher.db");
    if !source.is_file() {
        return Ok(());
    }
    let folder = root.join(FOLDER);
    let db = Connection::open_with_flags(&source, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(database)?;
    let day: String = db
        .query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))
        .map_err(database)?;
    let target = folder.join(format!("launcher-{day}.db"));
    if target.exists() {
        return Ok(());
    }
    fs::create_dir_all(&folder)?;
    let part = folder.join("copy.part");
    let _ = fs::remove_file(&part);
    copy_database(&db, &part)?;
    fs::rename(part, target)?;
    let mut copies: Vec<PathBuf> = fs::read_dir(&folder)?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("launcher-") && name.ends_with(".db")
        })
        .map(|entry| entry.path())
        .collect();
    copies.sort();
    for old in copies.iter().rev().skip(COPIES) {
        fs::remove_file(old)?;
    }
    Ok(())
}

/// A whole copy, also while it is open.
pub(crate) fn copy_database(db: &Connection, target: &Path) -> Result<(), AppError> {
    let path = target
        .to_str()
        .ok_or_else(|| AppError::UnsafePath(target.display().to_string()))?;
    db.execute("VACUUM INTO ?1", [path]).map_err(database)?;
    Ok(())
}

fn end_of(path: &Path) -> Result<Option<String>, AppError> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let from = file.metadata()?.len().saturating_sub(MAX_LOG);
    io::Seek::seek(&mut file, io::SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    io::Read::read_to_end(&mut io::Read::take(file, MAX_LOG), &mut bytes)?;
    if from > 0 {
        // Starts at a whole line, or half a secret would not be recognized.
        let start = bytes.iter().position(|b| *b == b'\n').map_or(0, |i| i + 1);
        bytes.drain(..start);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

impl Launcher {
    /// Where the copies of the database are.
    ///
    /// # Errors
    /// I/O errors.
    pub fn backups_folder(&self) -> Result<PathBuf, AppError> {
        let folder = self.dirs.root().join(FOLDER);
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// The versions and the settings, without what belongs to the user.
    fn summary(&self, app: &str) -> Result<String, AppError> {
        let settings = self.settings()?;
        let mut out = format!(
            "{app}\nSystem: {} {}\nMemory: {} MiB\nData: {}\n\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            total_memory_mb(),
            self.dirs.root().display(),
        );
        let _ = writeln!(
            out,
            "Downloads at once: {}\nShared: {:?}\nOwn Java: {:?}\nMemory of the game: {:?}\n",
            settings.concurrency,
            settings.share,
            settings.java.keys().collect::<Vec<_>>(),
            settings.game.memory_mb,
        );
        for one in self.store.list()? {
            let loader = one
                .loader
                .as_ref()
                .map_or_else(String::new, |l| format!(", {} {}", l.kind, l.version));
            let _ = writeln!(out, "{}: {}{loader}", one.id, one.game);
        }
        Ok(out)
    }

    /// Writes a ZIP with what is needed to understand a problem. Tokens, addresses and the folder
    /// of the user are hidden.
    ///
    /// # Errors
    /// I/O or database errors.
    pub async fn save_diagnosis(&self, app: &str, target: PathBuf) -> Result<(), AppError> {
        let mut files = vec![("summary.txt".to_owned(), self.summary(app)?)];
        let log = self.dirs.root().join("logs");
        let mut sources = vec![
            ("basalt.log".to_owned(), log.join("basalt.log")),
            ("basalt.old.log".to_owned(), log.join("basalt.old.log")),
        ];
        let mut instances = self.store.list()?;
        instances.retain(|one| one.last_played.is_some());
        instances.sort_by_key(|one| std::cmp::Reverse(one.last_played));
        for one in instances.iter().take(INSTANCES) {
            let id = &one.id;
            sources.push((
                format!("{id}/game.log"),
                self.dirs.run(id)?.join("game.log"),
            ));
            let crash = self
                .logs(id)?
                .into_iter()
                .find(|f| f.kind == LogKind::CrashReport);
            if let Some(crash) = crash {
                let path = self
                    .dirs
                    .instance(id)?
                    .join("crash-reports")
                    .join(&crash.name);
                sources.push((format!("{id}/crash.txt"), path));
            }
        }
        let read = blocking(move || {
            let mut read = Vec::new();
            for (name, path) in sources {
                if let Some(text) = end_of(&path)? {
                    read.push((name, text));
                }
            }
            Ok(read)
        });
        files.extend(read.await?);
        for (_, text) in &mut files {
            *text = hide_addresses(&self.redactor.clean(text));
        }
        blocking(move || {
            let folder = target
                .parent()
                .ok_or_else(|| AppError::UnsafePath(target.display().to_string()))?;
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            let mut zip = ZipWriter::new(&mut file);
            let failed = |e: zip::result::ZipError| AppError::Internal(e.to_string());
            for (name, text) in files {
                zip.start_file(name, SimpleFileOptions::default())
                    .map_err(failed)?;
                zip.write_all(text.as_bytes())?;
            }
            zip.finish().map_err(failed)?;
            file.persist(target).map_err(|e| e.error)?;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{create, open};

    #[test]
    fn only_the_last_copies_stay() {
        let dir = tempfile::tempdir().unwrap();
        back_up(dir.path()).unwrap();
        assert!(!dir.path().join(FOLDER).exists());
        drop(open(dir.path()));
        let folder = dir.path().join(FOLDER);
        fs::create_dir_all(&folder).unwrap();
        for day in 10..20 {
            fs::write(folder.join(format!("launcher-2001-01-{day}.db")), "").unwrap();
        }
        fs::write(folder.join("mine.txt"), "").unwrap();
        back_up(dir.path()).unwrap();
        let mut left: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left.len(), COPIES + 1);
        assert_eq!(left[0], "launcher-2001-01-14.db");
        assert_eq!(left[COPIES], "mine.txt");
        let db = Connection::open(folder.join(&left[COPIES - 1])).unwrap();
        let tables: u32 = db
            .query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))
            .unwrap();
        assert!(tables > 0);
    }

    #[tokio::test]
    async fn the_diagnosis_has_no_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        create(&launcher, "a");
        launcher.store.started("a", 5, None).unwrap();
        let run = launcher.dirs.run("a").unwrap();
        fs::create_dir_all(&run).unwrap();
        let log =
            "--accessToken eyJhbGciOiJIUzI1NiJ9.abcdefgh.ijklmnop\nConnecting to 81.2.3.4, 25565\n";
        fs::write(run.join("game.log"), log).unwrap();
        let target = dir.path().join("out.zip");
        launcher
            .save_diagnosis("Basalt 9", target.clone())
            .await
            .unwrap();
        let mut zip = zip::ZipArchive::new(fs::File::open(target).unwrap()).unwrap();
        let mut read = |name: &str| io::read_to_string(zip.by_name(name).unwrap()).unwrap();
        assert!(read("summary.txt").starts_with("Basalt 9\n"));
        let log = read("a/game.log");
        assert!(
            !log.contains("eyJ") && log.contains("Connecting to <address>"),
            "{log}"
        );
    }
}
