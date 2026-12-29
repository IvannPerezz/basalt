//! Extraction of untrusted archives.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use flate2::read::GzDecoder;

use crate::{error::AppError, paths::safe_join};

/// Bounds that stop zip bombs.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub total_bytes: u64,
    /// Maximum uncompressed/compressed ratio, checked for entries above 1 MiB.
    pub ratio: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            entries: 100_000,
            total_bytes: 8 << 30,
            ratio: 200,
        }
    }
}

/// Extracts a ZIP file into `dest`. `keep` receives each entry name and decides whether to
/// extract it. Existing files are overwritten.
///
/// # Errors
/// Fails on unsafe paths, symlinks, exceeded limits, corrupt data or I/O errors.
pub fn extract_zip(
    archive: &Path,
    dest: &Path,
    limits: Limits,
    keep: impl Fn(&str) -> bool,
) -> Result<(), AppError> {
    let mut zip = zip::ZipArchive::new(File::open(archive)?).map_err(corrupt)?;
    if zip.len() > limits.entries {
        return Err(too_big());
    }
    let mut left = limits.total_bytes;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(corrupt)?;
        let name = entry.name().map_err(corrupt)?.into_owned();
        if !keep(&name) {
            continue;
        }
        let path = safe_join(dest, &name)?;
        if entry.is_symlink() {
            return Err(AppError::UnsafePath(format!("symlink in archive: {name}")));
        }
        if entry.is_dir() {
            fs::create_dir_all(path)?;
            continue;
        }
        let budget = budget(entry.compressed_size(), limits, left);
        left -= write_entry(entry, &path, budget)?;
    }
    Ok(())
}

/// Reads the files of a ZIP without extracting them. `keep` receives each entry name and decides
/// whether to read it. A file that is not read to its end is not checked.
///
/// # Errors
/// Fails on symlinks, exceeded limits, corrupt data, I/O errors or the ones of `visit`.
pub fn read_zip(
    archive: &Path,
    limits: Limits,
    keep: impl Fn(&str) -> bool,
    mut visit: impl FnMut(&str, &mut dyn Read) -> Result<(), AppError>,
) -> Result<(), AppError> {
    let mut zip = zip::ZipArchive::new(File::open(archive)?).map_err(corrupt)?;
    if zip.len() > limits.entries {
        return Err(too_big());
    }
    let mut left = limits.total_bytes;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(corrupt)?;
        let name = entry.name().map_err(corrupt)?.into_owned();
        if !keep(&name) || entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            return Err(AppError::UnsafePath(format!("symlink in archive: {name}")));
        }
        let budget = budget(entry.compressed_size(), limits, left);
        // Declared sizes can lie, so count the bytes actually produced.
        let mut reader = entry.take(budget.saturating_add(1));
        visit(&name, &mut reader)?;
        let read = budget.saturating_add(1) - reader.limit();
        if read > budget {
            return Err(too_big());
        }
        left -= read;
    }
    Ok(())
}

fn budget(compressed: u64, limits: Limits, left: u64) -> u64 {
    compressed
        .saturating_mul(limits.ratio)
        .max(1 << 20)
        .min(left)
}

/// Extracts a `.tar.gz` into `dest`. Links and special files are skipped.
///
/// # Errors
/// Fails on unsafe paths, exceeded limits, corrupt data or I/O errors.
pub fn extract_tar_gz(archive: &Path, dest: &Path, limits: Limits) -> Result<(), AppError> {
    let mut tar = tar::Archive::new(GzDecoder::new(File::open(archive)?));
    let mut left = limits.total_bytes;
    for (index, entry) in tar.entries()?.enumerate() {
        if index >= limits.entries {
            return Err(too_big());
        }
        let entry = entry?;
        let raw = entry.path_bytes().into_owned();
        let name = String::from_utf8(raw).map_err(corrupt)?;
        let path = safe_join(dest, &name)?;
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(path)?;
        } else if kind.is_file() {
            #[cfg(unix)]
            let mode = entry.header().mode()?;
            left -= write_entry(entry, &path, left)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(mode & 0o755))?;
            }
        } else {
            tracing::debug!(name, "skipped link or special file");
        }
    }
    Ok(())
}

fn write_entry(entry: impl Read, path: &Path, budget: u64) -> Result<u64, AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // Declared sizes can lie, so count the bytes actually produced.
    let mut reader = entry.take(budget.saturating_add(1));
    let written = io::copy(&mut reader, &mut File::create(path)?)?;
    if written > budget {
        fs::remove_file(path)?;
        return Err(too_big());
    }
    Ok(written)
}

fn corrupt(error: impl std::fmt::Display) -> AppError {
    AppError::InvalidData(format!("corrupt archive: {error}"))
}

fn too_big() -> AppError {
    AppError::InvalidData("archive exceeds the extraction limits".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zip_with(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = zip::ZipWriter::new(file.reopen().unwrap());
        for (name, data) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        file
    }

    #[test]
    fn extracts_only_the_wanted_entries() {
        let zip = zip_with(&[("lib/a.dll", b"a"), ("META-INF/MANIFEST.MF", b"m")]);
        let dir = tempfile::tempdir().unwrap();
        extract_zip(zip.path(), dir.path(), Limits::default(), |n| {
            !n.starts_with("META-INF/")
        })
        .unwrap();
        assert_eq!(fs::read(dir.path().join("lib/a.dll")).unwrap(), b"a");
        assert!(!dir.path().join("META-INF").exists());
    }

    #[test]
    fn rejects_paths_that_escape() {
        let zip = zip_with(&[("../evil.txt", b"x")]);
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let result = extract_zip(zip.path(), &out, Limits::default(), |_| true);
        assert!(matches!(result, Err(AppError::UnsafePath(_))));
        assert!(!dir.path().join("evil.txt").exists());
    }

    #[test]
    fn rejects_symlinks() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = zip::ZipWriter::new(file.reopen().unwrap());
        zip.add_symlink("link", "/etc/passwd", SimpleFileOptions::default())
            .unwrap();
        zip.finish().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let result = extract_zip(file.path(), dir.path(), Limits::default(), |_| true);
        assert!(matches!(result, Err(AppError::UnsafePath(_))));
    }

    #[test]
    fn stops_zip_bombs() {
        let zip = zip_with(&[("zeros", &vec![0; 8 << 20])]);
        let dir = tempfile::tempdir().unwrap();
        let result = extract_zip(zip.path(), dir.path(), Limits::default(), |_| true);
        assert!(matches!(result, Err(AppError::InvalidData(_))));
        assert!(!dir.path().join("zeros").exists());

        let read = |limits| {
            read_zip(
                zip.path(),
                limits,
                |_| true,
                |_, reader| {
                    io::copy(reader, &mut io::sink())?;
                    Ok(())
                },
            )
        };
        assert!(matches!(
            read(Limits::default()),
            Err(AppError::InvalidData(_))
        ));
        let ratio = Limits {
            ratio: 100_000,
            ..Limits::default()
        };
        assert!(read(ratio).is_ok());

        let few = Limits {
            entries: 1,
            ..Limits::default()
        };
        let zip = zip_with(&[("a", b""), ("b", b"")]);
        assert!(extract_zip(zip.path(), dir.path(), few, |_| true).is_err());
    }

    #[test]
    fn tar_extracts_files_and_skips_links() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let gz =
            flate2::write::GzEncoder::new(file.reopen().unwrap(), flate2::Compression::default());
        let mut tar = tar::Builder::new(gz);
        let mut header = tar::Header::new_gnu();
        header.set_size(2);
        header.set_mode(0o755);
        tar.append_data(&mut header, "jdk-21/bin/java", &b"ok"[..])
            .unwrap();
        let mut link = tar::Header::new_gnu();
        link.set_entry_type(tar::EntryType::Symlink);
        link.set_size(0);
        tar.append_link(&mut link, "jdk-21/evil", "/etc/passwd")
            .unwrap();
        tar.into_inner().unwrap().finish().unwrap();

        let dir = tempfile::tempdir().unwrap();
        extract_tar_gz(file.path(), dir.path(), Limits::default()).unwrap();
        assert_eq!(fs::read(dir.path().join("jdk-21/bin/java")).unwrap(), b"ok");
        assert!(!dir.path().join("jdk-21/evil").exists());
    }
}
