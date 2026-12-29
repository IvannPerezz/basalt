//! Console, stored logs and crash reports.

use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use basalt_core::{error::AppError, paths::safe_join};
use basalt_minecraft::{
    crash,
    output::{self, Line},
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};

use crate::{Crash, Launcher, blocking};

/// Most that is read at once. Older text is skipped.
const LIVE: u64 = 2 << 20;
const STORED: u64 = 16 << 20;

/// What the game has printed since the last time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Console {
    pub lines: Vec<Line>,
    /// Where to continue reading.
    pub next: u64,
    /// The beginning was too long and is not here.
    pub skipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Log,
    CrashReport,
}

impl LogKind {
    fn folder(self) -> &'static str {
        match self {
            Self::Log => "logs",
            Self::CrashReport => "crash-reports",
        }
    }

    fn accepts(self, name: &str) -> bool {
        match self {
            Self::Log => name.ends_with(".log") || name.ends_with(".log.gz"),
            Self::CrashReport => name.ends_with(".txt"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LogFile {
    pub kind: LogKind,
    pub name: String,
    /// Unix time in seconds.
    pub modified: u64,
    pub size: u64,
}

pub(crate) fn modified(meta: &fs::Metadata) -> u64 {
    let time = meta.modified().ok();
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn files(game_dir: &Path, kind: LogKind) -> Vec<LogFile> {
    let entries = fs::read_dir(game_dir.join(kind.folder()));
    entries
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            // Links are not followed: they could lead out of the instance.
            let meta = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            kind.accepts(&name).then(|| LogFile {
                kind,
                name,
                modified: modified(&meta),
                size: meta.len(),
            })
        })
        .collect()
}

/// Reads from `from`, or the end of the file if there is more than `limit`.
fn read_from(path: &Path, from: u64, limit: u64) -> Result<(Vec<u8>, u64, bool), AppError> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), 0, false)),
        Err(e) => return Err(e.into()),
    };
    let length = file.metadata()?.len();
    // Shorter than before: another game started.
    let from = if from > length { 0 } else { from };
    let start = from.max(length.saturating_sub(limit));
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes)?;
    Ok((bytes, start, start > from))
}

fn console(path: &Path, from: u64, complete: bool) -> Result<Console, AppError> {
    let (bytes, start, skipped) = read_from(path, from, LIVE)?;
    let cut = if skipped {
        // Starts at a whole line.
        bytes.iter().position(|b| *b == b'\n').map_or(0, |i| i + 1)
    } else {
        0
    };
    let (lines, used) = output::parse(&bytes[cut..], complete);
    Ok(Console {
        lines,
        next: start + (cut + used) as u64,
        skipped,
    })
}

impl Launcher {
    fn clean(&self, lines: &mut [Line]) {
        for line in lines {
            line.text = self.redactor.clean(&line.text);
        }
    }

    /// Output of the current game, or of the last one, from the position `from`.
    ///
    /// # Errors
    /// Unknown instance or I/O errors.
    pub async fn console(&self, id: &str, from: u64) -> Result<Console, AppError> {
        self.store.get(id)?;
        let path = self.dirs.run(id)?.join("game.log");
        let complete = !crate::lock(&self.active).contains_key(id);
        let mut console = blocking(move || console(&path, from, complete)).await?;
        self.clean(&mut console.lines);
        Ok(console)
    }

    /// Logs and crash reports that the game keeps, newest first.
    ///
    /// # Errors
    /// Unknown instance.
    pub fn logs(&self, id: &str) -> Result<Vec<LogFile>, AppError> {
        self.store.get(id)?;
        let dir = self.dirs.instance(id)?;
        let mut found = files(&dir, LogKind::Log);
        found.extend(files(&dir, LogKind::CrashReport));
        found.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
        Ok(found)
    }

    /// Lines of one of the files listed by [`Self::logs`].
    ///
    /// # Errors
    /// Unknown file or I/O errors.
    pub async fn read_log(
        &self,
        id: &str,
        kind: LogKind,
        name: &str,
    ) -> Result<Vec<Line>, AppError> {
        self.store.get(id)?;
        let dir = self.dirs.instance(id)?;
        if !files(&dir, kind).iter().any(|f| f.name == name) {
            return Err(AppError::NotFound(format!("log {name}")));
        }
        let path: PathBuf = safe_join(&dir.join(kind.folder()), name)?;
        let mut lines = blocking(move || {
            let bytes = if path.extension().is_some_and(|e| e == "gz") {
                let mut bytes = Vec::new();
                GzDecoder::new(fs::File::open(&path)?)
                    .take(STORED)
                    .read_to_end(&mut bytes)?;
                bytes
            } else {
                read_from(&path, 0, STORED)?.0
            };
            Ok(output::parse(&bytes, true).0)
        })
        .await?;
        self.clean(&mut lines);
        Ok(lines)
    }

    /// Looks for the reason in the output and in the crash report.
    pub(crate) fn explain(&self, id: &str, since: u64, code: Option<i32>) -> Option<Crash> {
        let path = self.dirs.run(id).ok()?.join("game.log");
        let lines = console(&path, 0, true).ok()?.lines;
        let text: Vec<String> = lines.into_iter().map(|l| l.text).collect();
        let report = files(&self.dirs.instance(id).ok()?, LogKind::CrashReport)
            .into_iter()
            .filter(|f| f.modified >= since)
            .max_by_key(|f| f.modified)
            .map(|f| f.name);
        Some(Crash {
            cause: crash::explain(&text.join("\n")),
            report,
            code,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continues_where_it_was_and_notices_a_new_game() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.log");
        assert_eq!(console(&path, 0, false).unwrap().next, 0);
        fs::write(&path, "one\ntwo\nthr").unwrap();
        let first = console(&path, 0, false).unwrap();
        assert_eq!(first.lines.len(), 2);
        fs::write(&path, "one\ntwo\nthree\n").unwrap();
        let second = console(&path, first.next, false).unwrap();
        assert_eq!(second.lines[0].text, "three");
        fs::write(&path, "new\n").unwrap();
        let third = console(&path, second.next, false).unwrap();
        assert_eq!(third.lines[0].text, "new");
    }

    #[test]
    fn long_output_starts_at_a_whole_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.log");
        let line = "0123456789".repeat(10) + "\n";
        fs::write(&path, line.repeat(30_000)).unwrap();
        let console = console(&path, 0, false).unwrap();
        assert!(console.skipped);
        assert_eq!(console.next, 30_000 * 101);
        assert_eq!(console.lines[0].text.len(), 100);
    }

    #[test]
    fn lists_only_logs() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("logs/telemetry")).unwrap();
        for name in ["latest.log", "2026-12-29-1.log.gz", "notes.md"] {
            fs::write(dir.path().join("logs").join(name), "x").unwrap();
        }
        assert_eq!(files(dir.path(), LogKind::Log).len(), 2);
        assert!(files(dir.path(), LogKind::CrashReport).is_empty());
    }
}
