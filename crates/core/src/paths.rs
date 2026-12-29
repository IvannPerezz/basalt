//! Data directories and the only helper allowed to join untrusted relative paths.

use std::path::{Path, PathBuf};

use crate::{error::AppError, identity};

/// Joins an untrusted relative path to `base`.
///
/// The rules are the same on every platform, so a pack that is rejected on Windows is rejected
/// everywhere. Both `/` and `\` count as separators.
///
/// # Errors
/// Rejects absolute paths, `..`, drive letters, alternate data streams, characters Windows
/// forbids, reserved device names and components ending in a dot or space.
pub fn safe_join(base: &Path, untrusted: &str) -> Result<PathBuf, AppError> {
    let reject = |why| {
        Err(AppError::UnsafePath(format!(
            "{why}: {}",
            untrusted.escape_debug()
        )))
    };
    let trimmed = untrusted.strip_suffix(['/', '\\']).unwrap_or(untrusted);
    if trimmed.is_empty() {
        return reject("empty path");
    }
    let mut path = base.to_path_buf();
    for part in trimmed.split(['/', '\\']) {
        if part == "." {
            continue;
        }
        if part.is_empty() {
            return reject("absolute path or empty component");
        }
        if part == ".." {
            return reject("path leaves its folder");
        }
        if part
            .chars()
            .any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        {
            return reject("forbidden character");
        }
        if part.ends_with(['.', ' ']) {
            return reject("component ends in a dot or space");
        }
        if is_reserved(part) {
            return reject("reserved name");
        }
        path.push(part);
    }
    Ok(path)
}

fn is_reserved(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or(component).trim_end();
    let upper = stem.to_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = upper.chars();
    let prefix: String = chars.by_ref().take(3).collect();
    matches!(prefix.as_str(), "COM" | "LPT")
        && matches!(
            (chars.next(), chars.next()),
            (Some('1'..='9' | '¹' | '²' | '³'), None)
        )
}

/// Folder layout shared by all instances.
#[derive(Debug, Clone)]
pub struct DataDirs {
    root: PathBuf,
}

impl DataDirs {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Per-machine location: `%LOCALAPPDATA%\Basalt` on Windows and its equivalent elsewhere.
    ///
    /// # Errors
    /// Fails if the system does not report a data folder for the current user.
    pub fn default_location() -> Result<Self, AppError> {
        let base = dirs::data_local_dir()
            .ok_or_else(|| AppError::Internal("the system has no user data folder".into()))?;
        Ok(Self::new(base.join(identity::NAME)))
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
    #[must_use]
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    #[must_use]
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    #[must_use]
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }
    #[must_use]
    pub fn java(&self) -> PathBuf {
        self.root.join("java")
    }
    /// Metadata that can be downloaded again at any time.
    #[must_use]
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }

    /// Game directory of an instance.
    ///
    /// # Errors
    /// Fails if `id` is not a safe folder name.
    pub fn instance(&self, id: &str) -> Result<PathBuf, AppError> {
        single_component(&self.root.join("instances"), id)
    }

    /// Files that a change of the content of an instance took away, to be able to undo it.
    ///
    /// # Errors
    /// Fails if `id` is not a safe folder name.
    pub fn previous(&self, id: &str) -> Result<PathBuf, AppError> {
        single_component(&self.root.join("previous"), id)
    }

    /// Files generated for running an instance (natives, argument file), outside its game folder.
    ///
    /// # Errors
    /// Fails if `id` is not a safe folder name.
    pub fn run(&self, id: &str) -> Result<PathBuf, AppError> {
        single_component(&self.root.join("run"), id)
    }
}

fn single_component(base: &Path, id: &str) -> Result<PathBuf, AppError> {
    if id.contains(['/', '\\']) || id == "." {
        return Err(AppError::UnsafePath(format!(
            "not a folder name: {}",
            id.escape_debug()
        )));
    }
    safe_join(base, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ordinary_paths() {
        let base = Path::new("base");
        for ok in [
            "mods/sodium.jar",
            "config\\a b.json",
            "./a",
            "dir/",
            "común/ñ.txt",
            "a..b",
            ".hidden",
            "COM10",
            "console",
        ] {
            let joined = safe_join(base, ok).unwrap();
            assert!(joined.starts_with(base), "{ok}");
        }
        assert_eq!(
            safe_join(base, "a/b").unwrap(),
            Path::new("base").join("a").join("b")
        );
    }

    #[test]
    fn rejects_hostile_paths() {
        for bad in [
            "",
            "/",
            "/etc/passwd",
            "\\\\server\\share",
            "C:\\x",
            "c:x",
            "../x",
            "a/../../x",
            "a\\..\\x",
            "a//b",
            "file.txt:stream",
            "NUL",
            "nul.txt",
            "a/CON",
            "com1.log",
            "LPT¹",
            "x.",
            "x ",
            "...",
            "a\0b",
            "a\nb",
            "a?",
            "a*",
            "a|b",
        ] {
            assert!(
                matches!(
                    safe_join(Path::new("base"), bad),
                    Err(AppError::UnsafePath(_))
                ),
                "{bad:?} was accepted"
            );
        }
    }

    #[test]
    fn instance_ids_are_single_folders() {
        let dirs = DataDirs::new("root".into());
        assert!(dirs.instance("my pack").is_ok());
        for bad in ["a/b", "..", ".", ""] {
            assert!(dirs.instance(bad).is_err(), "{bad:?}");
        }
    }
}
