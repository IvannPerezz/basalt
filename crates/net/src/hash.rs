use std::{fs::File, io::Read, path::Path};

use sha1::Digest;

/// Expected digest of a file, as lowercase hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hash {
    Sha1(String),
    Sha256(String),
    Sha512(String),
}

impl Hash {
    pub(crate) fn expected(&self) -> &str {
        match self {
            Self::Sha1(h) | Self::Sha256(h) | Self::Sha512(h) => h,
        }
    }

    pub(crate) fn hasher(&self) -> Hasher {
        match self {
            Self::Sha1(_) => Hasher::Sha1(sha1::Sha1::new()),
            Self::Sha256(_) => Hasher::Sha256(sha2::Sha256::new()),
            Self::Sha512(_) => Hasher::Sha512(sha2::Sha512::new()),
        }
    }

    pub(crate) fn matches(&self, actual: &str) -> bool {
        self.expected().eq_ignore_ascii_case(actual)
    }

    /// Whether the file on disk has this digest.
    ///
    /// # Errors
    /// Returns the I/O error if the file cannot be read.
    pub fn verify_file(&self, path: &Path) -> std::io::Result<bool> {
        let mut hasher = self.hasher();
        hash_into(&mut hasher, path)?;
        Ok(self.matches(&hasher.finish()))
    }
}

/// SHA-1 of a file, as lowercase hexadecimal.
///
/// # Errors
/// Returns the I/O error if the file cannot be read.
pub fn sha1_file(path: &Path) -> std::io::Result<String> {
    let mut hasher = Hasher::Sha1(sha1::Sha1::new());
    hash_into(&mut hasher, path)?;
    Ok(hasher.finish())
}

pub(crate) fn hash_into(hasher: &mut Hasher, path: &Path) -> std::io::Result<()> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0; 1 << 17];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        hasher.update(&buffer[..n]);
    }
}

pub(crate) enum Hasher {
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
}

impl Hasher {
    pub(crate) fn update(&mut self, data: &[u8]) {
        match self {
            Self::Sha1(h) => h.update(data),
            Self::Sha256(h) => h.update(data),
            Self::Sha512(h) => h.update(data),
        }
    }

    pub(crate) fn finish(self) -> String {
        match self {
            Self::Sha1(h) => hex::encode(h.finalize()),
            Self::Sha256(h) => hex::encode(h.finalize()),
            Self::Sha512(h) => hex::encode(h.finalize()),
        }
    }
}
