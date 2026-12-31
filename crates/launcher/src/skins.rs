//! Skins that the user keeps, and the ones of the accounts.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use basalt_auth::{Look, LookChange, SkinVariant, read_skin};
use basalt_core::{
    archive::{Limits, read_zip},
    error::AppError,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    Launcher, blocking, now,
    store::{SkinRow, WornRow},
};

/// Much more than what 64×64 pixels need.
const MAX_FILE: u64 = 1 << 20;
const MAX_NAME: usize = 64;
const DATA_URL: &str = "data:image/png;base64,";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SavedSkin {
    pub id: u32,
    pub name: String,
    pub variant: SkinVariant,
    /// `data:` address of a PNG of 64×64.
    pub texture: String,
    pub favorite: bool,
    pub group: Option<String>,
    pub cape: OutfitCape,
}

/// What happens with the cape when a skin is put on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutfitCape {
    /// The one that the account has on stays.
    #[default]
    Keep,
    None,
    Wear {
        id: Uuid,
    },
}

/// What the user writes about a skin.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SkinDetails {
    pub name: String,
    pub variant: SkinVariant,
    pub favorite: bool,
    pub group: Option<String>,
    pub cape: OutfitCape,
}

/// A skin that an account had on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct WornSkin {
    pub variant: SkinVariant,
    pub texture: String,
    /// Unix time in seconds.
    pub at: u64,
}

/// A skin of a file, before keeping it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SkinFile {
    pub name: String,
    /// What it seems to be.
    pub variant: SkinVariant,
    pub texture: String,
}

/// What to change of an account.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NewLook {
    Skin {
        texture: String,
        variant: SkinVariant,
    },
    /// The skin that Minecraft gives to everybody.
    DefaultSkin,
    Cape {
        id: Option<Uuid>,
    },
}

/// Where the versions since 1.19.3 have the skins that they give to everybody.
const GAME_SKINS: &str = "assets/minecraft/textures/entity/player/";
/// Some folders of versions belong to loaders, and have no pictures.
const LOOKED_AT: usize = 8;

/// Skins of the game, from the last version that was installed and has them.
fn game_skins(versions: &Path) -> Vec<SkinFile> {
    let folders = fs::read_dir(versions).into_iter().flatten().flatten();
    let mut jars: Vec<_> = folders
        .filter_map(|folder| {
            let name = folder.file_name();
            let mut jar = folder.path().join(&name);
            jar.as_mut_os_string().push(".jar");
            let changed = fs::metadata(&jar).ok()?.modified().ok()?;
            Some((changed, jar))
        })
        .collect();
    jars.sort_by_key(|(changed, _)| std::cmp::Reverse(*changed));
    let found = jars.into_iter().take(LOOKED_AT).map(|(_, jar)| {
        let mut skins = Vec::new();
        let read = read_zip(
            &jar,
            Limits::default(),
            |name| name.starts_with(GAME_SKINS) && name.ends_with(".png"),
            |name, reader| {
                let place = &name[GAME_SKINS.len()..name.len() - 4];
                let variant = match place.split_once('/') {
                    Some(("wide", _)) => SkinVariant::Classic,
                    Some(("slim", _)) => SkinVariant::Slim,
                    _ => return Ok(()),
                };
                let mut bytes = Vec::new();
                reader.take(MAX_FILE).read_to_end(&mut bytes)?;
                let mut name = place[5..].to_owned();
                if let Some(first) = name.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                skins.push(SkinFile {
                    name,
                    variant,
                    texture: data_url(&read_skin(&bytes)?.png),
                });
                Ok(())
            },
        );
        if let Err(error) = read {
            tracing::warn!(%error, "the skins of the game were not read");
        }
        skins.sort_by(|a, b| a.name.cmp(&b.name));
        skins
    });
    found
        .into_iter()
        .find(|skins| !skins.is_empty())
        .unwrap_or_default()
}

fn data_url(png: &[u8]) -> String {
    format!("{DATA_URL}{}", STANDARD.encode(png))
}

/// Everything is read again, so only a real skin is saved or sent.
fn texture(address: &str) -> Result<Vec<u8>, AppError> {
    let invalid = || AppError::InvalidInput("the skin is not a PNG".into());
    let text = address.strip_prefix(DATA_URL).ok_or_else(invalid)?;
    if text.len() as u64 > MAX_FILE * 4 / 3 {
        return Err(invalid());
    }
    let bytes = STANDARD.decode(text).map_err(|_| invalid())?;
    Ok(read_skin(&bytes)?.png)
}

fn name_of(name: &str) -> Result<&str, AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(AppError::InvalidInput("name of the skin".into()));
    }
    Ok(name)
}

fn variant_of(slim: bool) -> SkinVariant {
    if slim {
        SkinVariant::Slim
    } else {
        SkinVariant::Classic
    }
}

/// Checks what the user wrote.
fn row(id: u32, details: SkinDetails, texture: Vec<u8>) -> Result<SkinRow, AppError> {
    let group = details.group.as_deref().map(str::trim);
    if group.is_some_and(|name| name.chars().count() > MAX_NAME) {
        return Err(AppError::InvalidInput("name of the group".into()));
    }
    Ok(SkinRow {
        id,
        name: name_of(&details.name)?.to_owned(),
        slim: details.variant == SkinVariant::Slim,
        texture,
        favorite: details.favorite,
        category: group.filter(|name| !name.is_empty()).map(str::to_owned),
        cape: match details.cape {
            OutfitCape::Keep => None,
            OutfitCape::None => Some(String::new()),
            OutfitCape::Wear { id } => Some(id.to_string()),
        },
    })
}

impl Launcher {
    /// # Errors
    /// Database errors.
    pub fn skins(&self) -> Result<Vec<SavedSkin>, AppError> {
        let rows = self.store.skins()?.into_iter();
        Ok(rows
            .map(|row| SavedSkin {
                id: row.id,
                name: row.name,
                variant: variant_of(row.slim),
                texture: data_url(&row.texture),
                favorite: row.favorite,
                group: row.category,
                cape: match row.cape.as_deref() {
                    None => OutfitCape::Keep,
                    Some("") => OutfitCape::None,
                    Some(id) => {
                        Uuid::parse_str(id).map_or(OutfitCape::Keep, |id| OutfitCape::Wear { id })
                    }
                },
            })
            .collect())
    }

    /// Looks at a file without keeping it.
    ///
    /// # Errors
    /// [`AppError::InvalidData`] if it is not a skin; I/O errors.
    pub async fn read_skin(&self, file: PathBuf) -> Result<SkinFile, AppError> {
        blocking(move || {
            let mut bytes = Vec::new();
            fs::File::open(&file)?
                .take(MAX_FILE)
                .read_to_end(&mut bytes)?;
            let skin = read_skin(&bytes)?;
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            Ok(SkinFile {
                name: name.chars().take(MAX_NAME).collect(),
                variant: skin.variant,
                texture: data_url(&skin.png),
            })
        })
        .await
    }

    /// Skins that come with the game. Empty if no version that has them is installed.
    ///
    /// # Errors
    /// Only if the work cannot run.
    pub async fn game_skins(&self) -> Result<Vec<SkinFile>, AppError> {
        let versions = self.dirs.versions();
        blocking(move || Ok(game_skins(&versions))).await
    }

    /// The skin that a player wears, found by their name.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if nobody has that name, or network errors.
    pub async fn player_skin(&self, name: &str) -> Result<SkinFile, AppError> {
        let auth = self.accounts.auth();
        let (name, skin) = auth
            .player_skin(name, &self.dirs, &CancellationToken::new())
            .await?;
        Ok(SkinFile {
            name,
            variant: skin.variant,
            texture: data_url(&skin.png),
        })
    }

    /// Keeps a skin.
    ///
    /// # Errors
    /// An empty or very long name, something that is not a skin, or database errors.
    pub fn add_skin(
        &self,
        details: SkinDetails,
        address: &str,
    ) -> Result<Vec<SavedSkin>, AppError> {
        self.store.add_skin(&row(0, details, texture(address)?)?)?;
        self.skins()
    }

    /// # Errors
    /// [`AppError::NotFound`] if it is no longer there, a name that is not valid, or database errors.
    pub fn edit_skin(&self, id: u32, details: SkinDetails) -> Result<Vec<SavedSkin>, AppError> {
        if !self.store.edit_skin(&row(id, details, Vec::new())?)? {
            return Err(AppError::NotFound(format!("skin {id}")));
        }
        self.skins()
    }

    /// # Errors
    /// Database errors.
    pub fn remove_skin(&self, id: u32) -> Result<Vec<SavedSkin>, AppError> {
        self.store.remove_skin(id)?;
        self.skins()
    }

    /// Skins that an account had on, the last one first.
    ///
    /// # Errors
    /// Database errors.
    pub fn worn_skins(&self, account: Uuid) -> Result<Vec<WornSkin>, AppError> {
        let rows = self.store.worn_skins(&account.to_string())?.into_iter();
        Ok(rows
            .map(|row| WornSkin {
                variant: variant_of(row.slim),
                texture: data_url(&row.texture),
                at: row.at,
            })
            .collect())
    }

    /// Removes an account and what is known about its skins.
    ///
    /// # Errors
    /// Database errors, or if its tokens cannot be deleted.
    pub async fn remove_account(&self, account: Uuid) -> Result<(), AppError> {
        self.accounts.remove(account).await?;
        self.store.forget_worn_skins(&account.to_string())
    }

    /// The skin that an account had the last time, without asking for its profile.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if the account is not here, or network errors the first time.
    pub async fn account_skin(&self, account: Uuid) -> Result<Option<SkinFile>, AppError> {
        let list = self.accounts.list()?;
        let account = list.into_iter().find(|one| one.id == account);
        let account = account.ok_or_else(|| AppError::NotFound("account".into()))?;
        let skin = self
            .accounts
            .skin(&account, &CancellationToken::new())
            .await?;
        Ok(skin.map(|skin| SkinFile {
            name: account.name,
            variant: skin.variant,
            texture: data_url(&skin.png),
        }))
    }

    /// Reads how an account looks, or changes it first.
    ///
    /// # Errors
    /// Something that is not a skin, and whatever the services answer.
    pub async fn account_look(
        &self,
        account: Uuid,
        change: Option<NewLook>,
    ) -> Result<Look, AppError> {
        let change = change
            .map(|change| {
                Ok::<_, AppError>(match change {
                    NewLook::Skin {
                        texture: address,
                        variant,
                    } => LookChange::Skin(texture(&address)?, variant),
                    NewLook::DefaultSkin => LookChange::DefaultSkin,
                    NewLook::Cape { id } => LookChange::Cape(id),
                })
            })
            .transpose()?;
        let look = self
            .accounts
            .look(account, change, &CancellationToken::new())
            .await?;
        if let Some(address) = &look.skin {
            let worn = WornRow {
                slim: look.variant == SkinVariant::Slim,
                texture: texture(address)?,
                at: now(),
            };
            self.store.wore_skin(&account.to_string(), &worn)?;
        }
        Ok(look)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::open;

    fn png(height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 64, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .add_text_chunk("Author".into(), "somebody".into())
            .unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![90; 64 * 3 * height as usize])
            .unwrap();
        writer.finish().unwrap();
        out
    }

    #[tokio::test]
    async fn the_skins_of_the_game_come_from_an_installed_version() {
        use std::io::Write;

        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        assert!(launcher.game_skins().await.unwrap().is_empty());
        let jar = |version: &str, files: &[&str]| {
            let folder = launcher.dirs.versions().join(version);
            fs::create_dir_all(&folder).unwrap();
            let file = fs::File::create(folder.join(format!("{version}.jar"))).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            for name in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(&png(64)).unwrap();
            }
            zip.finish().unwrap();
        };
        let skin = |place: &str| format!("{GAME_SKINS}{place}.png");
        let (steve, alex) = (skin("wide/steve"), skin("slim/alex"));
        jar("1.21.4", &[&steve, &alex, &skin("other"), "a.png"]);
        jar("1.8.9", &["assets/minecraft/textures/entity/steve.png"]);
        let skins = launcher.game_skins().await.unwrap();
        let seen: Vec<_> = skins.iter().map(|s| (s.name.as_str(), s.variant)).collect();
        assert_eq!(
            seen,
            [("Alex", SkinVariant::Slim), ("Steve", SkinVariant::Classic)]
        );
    }

    fn details(name: &str) -> SkinDetails {
        SkinDetails {
            name: name.into(),
            variant: SkinVariant::Slim,
            favorite: false,
            group: None,
            cape: OutfitCape::Keep,
        }
    }

    #[test]
    fn each_worn_skin_is_there_once_and_only_for_its_account() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let (one, other) = (Uuid::new_v4(), Uuid::new_v4());
        for (texture, at) in [(1, 10), (2, 20), (1, 30)] {
            let skin = WornRow {
                slim: false,
                texture: vec![texture],
                at,
            };
            launcher.store.wore_skin(&one.to_string(), &skin).unwrap();
        }
        let times = |id| -> Vec<u64> {
            let list = launcher.worn_skins(id).unwrap();
            list.iter().map(|skin| skin.at).collect()
        };
        assert_eq!(times(one), [30, 20]);
        assert!(times(other).is_empty());
        launcher.store.forget_worn_skins(&one.to_string()).unwrap();
        assert!(times(one).is_empty());
    }

    #[tokio::test]
    async fn skins_are_kept_changed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let file = dir.path().join("Mi skin.png");
        fs::write(&file, png(32)).unwrap();

        let read = launcher.read_skin(file.clone()).await.unwrap();
        assert_eq!(
            (&*read.name, read.variant),
            ("Mi skin", SkinVariant::Classic)
        );
        let bytes = texture(&read.texture).unwrap();
        // What the file said about its author does not stay.
        assert!(!bytes.windows(8).any(|part| part == b"somebody"));

        let list = launcher.add_skin(details(" Una "), &read.texture).unwrap();
        assert_eq!((&*list[0].name, list[0].cape), ("Una", OutfitCape::Keep));
        let list = launcher.add_skin(details("Dos"), &read.texture).unwrap();
        assert_eq!((list.len(), &*list[0].name), (2, "Dos"));
        let id = Uuid::new_v4();
        for cape in [OutfitCape::None, OutfitCape::Wear { id }, OutfitCape::Keep] {
            let changed = SkinDetails {
                favorite: true,
                group: Some(" PvP ".into()),
                cape,
                ..details("Tres")
            };
            let list = launcher.edit_skin(list[1].id, changed).unwrap();
            let one = &list[1];
            assert_eq!((&*one.name, one.variant), ("Tres", SkinVariant::Slim));
            assert_eq!((one.favorite, one.cape), (true, cape));
            assert_eq!(one.group.as_deref(), Some("PvP"));
            assert_eq!(one.texture, read.texture);
        }
        assert_eq!(launcher.remove_skin(list[0].id).unwrap().len(), 1);
        let gone = launcher.edit_skin(list[0].id, details("x"));
        assert!(matches!(gone, Err(AppError::NotFound(_))));

        for bad in [
            "",
            "data:image/png;base64,AAAA",
            "https://example.com/a.png",
        ] {
            assert!(launcher.add_skin(details("x"), bad).is_err());
        }
        assert!(launcher.add_skin(details(" "), &read.texture).is_err());
        fs::write(&file, png(16)).unwrap();
        let wrong = launcher.read_skin(file).await;
        assert!(matches!(wrong, Err(AppError::InvalidData(_))));
    }
}
