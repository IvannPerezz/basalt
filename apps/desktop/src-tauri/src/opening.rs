//! Files and links that the system asks the app to open.
//!
//! They only decide what is shown. Installing anything always needs the user to accept it.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use basalt_core::identity;
use basalt_launcher::{PlayTarget, read_shortcut};
use serde::Serialize;
use tauri::{AppHandle, Manager, Url};
use tauri_specta::Event as _;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Opening {
    /// Modpack file.
    Pack(PathBuf),
    /// Project of Modrinth: `basalt://modrinth/<project>`.
    Project(String),
    /// A shortcut of ours. Links cannot ask for it.
    Play {
        instance: String,
        target: Option<PlayTarget>,
    },
}

/// There is something to open. The window asks for it, because it may not be ready yet.
#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct OpeningArrived;

#[derive(Default)]
pub struct Waiting(Mutex<Option<Opening>>);

impl Waiting {
    pub fn take(&self) -> Option<Opening> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

fn read_link(url: &Url) -> Option<Opening> {
    if url.scheme() != identity::DEEP_LINK_SCHEME || url.host_str() != Some("modrinth") {
        return None;
    }
    let id = url.path().trim_matches('/');
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let valid = (1..=64).contains(&id.len()) && id.chars().all(plain);
    valid.then(|| Opening::Project(id.into()))
}

fn read_file(path: &Path) -> Option<Opening> {
    let is_pack = path.extension()?.eq_ignore_ascii_case("mrpack");
    (is_pack && path.is_file()).then(|| Opening::Pack(path.into()))
}

/// Reads the arguments of the app, without its own name. `folder` is where it was started.
pub fn from_arguments(arguments: &[String], folder: &Path) -> Option<Opening> {
    if let Some((instance, target)) = read_shortcut(arguments) {
        return Some(Opening::Play { instance, target });
    }
    arguments
        .iter()
        .find_map(|one| read_file(&folder.join(one)).or_else(|| read_link(&Url::parse(one).ok()?)))
}

/// What macOS sends instead of arguments.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn from_urls(urls: &[Url]) -> Option<Opening> {
    urls.iter().find_map(|url| match url.to_file_path() {
        Ok(path) if url.scheme() == "file" => read_file(&path),
        _ => read_link(url),
    })
}

pub fn receive(app: &AppHandle, opening: Option<Opening>) {
    let Some(opening) = opening else { return };
    let waiting = app.state::<Waiting>();
    *waiting.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(opening);
    // Without a window, it asks when it opens.
    if let Err(error) = OpeningArrived.emit(app) {
        tracing::warn!(%error, "event not sent");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Option<Opening> {
        from_arguments(&[text.into()], Path::new("."))
    }

    #[test]
    fn links_only_lead_to_projects() {
        let scheme = identity::DEEP_LINK_SCHEME;
        assert_eq!(
            link(&format!("{scheme}://modrinth/sodium")),
            Some(Opening::Project("sodium".into()))
        );
        for bad in [
            format!("{scheme}://play/a"),
            format!("{scheme}://modrinth/"),
            format!("{scheme}://modrinth/a/b"),
            format!("{scheme}://modrinth/..%2Fa"),
            format!("{scheme}://install/sodium"),
            "modrinth://mod/sodium".into(),
            "https://modrinth.com/mod/sodium".into(),
            "--flag".into(),
        ] {
            assert_eq!(link(&bad), None, "{bad}");
        }
    }

    #[test]
    fn only_files_of_modpacks_that_exist() {
        let folder = std::env::temp_dir().join(format!("opening-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("pack ñ.MRPACK");
        std::fs::write(&file, "").unwrap();
        std::fs::write(folder.join("a.jar"), "").unwrap();
        let read = |name: &str| from_arguments(&[name.into()], &folder);
        assert_eq!(read("pack ñ.MRPACK"), Some(Opening::Pack(file.clone())));
        assert_eq!(
            read(file.to_str().unwrap()),
            Some(Opening::Pack(file.clone()))
        );
        assert_eq!(read("a.jar"), None);
        assert_eq!(read("gone.mrpack"), None);
        let url = Url::from_file_path(&file).unwrap();
        assert_eq!(from_urls(&[url]), Some(Opening::Pack(file)));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
