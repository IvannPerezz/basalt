//! Worlds and servers of an instance.

use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use basalt_core::error::AppError;
use basalt_minecraft::{launch::QuickPlay, manifest::VersionManifest};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    Launcher, Reserved, blocking,
    content::worlds,
    nbt::{self, Compound, Tag},
    ping::{Address, ServerStatus, ping},
    remove_all,
};

/// 23w14a, the first version that can open a world directly.
const DIRECT_WORLDS: &str = "2023-04-05";
const MAX_ICON: u64 = 1 << 20;
const MAX_NAME: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
    Hardcore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct World {
    /// Its folder, which identifies it.
    pub folder: String,
    pub name: String,
    /// `data:` address of a PNG.
    pub icon: Option<String>,
    /// `None` if the file of the world cannot be read.
    pub mode: Option<GameMode>,
    pub version: Option<String>,
    /// In seconds.
    pub last_played: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Worlds {
    pub list: Vec<World>,
    /// Whether this version of the game can open one directly.
    pub direct: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Server {
    /// Its place in the file. The address says if it is still the same one.
    pub index: u32,
    pub name: String,
    pub address: String,
    /// The last one that the game saw, as a `data:` address.
    pub icon: Option<String>,
}

/// What the game opens when it starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlayTarget {
    World { folder: String },
    Server { address: String },
}

/// Address for the page of a picture that comes from outside, if it is a PNG.
pub(crate) fn picture(base64: &str) -> Option<String> {
    let bytes = STANDARD.decode(base64).ok()?;
    let mut reader = png::Decoder::new(io::Cursor::new(&bytes))
        .read_info()
        .ok()?;
    let info = reader.info();
    if info.width > 256 || info.height > 256 {
        return None;
    }
    let mut pixels = vec![0; reader.output_buffer_size()?];
    reader.next_frame(&mut pixels).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

fn icon(file: &Path) -> Option<String> {
    let size = fs::metadata(file).ok()?.len();
    if size > MAX_ICON {
        return None;
    }
    picture(&STANDARD.encode(fs::read(file).ok()?))
}

fn read_world(folder: &Path, name: String) -> World {
    let level = fs::read(folder.join("level.dat"));
    let level = level.map_err(AppError::from).and_then(|b| nbt::read(&b));
    let data = level
        .as_ref()
        .ok()
        .and_then(|root| root.compound("Data").cloned())
        .unwrap_or_default();
    // Recent versions keep it with the difficulty.
    let hardcore = data.flag("hardcore")
        || data
            .compound("difficulty_settings")
            .is_some_and(|d| d.flag("hardcore"));
    World {
        icon: icon(&folder.join("icon.png")),
        name: data
            .text("LevelName")
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| name.clone()),
        mode: match data.number("GameType") {
            Some(_) if hardcore => Some(GameMode::Hardcore),
            Some(0) => Some(GameMode::Survival),
            Some(1) => Some(GameMode::Creative),
            Some(2) => Some(GameMode::Adventure),
            Some(3) => Some(GameMode::Spectator),
            _ => None,
        },
        version: data.compound("Version").and_then(|v| v.text("Name")),
        last_played: data
            .number("LastPlayed")
            .and_then(|ms| u64::try_from(ms / 1000).ok())
            .filter(|seconds| *seconds > 0),
        folder: name,
    }
}

/// The worlds that were played last.
pub(crate) fn newest_worlds(game: &Path, most: usize) -> Vec<World> {
    let mut list = all_worlds(game);
    list.truncate(most);
    list
}

fn all_worlds(game: &Path) -> Vec<World> {
    let folders = worlds(game).into_iter();
    let mut list: Vec<_> = folders
        .map(|name| read_world(&game.join("saves").join(&name), name))
        .collect();
    list.sort_by_key(|world| std::cmp::Reverse(world.last_played));
    list
}

/// Whether a version of the game can open a world directly. It then also finds the port of a server.
pub(crate) fn opens_worlds(released: &HashMap<String, String>, game: &str) -> bool {
    released
        .get(game)
        .is_some_and(|date| date.as_str() >= DIRECT_WORLDS)
}

/// Folder of a world that really is there.
fn world_folder(game: &Path, folder: &str) -> Result<PathBuf, AppError> {
    if !worlds(game).iter().any(|world| world == folder) {
        return Err(AppError::NotFound(format!("world {folder}")));
    }
    Ok(game.join("saves").join(folder))
}

fn zip_folder(
    zip: &mut ZipWriter<&mut fs::File>,
    folder: &Path,
    inside: &str,
) -> Result<(), AppError> {
    let failed = |e: zip::result::ZipError| AppError::Io(e.into());
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);
    zip.add_directory(inside, options).map_err(failed)?;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        let path = format!("{inside}/{}", name.to_string_lossy());
        if kind.is_dir() {
            zip_folder(zip, &entry.path(), &path)?;
        } else if kind.is_file() && name != "session.lock" {
            zip.start_file(path, options).map_err(failed)?;
            io::copy(&mut fs::File::open(entry.path())?, zip)?;
        }
    }
    Ok(())
}

/// Saves a copy of a world where the game leaves its own. Returns the name of the file.
fn back_up(game: &Path, folder: &str) -> Result<String, AppError> {
    let world = world_folder(game, folder)?;
    let place = game.join("backups");
    fs::create_dir_all(&place)?;
    let mut file = tempfile::NamedTempFile::new_in(&place)?;
    let mut zip = ZipWriter::new(file.as_file_mut());
    zip_folder(&mut zip, &world, folder)?;
    zip.finish().map_err(|e| AppError::Io(e.into()))?;
    file.as_file().sync_all()?;
    let mut number = 1;
    loop {
        let name = format!("{folder} ({number}).zip");
        match file.persist_noclobber(place.join(&name)) {
            Ok(_) => return Ok(name),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                file = e.file;
                number += 1;
            }
            Err(e) => return Err(e.error.into()),
        }
    }
}

fn read_servers(game: &Path) -> Result<Compound, AppError> {
    match fs::read(game.join("servers.dat")) {
        Ok(bytes) => nbt::read(&bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Compound::default()),
        Err(e) => Err(e.into()),
    }
}

fn entries(root: &Compound) -> &[Tag] {
    match root.get("servers") {
        Some(Tag::List(_, list)) => list,
        _ => &[],
    }
}

pub(crate) fn list_servers(game: &Path) -> Result<Vec<Server>, AppError> {
    let root = read_servers(game)?;
    let servers = entries(&root).iter().enumerate();
    Ok(servers
        .filter_map(|(index, tag)| {
            let Tag::Compound(one) = tag else { return None };
            // The last ones the player wrote an address for, which the game does not list.
            if one.flag("hidden") {
                return None;
            }
            Some(Server {
                index: u32::try_from(index).ok()?,
                name: one.text("name").unwrap_or_default(),
                address: one.text("ip")?,
                icon: one.text("icon").and_then(|i| picture(&i.replace('\n', ""))),
            })
        })
        .collect())
}

/// Changes the list of servers, keeping what is not understood.
fn change_servers(
    game: &Path,
    change: impl FnOnce(&mut Vec<Tag>) -> Result<(), AppError>,
) -> Result<Vec<Server>, AppError> {
    let mut root = read_servers(game)?;
    let mut list = entries(&root).to_vec();
    change(&mut list)?;
    let kind = if list.is_empty() { 0 } else { 10 };
    root.set("servers", Tag::List(kind, list));
    fs::create_dir_all(game)?;
    let mut file = tempfile::NamedTempFile::new_in(game)?;
    file.write_all(&nbt::write(&root)?)?;
    file.as_file().sync_all()?;
    file.persist(game.join("servers.dat"))
        .map_err(|e| e.error)?;
    list_servers(game)
}

/// The server of a place, if nobody changed the list meanwhile.
fn same_server<'a>(list: &'a mut [Tag], which: &ServerPlace) -> Result<&'a mut Compound, AppError> {
    let found = usize::try_from(which.index).ok();
    match found.and_then(|index| list.get_mut(index)) {
        Some(Tag::Compound(one)) if one.text("ip").as_ref() == Some(&which.address) => Ok(one),
        _ => Err(AppError::NotFound("server".into())),
    }
}

/// Which server of the list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ServerPlace {
    pub index: u32,
    pub address: String,
}

impl Launcher {
    pub(crate) fn quick_play(&self, id: &str, target: PlayTarget) -> Result<QuickPlay, AppError> {
        Ok(match target {
            PlayTarget::World { folder } => {
                world_folder(&self.dirs.instance(id)?, &folder)?;
                QuickPlay::World(folder)
            }
            PlayTarget::Server { address } => {
                let Address { host, port } = Address::parse(&address)?;
                QuickPlay::Server { host, port }
            }
        })
    }

    /// Worlds of an instance, the last one played first.
    ///
    /// # Errors
    /// Unknown instance.
    pub async fn world_list(&self, id: &str) -> Result<Worlds, AppError> {
        let instance = self.store.get(id)?;
        let game = self.dirs.instance(id)?;
        let reading = blocking(move || Ok(all_worlds(&game)));
        let (list, released) = tokio::join!(reading, self.releases());
        Ok(Worlds {
            list: list?,
            direct: opens_worlds(&released, &instance.game),
        })
    }

    /// When each version of the game was released. Empty if it is not known.
    pub(crate) async fn releases(&self) -> HashMap<String, String> {
        let cancel = CancellationToken::new();
        let manifest = VersionManifest::load(&self.net, &self.dirs, &cancel).await;
        let versions = manifest.map(|m| m.versions).unwrap_or_default();
        versions
            .into_iter()
            .map(|v| (v.id, v.release_time))
            .collect()
    }

    /// The first versions that join a server do not look for its port in the DNS.
    pub(crate) async fn find_port(&self, game: &str, target: QuickPlay) -> QuickPlay {
        match target {
            QuickPlay::Server { host, port: None }
                if !opens_worlds(&self.releases().await, game) =>
            {
                let (host, port) = Address { host, port: None }.resolve().await;
                QuickPlay::Server {
                    host,
                    port: Some(port),
                }
            }
            other => other,
        }
    }

    /// Copies a world to a ZIP file in the `backups` folder of the instance.
    ///
    /// # Errors
    /// [`AppError::Busy`] while it is being played, because its files are changing; an unknown
    /// world or I/O errors.
    pub async fn back_up_world(&self, id: &str, folder: String) -> Result<String, AppError> {
        self.on_files(id, move |game| back_up(game, &folder)).await
    }

    /// Deletes a world. Its backups stay.
    ///
    /// # Errors
    /// [`AppError::Busy`] if the instance is in use, an unknown world or I/O errors.
    pub async fn delete_world(&self, id: &str, folder: String) -> Result<(), AppError> {
        self.on_files(id, move |game| remove_all(&world_folder(game, &folder)?))
            .await
    }

    /// # Errors
    /// Unknown instance, or a list that cannot be read.
    pub async fn servers(&self, id: &str) -> Result<Vec<Server>, AppError> {
        self.store.get(id)?;
        if let Err(error) = self.share_servers(id).await {
            tracing::warn!(id, %error, "the servers were not shared");
        }
        let game = self.dirs.instance(id)?;
        blocking(move || list_servers(&game)).await
    }

    /// Adds a server, or changes one of the list.
    ///
    /// # Errors
    /// Invalid values; [`AppError::Busy`] while playing, because the game writes the same file;
    /// [`AppError::NotFound`] if the list changed; I/O errors.
    pub async fn save_server(
        &self,
        id: &str,
        which: Option<ServerPlace>,
        name: &str,
        address: &str,
    ) -> Result<Vec<Server>, AppError> {
        let address = address.trim().to_owned();
        Address::parse(&address)?;
        let name = name.trim();
        if name.chars().count() > MAX_NAME {
            return Err(AppError::InvalidInput("name of the server".into()));
        }
        let name = if name.is_empty() { &address } else { name }.to_owned();
        let list = self
            .on_files(id, move |game| {
                change_servers(game, |list| {
                    let mut new = Compound::default();
                    let one = match &which {
                        Some(which) => same_server(list, which)?,
                        None => &mut new,
                    };
                    if one.text("ip").as_ref() != Some(&address) {
                        one.remove("icon");
                    }
                    one.set("name", nbt::text(&name));
                    one.set("ip", nbt::text(&address));
                    if which.is_none() {
                        // The hidden ones go last, like the game leaves them.
                        let visible =
                            |tag: &Tag| !matches!(tag, Tag::Compound(c) if c.flag("hidden"));
                        let end = list.iter().rposition(visible).map_or(0, |last| last + 1);
                        list.insert(end, Tag::Compound(new));
                    }
                    Ok(())
                })
            })
            .await?;
        self.share_servers(id).await?;
        Ok(list)
    }

    /// # Errors
    /// The same as [`Self::save_server`].
    pub async fn remove_server(
        &self,
        id: &str,
        which: ServerPlace,
    ) -> Result<Vec<Server>, AppError> {
        let list = self
            .on_files(id, move |game| {
                change_servers(game, |list| {
                    same_server(list, &which)?;
                    list.remove(which.index as usize);
                    Ok(())
                })
            })
            .await?;
        self.share_servers(id).await?;
        Ok(list)
    }

    /// Asks a server how it is.
    ///
    /// # Errors
    /// An address that is not valid, network errors or a strange answer.
    pub async fn server_status(&self, address: &str) -> Result<ServerStatus, AppError> {
        ping(&Address::parse(address)?).await
    }

    /// Works on the folder of an instance while nothing else uses it.
    pub(crate) async fn on_files<T: Send + 'static>(
        &self,
        id: &str,
        work: impl FnOnce(&Path) -> Result<T, AppError> + Send + 'static,
    ) -> Result<T, AppError> {
        self.store.get(id)?;
        self.reserve(id, None)?;
        let _reserved = Reserved(self, id.into());
        let _moving = self.moving.lock().await;
        let game = self.dirs.instance(id)?;
        blocking(move || work(&game)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{create, open};

    fn level(more: impl FnOnce(&mut Compound)) -> Vec<u8> {
        let mut data = Compound::default();
        data.set("LevelName", nbt::text("Mi mundo"));
        data.set("GameType", Tag::Int(0));
        data.set("LastPlayed", Tag::Long(1_700_000_000_123));
        more(&mut data);
        let mut root = Compound::default();
        root.set("Data", Tag::Compound(data));
        let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        out.write_all(&nbt::write(&root).unwrap()).unwrap();
        out.finish().unwrap()
    }

    #[tokio::test]
    async fn worlds_are_read_copied_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "A").id;
        let game = launcher.folder(&id).unwrap();
        let world = game.join("saves/one");
        fs::create_dir_all(world.join("region")).unwrap();
        fs::write(world.join("level.dat"), level(|_| ())).unwrap();
        fs::write(world.join("region/r.mca"), "chunks").unwrap();
        fs::write(world.join("session.lock"), "x").unwrap();
        fs::create_dir_all(game.join("saves/broken")).unwrap();
        fs::write(game.join("saves/broken/level.dat"), "?").unwrap();

        let read = |name: &str| read_world(&game.join("saves").join(name), name.into());
        let one = read("one");
        assert_eq!(
            (&*one.name, one.mode),
            ("Mi mundo", Some(GameMode::Survival))
        );
        assert_eq!(one.last_played, Some(1_700_000_000));
        // It is still listed: it can be deleted, and it has files of the user.
        assert_eq!(
            (&*read("broken").name, read("broken").mode),
            ("broken", None)
        );
        fs::write(
            world.join("level.dat"),
            level(|data| {
                let mut difficulty = Compound::default();
                difficulty.set("hardcore", Tag::Byte(1));
                data.set("difficulty_settings", Tag::Compound(difficulty));
            }),
        )
        .unwrap();
        assert_eq!(read("one").mode, Some(GameMode::Hardcore));

        let first = launcher.back_up_world(&id, "one".into()).await.unwrap();
        let second = launcher.back_up_world(&id, "one".into()).await.unwrap();
        assert_ne!(first, second);
        let copy = fs::File::open(game.join("backups").join(first)).unwrap();
        let copy = zip::ZipArchive::new(copy).unwrap();
        let mut names: Vec<_> = copy.file_names().map(Result::unwrap).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["one/", "one/level.dat", "one/region/", "one/region/r.mca"]
        );

        for bad in ["..", "", "two", "one/region", "../saves/one"] {
            let result = launcher.delete_world(&id, bad.into()).await;
            assert!(matches!(result, Err(AppError::NotFound(_))), "{bad}");
        }
        launcher.delete_world(&id, "one".into()).await.unwrap();
        assert!(!world.exists() && game.join("backups").exists());

        launcher.reserve(&id, None).unwrap();
        let busy = launcher.delete_world(&id, "broken".into()).await;
        assert!(matches!(busy, Err(AppError::Busy(_))));
    }

    #[tokio::test]
    async fn servers_keep_what_the_game_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "A").id;
        let file = launcher.folder(&id).unwrap().join("servers.dat");
        assert!(launcher.servers(&id).await.unwrap().is_empty());

        let entry = |ip: &str, more: &[(&str, Tag)]| {
            let mut one = Compound::default();
            one.set("ip", nbt::text(ip));
            for (name, tag) in more {
                one.set(name, tag.clone());
            }
            Tag::Compound(one)
        };
        let mut root = Compound::default();
        let trusted = [("acceptTextures", Tag::Byte(1)), ("name", nbt::text("Uno"))];
        let hidden = [("hidden", Tag::Byte(1))];
        let list = vec![
            entry("one.example", &trusted),
            entry("typed.example", &hidden),
        ];
        root.set("servers", Tag::List(10, list));
        root.set("other", Tag::Int(7));
        fs::write(&file, nbt::write(&root).unwrap()).unwrap();

        let list = launcher
            .save_server(&id, None, " ", "two.example:25566")
            .await
            .unwrap();
        let names: Vec<_> = list.iter().map(|s| (s.index, &*s.name)).collect();
        assert_eq!(names, [(0, "Uno"), (1, "two.example:25566")]);

        let place = |index, address: &str| ServerPlace {
            index,
            address: address.into(),
        };
        let which = Some(place(0, "one.example"));
        launcher
            .save_server(&id, which.clone(), "Primero", "new.example")
            .await
            .unwrap();
        // Somebody changed it meanwhile.
        let late = launcher.save_server(&id, which, "x", "x.example").await;
        assert!(matches!(late, Err(AppError::NotFound(_))));
        let left = launcher
            .remove_server(&id, place(1, "two.example:25566"))
            .await
            .unwrap();
        assert_eq!(left.len(), 1);

        let now = nbt::read(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(now.number("other"), Some(7));
        let [Tag::Compound(first), Tag::Compound(last)] = entries(&now) else {
            panic!("{now:?}")
        };
        assert!(first.flag("acceptTextures") && last.flag("hidden"));

        // A list that cannot be read is never replaced.
        fs::write(&file, "?").unwrap();
        assert!(
            launcher
                .save_server(&id, None, "a", "a.example")
                .await
                .is_err()
        );
        assert_eq!(fs::read(&file).unwrap(), b"?");
        assert!(
            launcher
                .save_server(&id, None, "a", "--demo")
                .await
                .is_err()
        );
    }
}
