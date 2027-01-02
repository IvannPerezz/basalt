//! Where the data is. It can be moved to another folder or disk: everything is copied and checked
//! first, and what was in the old place stays until the user removes it.

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Mutex, atomic::Ordering},
};

use basalt_core::{error::AppError, identity, paths::DataDirs, task::TaskId, task::TaskReporter};
use serde::{Deserialize, Serialize};

use crate::{Launcher, blocking, lock, run::Sink, storage::size_of};

/// In the usual folder, it says which one is used instead.
const FILE: &str = "location.json";
const DATABASE: &str = "launcher.db";
/// What is made again, or what belongs to the process that is running.
const STAYS: [&str; 4] = ["cache", "logs", "launcher.lock", FILE];
/// They are open, so their own copy is asked for.
const DATABASES: [&str; 2] = [DATABASE, "accounts.db"];
/// Everything else can be downloaded again, so its size is enough.
const PRECIOUS: [&str; 4] = ["instances", "previous", "shared", "backups"];

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Location {
    folder: Option<PathBuf>,
    /// Where the data was before, if it is still there.
    left: Option<PathBuf>,
}

impl Location {
    fn read(usual: &Path) -> Result<Self, AppError> {
        match fs::read(usual.join(FILE)) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|e| AppError::InvalidData(e.to_string()))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn write(&self, usual: &Path) -> Result<(), AppError> {
        fs::create_dir_all(usual)?;
        let text = serde_json::to_vec(self).map_err(|e| AppError::Internal(e.to_string()))?;
        let mut file = tempfile::NamedTempFile::new_in(usual)?;
        io::Write::write_all(&mut file, &text)?;
        file.as_file().sync_all()?;
        file.persist(usual.join(FILE)).map_err(|e| e.error)?;
        Ok(())
    }
}

/// The folder in use. `usual` is the one of a launcher that was never moved.
///
/// # Errors
/// [`AppError::NoDataFolder`] if the chosen one is not there, for example in a disk that is not
/// connected: starting with an empty one would look like losing everything.
pub fn locate(usual: &DataDirs) -> Result<DataDirs, AppError> {
    let Some(folder) = Location::read(usual.root())?.folder else {
        return Ok(usual.clone());
    };
    if !folder.join(DATABASE).is_file() {
        return Err(AppError::NoDataFolder(folder.display().to_string()));
    }
    Ok(DataDirs::new(folder))
}

/// Goes back to the usual folder without copying anything.
///
/// # Errors
/// I/O errors.
pub fn forget_location(usual: &DataDirs) -> Result<(), AppError> {
    Location::default().write(usual.root())
}

/// What the page of resources shows about the folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DataFolder {
    pub path: String,
    pub usual: bool,
    /// What a move left behind.
    pub left: Option<LeftData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LeftData {
    pub path: String,
    pub size: u64,
}

/// A move that waits for the user to accept it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DataMove {
    pub path: String,
    pub size: u64,
    /// Receives its progress.
    pub task: TaskId,
}

/// Every file, relative to `from`.
fn list(from: &Path, inner: &Path, all: &mut Vec<(PathBuf, u64)>) -> Result<(), AppError> {
    for entry in fs::read_dir(from.join(inner))? {
        let entry = entry?;
        let name = entry.file_name();
        let known = |names: &[&str]| names.iter().any(|one| name == *one);
        let database = name
            .to_str()
            .is_some_and(|name| DATABASES.iter().any(|one| name.starts_with(one)));
        if inner.as_os_str().is_empty() && (known(&STAYS) || database) {
            continue;
        }
        let (kind, path) = (entry.file_type()?, inner.join(&name));
        if kind.is_dir() {
            list(from, &path, all)?;
        } else if kind.is_file() {
            all.push((path, entry.metadata()?.len()));
        } else {
            // Leaving it out would lose something without saying it.
            return Err(AppError::UnsafePath(format!(
                "{} is a link",
                from.join(path).display()
            )));
        }
    }
    Ok(())
}

fn same(one: &Path, other: &Path) -> Result<bool, AppError> {
    let (mut a, mut b) = (fs::File::open(one)?, fs::File::open(other)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0; 1 << 18], vec![0; 1 << 18]);
    loop {
        let read = a.read(&mut x)?;
        if read == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..read])?;
        if x[..read] != y[..read] {
            return Ok(false);
        }
    }
}

fn copy(from: &Path, to: &Path, path: &Path, size: u64) -> Result<(), AppError> {
    let (source, target) = (from.join(path), to.join(path));
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder)?;
    }
    let good = fs::copy(&source, &target)? == size
        && (!PRECIOUS.iter().any(|one| path.starts_with(one)) || same(&source, &target)?);
    if good {
        return Ok(());
    }
    Err(AppError::Changed(source.display().to_string()))
}

fn is_empty(folder: &Path) -> Result<bool, AppError> {
    match fs::read_dir(folder) {
        // The usual folder keeps the file that says where the data is.
        Ok(mut entries) => {
            Ok(entries
                .all(|entry| entry.is_ok_and(|e| STAYS.iter().any(|one| e.file_name() == *one))))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(e.into()),
    }
}

/// Removes the data of a folder, and the folder only if nothing else is there.
fn remove_data(folder: &Path) -> Result<(), AppError> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let ours = PRECIOUS.contains(&name.as_str())
            || ["versions", "libraries", "assets", "java", "run"].contains(&name.as_str())
            || (STAYS.contains(&name.as_str()) && name != FILE)
            || DATABASES.iter().any(|one| name.starts_with(one));
        if !ours {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    let _ = fs::remove_dir(folder);
    Ok(())
}

/// Frees the launcher when the work that needed all of it ends.
pub(crate) struct Paused<'a>(&'a Launcher);

impl Drop for Paused<'_> {
    fn drop(&mut self) {
        self.0.paused.store(false, Ordering::Relaxed);
    }
}

impl Launcher {
    /// Nothing is installed nor played until what it returns is dropped.
    pub(crate) fn pause(&self) -> Result<Paused<'_>, AppError> {
        let active = lock(&self.active);
        if let Some(id) = active.keys().next() {
            return Err(AppError::Busy(id.clone()));
        }
        // Checked with the same lock by everyone who takes an instance.
        if self.paused.swap(true, Ordering::Relaxed) {
            return Err(AppError::Busy(identity::NAME.into()));
        }
        Ok(Paused(self))
    }

    /// # Errors
    /// A file with the place that cannot be read.
    pub async fn data_folder(&self, usual: &DataDirs) -> Result<DataFolder, AppError> {
        let (usual, root) = (usual.root().to_owned(), self.dirs.root().to_owned());
        blocking(move || {
            let left = Location::read(&usual)?.left;
            let left = left.filter(|left| *left != root && left.join(DATABASE).is_file());
            Ok(DataFolder {
                path: root.display().to_string(),
                usual: root == usual,
                left: left.map(|left| LeftData {
                    size: size_of(&left),
                    path: left.display().to_string(),
                }),
            })
        })
        .await
    }

    /// Gets ready to move the data to a folder inside `chosen`.
    ///
    /// # Errors
    /// [`AppError::Conflict`] if there is something there; [`AppError::DiskFull`]; a folder inside
    /// the one of the data.
    pub async fn plan_move(&self, chosen: PathBuf) -> Result<DataMove, AppError> {
        let root = self.dirs.root().to_owned();
        let ours = chosen
            .file_name()
            .is_some_and(|name| name == identity::NAME);
        let target = if ours {
            chosen
        } else {
            chosen.join(identity::NAME)
        };
        let (to, size) = blocking(move || {
            let whole = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
            let parent = target.parent().unwrap_or(&target);
            let (from, place) = (whole(&root), whole(parent));
            let shown = target.display().to_string();
            if !target.is_absolute() || place.starts_with(&from) || whole(&target) == from {
                return Err(AppError::InvalidInput(shown));
            }
            if !is_empty(&target)? {
                return Err(AppError::Conflict(shown));
            }
            let mut files = Vec::new();
            list(&root, Path::new(""), &mut files)?;
            let size: u64 = files.iter().map(|(_, size)| size).sum();
            // Blocks of the disk take more than the files.
            let (needed, available) = (size + size / 20, fs4::available_space(parent)?);
            if needed > available {
                return Err(AppError::DiskFull { needed, available });
            }
            Ok((target, size))
        })
        .await?;
        let plan = DataMove {
            path: to.display().to_string(),
            size,
            task: TaskId::new(),
        };
        *lock(&self.moving_to) = Some((to, plan.task));
        Ok(plan)
    }

    /// Does the move of [`Self::plan_move`]. Then the launcher has to start again.
    ///
    /// # Errors
    /// [`AppError::Busy`] while something is installed or played; I/O errors. If something fails
    /// the data stays where it was.
    pub async fn move_data(&self, usual: &DataDirs) -> Result<(), AppError> {
        let _paused = self.pause()?;
        let _moving = self.moving.lock().await;
        let (to, task) = lock(&self.moving_to)
            .take()
            .ok_or_else(|| AppError::NotFound("folder".into()))?;
        let from = self.dirs.root().to_owned();
        let sink = Sink(&*self.events);
        let reporter = Mutex::new(TaskReporter::resume(task, &sink));
        let result = async {
            let source = from.clone();
            let files = blocking(move || {
                let mut files = Vec::new();
                list(&source, Path::new(""), &mut files)?;
                Ok(files)
            })
            .await?;
            let total = files.iter().map(|(_, size)| size).sum();
            let mut done = 0;
            for group in files.chunks(32) {
                let (from, to, group) = (from.clone(), to.clone(), group.to_vec());
                done += blocking(move || {
                    for (path, size) in &group {
                        copy(&from, &to, path, *size)?;
                    }
                    Ok(group.iter().map(|(_, size)| size).sum::<u64>())
                })
                .await?;
                lock(&reporter).progress(done, Some(total));
            }
            fs::create_dir_all(&to)?;
            // Last of all, so they have everything.
            self.store.copy_to(&to.join(DATABASES[0]))?;
            self.accounts.copy_to(&to.join(DATABASES[1]))?;
            let usual = usual.root();
            let place = Location {
                folder: (to != usual).then(|| to.clone()),
                left: Some(from.clone()),
            };
            place.write(usual)
        }
        .await;
        if result.is_err() && to != from {
            // It was empty before.
            let to = to.clone();
            let _ = blocking(move || remove_data(&to)).await;
        }
        let reporter = reporter
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reporter.end(result.as_ref().copied().map_err(|_| AppError::Cancelled));
        result
    }

    /// Removes what the last move left behind.
    ///
    /// # Errors
    /// I/O errors.
    pub async fn remove_left_data(&self, usual: &DataDirs) -> Result<(), AppError> {
        let (usual, root) = (usual.root().to_owned(), self.dirs.root().to_owned());
        blocking(move || {
            let mut place = Location::read(&usual)?;
            if let Some(left) = place.left.take().filter(|left| *left != root)
                && left.is_dir()
            {
                remove_data(&left)?;
            }
            place.write(&usual)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{create, open};

    #[tokio::test]
    async fn the_data_moves_to_another_folder_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let usual = DataDirs::new(dir.path().join("usual").join(identity::NAME));
        let other = dir.path().join("disk");
        fs::create_dir_all(&other).unwrap();
        let launcher = open(usual.root());
        create(&launcher, "a");
        let world = launcher.folder("a").unwrap().join("saves/w/level.dat");
        fs::create_dir_all(world.parent().unwrap()).unwrap();
        fs::write(&world, "world").unwrap();
        fs::create_dir_all(usual.cache()).unwrap();
        fs::write(usual.cache().join("x"), "x").unwrap();

        assert!(
            launcher
                .plan_move(usual.root().join("instances"))
                .await
                .is_err()
        );
        let plan = launcher.plan_move(other.clone()).await.unwrap();
        let to = other.join(identity::NAME);
        assert_eq!(plan.path, to.display().to_string());
        {
            let _paused = launcher.pause().unwrap();
            assert!(matches!(
                launcher.move_data(&usual).await,
                Err(AppError::Busy(_))
            ));
            assert!(launcher.reserve("a", None).is_err());
        }
        launcher.move_data(&usual).await.unwrap();
        assert!(world.is_file() && !to.join("cache").exists());
        drop(launcher);

        let found = locate(&usual).unwrap();
        assert_eq!(found.root(), to);
        let launcher = open(&to);
        assert_eq!(launcher.instances().unwrap().len(), 1);
        assert!(to.join("instances/a/saves/w/level.dat").is_file());
        let folder = launcher.data_folder(&usual).await.unwrap();
        assert!(!folder.usual && folder.left.is_some());
        // Not over what is still there.
        assert!(matches!(
            launcher.plan_move(usual.root().to_owned()).await,
            Err(AppError::Conflict(_) | AppError::InvalidInput(_))
        ));
        launcher.remove_left_data(&usual).await.unwrap();
        assert!(!world.exists() && usual.root().join(FILE).is_file());
        assert_eq!(launcher.data_folder(&usual).await.unwrap().left, None);

        // A disk that is not there is not an empty launcher.
        drop(launcher);
        fs::rename(&to, other.join("away")).unwrap();
        assert!(matches!(locate(&usual), Err(AppError::NoDataFolder(_))));
        forget_location(&usual).unwrap();
        assert_eq!(locate(&usual).unwrap().root(), usual.root());
    }
}
