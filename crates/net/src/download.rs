use std::{
    collections::HashSet,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use basalt_core::error::AppError;
use futures::{StreamExt, TryStreamExt};
use reqwest::{
    StatusCode,
    header::{CONTENT_RANGE, RANGE},
};
use tokio::{fs, io::AsyncWriteExt};
use tokio_util::sync::CancellationToken;

use crate::{
    Client, Hash,
    client::{Failure, network_error},
    hash::hash_into,
};

#[derive(Debug, Clone)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    /// With a hash it is only an estimate: some modpacks announce wrong sizes, and the hash is
    /// what proves that the file is the right one.
    pub size: Option<u64>,
    /// `None` when the source publishes no digest; such files cannot be verified or resumed.
    pub hash: Option<Hash>,
}

/// How to decide whether a file that already exists is good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    /// Compare sizes. Files are only put in place after checking their hash, so this is enough
    /// unless something else modified them.
    Size,
    /// Read every file and compare hashes. Used to repair.
    Hash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub downloaded: usize,
    pub bytes: u64,
    pub reused: usize,
}

impl Download {
    /// Where a response that never ends is stopped.
    fn limit(&self) -> Option<u64> {
        let size = self.size?;
        Some(match self.hash {
            Some(_) => size + size / 8 + 65_536,
            None => size,
        })
    }
}

impl Summary {
    /// Accumulates the result of another batch.
    pub fn add(&mut self, other: Self) {
        self.downloaded += other.downloaded;
        self.bytes += other.bytes;
        self.reused += other.reused;
    }
}

impl Client {
    /// Downloads every file that is missing or damaged.
    ///
    /// Each file is written to a temporary name and renamed once verified, so a visible file is
    /// always complete. `progress` receives the bytes done and the total known so far.
    ///
    /// # Errors
    /// Returns the first error and stops the remaining downloads. Finished files stay.
    pub async fn download_all(
        &self,
        files: Vec<Download>,
        verify: Verify,
        cancel: &CancellationToken,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> Result<Summary, AppError> {
        let (missing, reused) = tokio::task::spawn_blocking(move || pending(files, verify))
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
        let total = missing.iter().filter_map(|d| d.size).sum();
        check_space(&missing, total)?;

        let done = AtomicU64::new(0);
        let report = |delta: u64| {
            let now = done.fetch_add(delta, Ordering::Relaxed) + delta;
            progress(now, total.max(now));
        };
        let bytes = AtomicU64::new(0);
        // Dropping the stream on the first error drops, and so cancels, the other downloads.
        futures::stream::iter(missing.iter().map(Ok))
            .try_for_each_concurrent(self.concurrency(), |file| {
                let (report, bytes) = (&report, &bytes);
                async move {
                    let size = self.download(file, cancel, report).await?;
                    bytes.fetch_add(size, Ordering::Relaxed);
                    Ok::<_, AppError>(())
                }
            })
            .await?;
        Ok(Summary {
            downloaded: missing.len(),
            bytes: bytes.into_inner(),
            reused,
        })
    }

    async fn download(
        &self,
        file: &Download,
        cancel: &CancellationToken,
        report: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, AppError> {
        if let Some(parent) = file.path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let mut part = file.path.clone().into_os_string();
        part.push(".part");
        let part = PathBuf::from(part);
        // Bytes of this file already counted, so that retries do not count them twice.
        let counted = AtomicU64::new(0);
        let size = self
            .retry(cancel, || self.attempt(file, &part, &counted, report))
            .await?;
        rename(&part, &file.path).await?;
        Ok(size)
    }

    async fn attempt(
        &self,
        file: &Download,
        part: &Path,
        counted: &AtomicU64,
        report: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, Failure> {
        // Resuming is only safe when the final hash proves both halves belong together.
        let mut have = match &file.hash {
            Some(_) => fs::metadata(part).await.map_or(0, |m| m.len()),
            None => 0,
        };
        if file.size.is_some_and(|size| have >= size) {
            have = 0;
        }

        let mut request = self.http.get(&file.url);
        if have > 0 {
            request = request.header(RANGE, format!("bytes={have}-"));
        }
        let response = match self.send(request).await {
            Ok(response) => response,
            Err(failure) => {
                // The server may reject the range itself: start over next time.
                if have > 0 {
                    let _ = fs::remove_file(part).await;
                }
                return Err(failure);
            }
        };
        let resumed = have > 0
            && response.status() == StatusCode::PARTIAL_CONTENT
            && response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&format!("bytes {have}-")));
        if !resumed {
            have = 0;
        }

        let mut hasher = file.hash.as_ref().map(Hash::hasher);
        if resumed && let Some(mut partial) = hasher.take() {
            let path = part.to_owned();
            hasher = Some(
                tokio::task::spawn_blocking(move || {
                    hash_into(&mut partial, &path).map(|()| partial)
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))??,
            );
        }
        let mut out = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(part)
            .await?;

        let mut size = have;
        let count = |size: u64| {
            let before = counted.fetch_max(size, Ordering::Relaxed);
            if size > before {
                report(size - before);
            }
        };
        count(size);
        let mut body = response.bytes_stream();
        while let Some(chunk) = body.next().await {
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(error) => {
                    // Keep what arrived, so the next attempt continues from here.
                    out.flush().await?;
                    return Err(network_error(error).into());
                }
            };
            size += chunk.len() as u64;
            if file.limit().is_some_and(|limit| size > limit) {
                drop(out);
                fs::remove_file(part).await?;
                return Err(wrong_size(file, size).into());
            }
            if let Some(hasher) = &mut hasher {
                hasher.update(&chunk);
            }
            out.write_all(&chunk).await?;
            count(size);
        }
        out.flush().await?;
        drop(out);

        let (Some(hash), Some(hasher)) = (&file.hash, hasher) else {
            return match file.size {
                Some(expected) if size != expected => Err(wrong_size(file, size).into()),
                _ => Ok(size),
            };
        };
        let actual = hasher.finish();
        if !hash.matches(&actual) {
            if file.size.is_some_and(|expected| size < expected) {
                // It was cut, so the next attempt continues from here.
                return Err(wrong_size(file, size).into());
            }
            fs::remove_file(part).await?;
            return Err(AppError::HashMismatch {
                file: file_name(&file.path),
                expected: hash.expected().to_owned(),
                actual,
            }
            .into());
        }
        Ok(size)
    }
}

/// Files that need downloading, without repeated destinations, and how many are already good.
fn pending(files: Vec<Download>, verify: Verify) -> Result<(Vec<Download>, usize), AppError> {
    let mut seen = HashSet::new();
    let mut missing = Vec::new();
    for file in files {
        if seen.insert(file.path.clone()) && !is_good(&file, verify)? {
            missing.push(file);
        }
    }
    let reused = seen.len() - missing.len();
    Ok((missing, reused))
}

fn is_good(file: &Download, verify: Verify) -> std::io::Result<bool> {
    let meta = match std::fs::metadata(&file.path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if file.size.is_some_and(|size| size != meta.len()) {
        return Ok(false);
    }
    match &file.hash {
        Some(hash) if verify == Verify::Hash || file.size.is_none() => hash.verify_file(&file.path),
        _ => Ok(true),
    }
}

fn check_space(files: &[Download], needed: u64) -> Result<(), AppError> {
    let Some(folder) = files
        .first()
        .and_then(|f| f.path.ancestors().skip(1).find(|p| p.is_dir()))
    else {
        return Ok(());
    };
    let available = fs4::available_space(folder)?;
    if needed > available {
        return Err(AppError::DiskFull { needed, available });
    }
    Ok(())
}

/// Antivirus software can briefly lock new files on Windows, so retry before giving up.
async fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to).await {
            Err(e) if e.kind() == ErrorKind::PermissionDenied && tries < 10 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(50 * tries)).await;
            }
            result => return result,
        }
    }
}

fn wrong_size(file: &Download, got: u64) -> AppError {
    AppError::Network {
        message: format!(
            "{}: received {got} bytes, expected {}",
            file_name(&file.path),
            file.size.unwrap_or_default()
        ),
        retryable: true,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
