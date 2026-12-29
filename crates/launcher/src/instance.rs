//! What an instance is, and how the UI sees it.

use std::{io::Cursor, path::Path};

use basalt_core::{error::AppError, paths::DataDirs, task::TaskId};
use basalt_loaders::Loader;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

use crate::{Crash, PackLink, settings::GameOptions};

const ICON_SIDE: u32 = 256;
const ICON_BYTES: usize = 256 * 1024;
const DATA_URL: &str = "data:image/png;base64,";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LoaderVersionId {
    pub kind: Loader,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Instance {
    /// Name of its folder. It never changes.
    pub id: String,
    pub name: String,
    /// PNG.
    pub icon: Option<Vec<u8>>,
    pub group: Option<String>,
    pub game: String,
    pub loader: Option<LoaderVersionId>,
    pub options: GameOptions,
    pub installed: bool,
    pub created_at: u64,
    pub last_played: Option<u64>,
    pub played_seconds: u64,
    pub crash: Option<Crash>,
    pub pack: Option<PackLink>,
}

/// What the user fills in to create an instance.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct NewInstance {
    pub name: String,
    /// PNG as a `data:` address.
    pub icon: Option<String>,
    pub game: String,
    pub loader: Option<LoaderVersionId>,
}

/// What the user can change later.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct InstanceEdit {
    pub name: String,
    pub icon: Option<String>,
    pub group: Option<String>,
    pub options: GameOptions,
}

/// What an instance is doing now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Activity {
    Installing {
        task: TaskId,
    },
    /// Checks the files, which are downloaded again if they are missing, and opens the game.
    Starting {
        task: TaskId,
    },
    Running {
        /// Unix time in seconds.
        since: u64,
        /// The account could not be checked: only single player will work.
        offline: bool,
        /// Translated from x64 on Apple silicon, which is slower.
        rosetta: bool,
    },
}

/// Instance as the UI sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct InstanceView {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub group: Option<String>,
    pub game: String,
    pub loader: Option<LoaderVersionId>,
    pub options: GameOptions,
    pub installed: bool,
    pub created_at: u64,
    pub last_played: Option<u64>,
    pub played_seconds: u64,
    /// Why it closed on its own the last time.
    pub crash: Option<Crash>,
    pub activity: Option<Activity>,
    pub pack: Option<PackLink>,
}

impl Instance {
    pub fn view(self, activity: Option<Activity>) -> InstanceView {
        InstanceView {
            id: self.id,
            name: self.name,
            icon: self
                .icon
                .map(|png| format!("{DATA_URL}{}", STANDARD.encode(png))),
            group: self.group,
            game: self.game,
            loader: self.loader,
            options: self.options,
            installed: self.installed,
            created_at: self.created_at,
            last_played: self.last_played,
            played_seconds: self.played_seconds,
            crash: self.crash,
            activity,
            pack: self.pack,
        }
    }
}

pub(crate) fn clean_name(name: &str) -> Result<String, AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(AppError::InvalidInput(format!("name {name:?}")));
    }
    Ok(name.into())
}

pub(crate) fn clean_group(group: Option<String>) -> Result<Option<String>, AppError> {
    group
        .filter(|group| !group.trim().is_empty())
        .map(|group| clean_name(&group))
        .transpose()
}

/// Accepts small PNG pictures, which is what the UI makes from any other.
pub(crate) fn decode_icon(icon: Option<&str>) -> Result<Option<Vec<u8>>, AppError> {
    let Some(icon) = icon else { return Ok(None) };
    let invalid = || AppError::InvalidInput("the icon is not a small PNG".into());
    let text = icon.strip_prefix(DATA_URL).ok_or_else(invalid)?;
    if text.len() > ICON_BYTES * 4 / 3 + 4 {
        return Err(invalid());
    }
    let bytes = STANDARD.decode(text).map_err(|_| invalid())?;
    let reader = png::Decoder::new(Cursor::new(&bytes))
        .read_info()
        .map_err(|_| invalid())?;
    if reader.info().width > ICON_SIDE || reader.info().height > ICON_SIDE {
        return Err(invalid());
    }
    Ok(Some(bytes))
}

/// Folder name for a new instance. Only plain letters: Java cannot open every other character.
pub(crate) fn new_id(name: &str, dirs: &DataDirs) -> Result<String, AppError> {
    let mut base = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            base.push(c.to_ascii_lowercase());
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    base.truncate(40);
    let base = match base.trim_end_matches('-') {
        "" => "instance",
        base => base,
    };
    let free = |path: Result<std::path::PathBuf, AppError>| {
        path.is_ok_and(|p| Path::symlink_metadata(&p).is_err())
    };
    (1..10_000)
        .map(|n| {
            if n == 1 {
                base.to_owned()
            } else {
                format!("{base}-{n}")
            }
        })
        // Windows reserves some names, such as `con`.
        .find(|id| free(dirs.instance(id)) && free(dirs.run(id)))
        .ok_or_else(|| AppError::Internal("no free folder name".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_plain_and_unique() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = DataDirs::new(dir.path().into());
        for (name, id) in [
            ("Survival con Ñoños!", "survival-con-o-os"),
            ("🌲", "instance"),
            ("../..", "instance"),
            ("con", "con-2"),
        ] {
            assert_eq!(new_id(name, &dirs).unwrap(), id);
        }
        std::fs::create_dir_all(dirs.instance("a").unwrap()).unwrap();
        assert_eq!(new_id("A", &dirs).unwrap(), "a-2");
    }

    #[test]
    fn only_small_png_icons_are_accepted() {
        let png = |side: u32| {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, side, side);
            encoder.set_color(png::ColorType::Grayscale);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&vec![0; (side * side) as usize])
                .unwrap();
            writer.finish().unwrap();
            format!("{DATA_URL}{}", STANDARD.encode(bytes))
        };
        assert!(decode_icon(Some(&png(96))).unwrap().is_some());
        assert!(decode_icon(None).unwrap().is_none());
        assert!(decode_icon(Some(&png(300))).is_err());
        assert!(decode_icon(Some("data:image/png;base64,PHN2Zz4=")).is_err());
        assert!(decode_icon(Some("https://example.com/a.png")).is_err());
    }

    #[test]
    fn names_are_trimmed_and_limited() {
        assert_eq!(clean_name("  a b ").unwrap(), "a b");
        assert!(clean_name("  ").is_err());
        assert!(clean_name(&"a".repeat(65)).is_err());
        assert_eq!(clean_group(Some(" ".into())).unwrap(), None);
    }
}
