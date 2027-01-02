//! Game settings and resource packs that instances share, if the user wants it.
//!
//! Only `options.txt` is shared, key by key, and the ZIP files of `resourcepacks`. The packs that are
//! active are a choice of each instance.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use basalt_core::error::AppError;
use serde::{Deserialize, Serialize};

use crate::{
    Launcher, blocking,
    content::{Entry, disabled_name},
    files::{inside, read_text, write_text},
    instance::Instance,
};

const FILE: &str = "options.txt";
/// What an instance had before it started to share.
const BEFORE: &str = "options.old.txt";
const PACKS: &str = "resourcepacks";

/// What the instances have in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct Share {
    pub options: bool,
    pub resource_packs: bool,
    /// List of servers.
    pub servers: bool,
    /// History of commands.
    pub commands: bool,
    /// Hotbars saved in creative mode.
    pub hotbars: bool,
}

impl Share {
    pub(crate) fn any_list(self) -> bool {
        self.servers || self.commands || self.hotbars
    }
}

/// They describe the instance or the window, not what the player likes.
const OWN: &[&str] = &[
    "version",
    "resourcePacks",
    "incompatibleResourcePacks",
    "lastServer",
    "fullscreenResolution",
    "overrideWidth",
    "overrideHeight",
    "startedCleanly",
];

/// An `options.txt`, in its order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Options(Vec<(String, String)>);

/// The form of a value. Versions of the game write some options in different ways, and one that is not
/// understood can make the game forget all of them.
#[derive(PartialEq, Eq)]
enum Shape {
    Switch,
    Number,
    Quoted,
    List,
    Text,
    /// A key by its number, before 1.13. Forge adds a modifier to some.
    OldKey(bool),
    Key(bool),
}

fn shape(key: &str, value: &str) -> Shape {
    let number = value.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.');
    if key.starts_with("key_") {
        let modifier = value.contains(':');
        return if number {
            Shape::OldKey(modifier)
        } else {
            Shape::Key(modifier)
        };
    }
    match value {
        "true" | "false" => Shape::Switch,
        _ if number => Shape::Number,
        _ if value.starts_with('"') => Shape::Quoted,
        _ if value.starts_with(['[', '{']) => Shape::List,
        _ => Shape::Text,
    }
}

fn same_shape(key: &str, a: &str, b: &str) -> bool {
    shape(key, a) == shape(key, b)
}

impl Options {
    fn parse(text: &str) -> Self {
        let lines = text.lines().filter_map(|line| line.split_once(':'));
        Self(lines.map(|(k, v)| (k.into(), v.into())).collect())
    }

    fn text(&self) -> String {
        let lines = self.0.iter().map(|(key, value)| format!("{key}:{value}\n"));
        lines.collect()
    }

    fn get(&self, key: &str) -> Option<&str> {
        let found = self.0.iter().find(|(k, _)| k == key);
        found.map(|(_, value)| value.as_str())
    }

    fn set(&mut self, key: &str, value: &str) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(found) => found.1 = value.into(),
            None => self.0.push((key.into(), value.into())),
        }
    }

    /// Number of the data of the game that wrote it. The oldest ones do not say it.
    fn version(&self) -> u32 {
        self.get("version")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }

    fn shareable(&self) -> impl Iterator<Item = (&str, &str)> {
        let all = self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()));
        all.filter(|(key, _)| !OWN.contains(key))
    }

    /// What an instance without settings starts with. Keeping the version lets a newer game translate
    /// them.
    fn for_new(&self) -> Self {
        let kept = self.0.iter().filter(|(key, value)| {
            // Only Forge understands the modifiers.
            (key == "version" || !OWN.contains(&key.as_str()))
                && !matches!(shape(key, value), Shape::Key(true) | Shape::OldKey(true))
        });
        Self(kept.cloned().collect())
    }

    /// Takes the shared values that this file already knows.
    fn take(&mut self, shared: &Self) {
        for (key, value) in &mut self.0 {
            if OWN.contains(&key.as_str()) {
                continue;
            }
            if let Some(new) = shared.get(key)
                && same_shape(key, value, new)
            {
                // Before 1.11 the country is written in capital letters.
                let country = key == "lang" && value.contains(|c: char| c.is_ascii_uppercase());
                *value = match new.split_once('_') {
                    Some((language, place)) if country => {
                        format!("{language}_{}", place.to_ascii_uppercase())
                    }
                    _ if key == "lang" => new.to_ascii_lowercase(),
                    _ => new.into(),
                };
            }
        }
    }

    /// Learns what changed in an instance between `before` and `now`.
    fn learn(&mut self, before: &Self, now: &Self) {
        let (ours, theirs) = (self.version(), now.version());
        for (key, value) in now.shareable() {
            let changed = before.get(key).is_some_and(|old| old != value);
            let learnt = match self.get(key) {
                None => theirs >= ours,
                // The newest game decides how values are written.
                Some(old) if !same_shape(key, old, value) => theirs > ours,
                // One that was not there before has the value of the game, not of the player.
                Some(_) => changed,
            };
            if learnt {
                self.set(key, value);
            }
        }
        if theirs > ours {
            self.0.retain(|(key, value)| {
                !matches!(shape(key, value), Shape::OldKey(_)) || theirs < KEYS
            });
            self.set("version", &theirs.to_string());
        }
    }
}

/// From this data version (17w43a) keys have names.
const KEYS: u32 = 1444;

/// Nothing if there is no file, or if it is a link of the user, which is left alone.
fn read(path: &Path) -> Result<Option<Options>, AppError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(Options::parse(&read_text(path)?))),
        Ok(_) => Err(AppError::UnsafePath(path.display().to_string())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn write(path: &Path, options: &Options) -> Result<(), AppError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if let Err(e) = fs::File::create_new(path)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e.into());
    }
    write_text(path, None, &options.text())
}

/// Number of the data of the game that last wrote the settings of an instance.
pub(crate) fn data_version(game: &Path) -> Result<Option<u32>, AppError> {
    let version = read(&game.join(FILE))?.map(|options| options.version());
    Ok(version.filter(|version| *version > 0))
}

/// Where the settings of an instance are.
struct Files {
    shared: PathBuf,
    own: PathBuf,
    /// Copy of the last ones that were compared with the shared ones.
    seen: PathBuf,
}

impl Files {
    /// Adds what the user changed here to the shared settings.
    fn learn(&self) -> Result<(), AppError> {
        let Some(now) = read(&self.own)? else {
            return Ok(());
        };
        let new = match (read(&self.shared)?, read(&self.seen)?) {
            (None, _) => Some(now.clone()),
            (Some(mut shared), Some(before)) => {
                let old = shared.clone();
                shared.learn(&before, &now);
                (shared != old).then_some(shared)
            }
            // It never shared them, so its values are not changes.
            (Some(_), None) => None,
        };
        if let Some(new) = new {
            write(&self.shared, &new)?;
        }
        write(&self.seen, &now)
    }

    fn apply(&self) -> Result<(), AppError> {
        let Some(shared) = read(&self.shared)? else {
            return Ok(());
        };
        let Some(own) = read(&self.own)? else {
            return write(&self.own, &shared.for_new());
        };
        let mut new = own.clone();
        new.take(&shared);
        if new != own {
            if read(&self.seen)?.is_none() {
                write(&self.own.with_file_name(BEFORE), &own)?;
            }
            write(&self.own, &new)?;
        }
        Ok(())
    }
}

/// A resource pack of another instance.
struct Offer {
    from: PathBuf,
    name: String,
    known: Option<Entry>,
}

/// ZIP files that are enabled.
fn packs(game: &Path) -> Vec<String> {
    let files = fs::read_dir(game.join(PACKS)).into_iter().flatten();
    let mut names: Vec<_> = files
        .flatten()
        .filter(|file| file.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|file| file.file_name().into_string().ok())
        .filter(|name| name.to_ascii_lowercase().strip_suffix(".zip").is_some())
        .collect();
    names.sort();
    names
}

impl Launcher {
    fn shared_options(&self) -> PathBuf {
        self.dirs.root().join("shared").join(FILE)
    }

    fn options_of(&self, id: &str) -> Result<Files, AppError> {
        Ok(Files {
            shared: self.shared_options(),
            own: self.dirs.instance(id)?.join(FILE),
            seen: self.dirs.run(id)?.join(FILE),
        })
    }

    /// Starts again, so the settings of the last instance that was played are the first ones.
    pub(crate) fn forget_shared_options(&self) -> Result<(), AppError> {
        let mut old = vec![self.shared_options()];
        for instance in self.store.list()? {
            old.push(self.options_of(&instance.id)?.seen);
        }
        old.iter().try_for_each(|file| remove(file))
    }

    /// The instance will take the shared settings, instead of adding its own.
    pub(crate) fn join_shared_options(&self, id: &str) -> Result<(), AppError> {
        remove(&self.options_of(id)?.seen)
    }

    /// Brings to an instance what the others share. A problem here never stops the game.
    pub(crate) async fn share_into(&self, instance: &Instance) {
        if let Err(error) = self.try_share_into(instance).await {
            tracing::warn!(id = instance.id, %error, "the shared settings were not applied");
        }
    }

    async fn try_share_into(&self, instance: &Instance) -> Result<(), AppError> {
        let share = self.store.settings()?.share;
        if instance.options.is_apart() {
            return Ok(());
        }
        let _moving = self.moving.lock().await;
        let others = self.store.list()?;
        let others: Vec<_> = others.iter().filter(|i| !i.options.is_apart()).collect();
        if share.resource_packs {
            let others = others.iter().filter(|other| other.id != instance.id);
            self.share_packs(instance, others.copied()).await?;
        }
        if share.options {
            let files = self.options_of(&instance.id)?;
            let mut played: Vec<_> = others.iter().filter(|i| i.last_played.is_some()).collect();
            played.sort_by_key(|i| std::cmp::Reverse(i.last_played));
            let first: Vec<_> = played
                .into_iter()
                .map(|i| self.options_of(&i.id))
                .collect::<Result<_, _>>()?;
            blocking(move || {
                if !files.shared.exists() {
                    for one in first {
                        one.learn()?;
                        if files.shared.exists() {
                            break;
                        }
                    }
                }
                if files.seen.exists() {
                    files.learn()?;
                }
                files.apply()
            })
            .await?;
        }
        Ok(())
    }

    /// Remembers the settings that the game starts with. Call it after the command of the user, whose
    /// changes are only for this instance.
    pub(crate) async fn remember_options(&self, instance: &Instance) {
        let result = async {
            if self.shares_options(&instance.id)? {
                let files = self.options_of(&instance.id)?;
                blocking(move || match read(&files.own)? {
                    Some(now) => write(&files.seen, &now),
                    None => Ok(()),
                })
                .await?;
            }
            Ok::<_, AppError>(())
        };
        if let Err(error) = result.await {
            tracing::warn!(id = instance.id, %error, "the settings of the game were not read");
        }
    }

    fn shares_options(&self, id: &str) -> Result<bool, AppError> {
        // The user may have changed it while playing.
        Ok(self.store.settings()?.share.options && !self.store.get(id)?.options.is_apart())
    }

    /// Learns the settings that the user changed while playing.
    pub(crate) async fn share_from(&self, id: &str) {
        let result = async {
            if self.shares_options(id)? {
                let _moving = self.moving.lock().await;
                let files = self.options_of(id)?;
                blocking(move || files.learn()).await?;
            }
            Ok::<_, AppError>(())
        };
        if let Err(error) = result.await {
            tracing::warn!(id, %error, "the settings of the game were not shared");
        }
    }

    async fn share_packs(
        &self,
        instance: &Instance,
        others: impl Iterator<Item = &Instance>,
    ) -> Result<(), AppError> {
        let game = self.dirs.instance(&instance.id)?;
        let mut given = self.store.given_packs(&instance.id)?;
        let mut projects: HashSet<String> = self
            .store
            .content(&instance.id)?
            .iter()
            .filter(|entry| entry.path.starts_with(PACKS))
            .filter_map(|entry| Some(entry.link.as_ref()?.project.clone()))
            .collect();
        let mut offers = Vec::new();
        for other in others {
            let folder = self.dirs.instance(&other.id)?;
            let known = self.store.content(&other.id)?;
            // The packs of a modpack are made for it.
            let modpack = self.store.pack(&other.id)?;
            for name in packs(&folder) {
                let path = format!("{PACKS}/{name}");
                if modpack
                    .as_ref()
                    .is_some_and(|p| p.files.contains_key(&path))
                {
                    continue;
                }
                let known = known.iter().find(|entry| entry.path == path).cloned();
                let link = known.as_ref().and_then(|entry| entry.link.as_ref());
                if link.is_some_and(|link| projects.contains(&link.project)) {
                    continue;
                }
                // One that the user removed here does not come back.
                if given.insert(name.to_lowercase()) {
                    projects.extend(link.map(|link| link.project.clone()));
                    offers.push(Offer {
                        from: folder.join(&path),
                        name,
                        known,
                    });
                }
            }
        }
        let entries = blocking(move || {
            given.extend(packs(&game).iter().map(|name| name.to_lowercase()));
            let mut entries = Vec::new();
            for offer in offers {
                let path = format!("{PACKS}/{}", offer.name);
                let to = inside(&game, &path)?;
                if to.exists() || inside(&game, &disabled_name(&path))?.exists() {
                    continue;
                }
                fs::create_dir_all(game.join(PACKS))?;
                // The same file in both folders does not take more space.
                if fs::hard_link(&offer.from, &to).is_err() {
                    fs::copy(&offer.from, &to)?;
                }
                entries.extend(offer.known);
            }
            Ok((entries, given))
        })
        .await?;
        let (entries, given) = entries;
        self.store.save_content(&instance.id, &[], &entries)?;
        self.store.set_given_packs(&instance.id, &given)
    }
}

fn remove(file: &Path) -> Result<(), AppError> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        InstanceEdit,
        tests::{create, open},
    };

    fn options(text: &str) -> Options {
        Options::parse(&text.replace(' ', "\n"))
    }

    #[test]
    fn values_of_other_versions_are_not_mixed() {
        let old = "version:1343 lang:es_ES key_key.jump:57 fov:0.5 ao:2";
        let new = "version:4000 lang:en_us key_key.jump:key.keyboard.space fov:0.0 ao:true";
        let mut own = options(new);
        own.take(&options(old));
        assert_eq!(
            own,
            options("version:4000 lang:es_es key_key.jump:key.keyboard.space fov:0.5 ao:true")
        );
        let mut own = options(old);
        own.take(&options(&new.replace("en_us", "fr_fr")));
        assert_eq!(own.get("lang"), Some("fr_FR"));
        assert_eq!(own.get("key_key.jump"), Some("57"));

        // The newest game decides the form, and what it does not know in the old form goes away.
        let mut shared = options("version:1343 lang:es_es key_key.jump:30 key_mod:20 fov:0.5");
        let now = options("version:4000 lang:es_es key_key.jump:key.keyboard.space fov:0.5 new:1");
        shared.learn(&now, &now);
        assert_eq!(
            shared,
            options("version:4000 lang:es_es key_key.jump:key.keyboard.space fov:0.5 new:1")
        );
        // An old game does not add its own.
        let old = options("version:1343 key_mod:20 fov:0.7");
        shared.learn(&options("version:1343 key_mod:20 fov:0.5"), &old);
        assert_eq!(shared.get("key_mod"), None);
        assert_eq!(shared.get("fov"), Some("0.7"));
    }

    #[test]
    fn only_what_the_user_changed_is_learnt() {
        let mut shared = options("version:4000 fov:0.5 gamma:1.0 key_mod.a:key.keyboard.b");
        let before = options("version:4000 fov:0.1 gamma:0.2");
        let now = options(
            "version:4000 fov:0.1 gamma:0.3 key_mod.a:key.keyboard.unknown resourcePacks:[]",
        );
        shared.learn(&before, &now);
        assert_eq!(
            shared,
            options("version:4000 fov:0.5 gamma:0.3 key_mod.a:key.keyboard.b")
        );
        let forge = options("version:4000 lastServer:a key_a:key.keyboard.b:CONTROL fov:0.1");
        assert_eq!(forge.for_new(), options("version:4000 fov:0.1"));
    }

    fn turn_on(launcher: &Launcher) {
        let mut settings = launcher.settings().unwrap();
        settings.share = Share {
            options: true,
            resource_packs: true,
            ..Share::default()
        };
        launcher.save_settings(&settings).unwrap();
    }

    fn set_apart(launcher: &Launcher, id: &str, apart: bool) {
        let mut options = launcher.store.get(id).unwrap().options;
        options.apart = Some(apart);
        let edit = InstanceEdit {
            name: id.into(),
            icon: None,
            group: None,
            options,
        };
        launcher.edit(id, edit).unwrap();
    }

    #[tokio::test]
    async fn instances_share_their_settings() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        for name in ["a", "b", "c"] {
            create(&launcher, name);
        }
        let file = |id: &str| launcher.folder(id).unwrap().join(FILE);
        let put = |id: &str, text: &str| fs::write(file(id), text).unwrap();
        let has = |id: &str| fs::read_to_string(file(id)).unwrap();
        let start = async |id: &str| {
            let instance = launcher.store.get(id).unwrap();
            launcher.share_into(&instance).await;
            launcher.remember_options(&instance).await;
        };
        put("a", "version:4000\nfov:0.1\nresourcePacks:[\"x\"]\n");
        put("b", "version:4000\nfov:0.9\ngamma:0.4\n");
        launcher.store.started("a", 5, None).unwrap();

        // Nothing happens until the user wants it.
        start("b").await;
        assert!(has("b").contains("fov:0.9"));
        turn_on(&launcher);
        start("b").await;
        assert_eq!(has("b"), "version:4000\nfov:0.1\ngamma:0.4\n");
        let kept = file("b").with_file_name(BEFORE);
        assert!(fs::read_to_string(kept).unwrap().contains("fov:0.9"));

        // What changes while playing arrives at the others, also at one without settings.
        put("b", "version:4000\nfov:0.3\ngamma:0.4\n");
        launcher.share_from("b").await;
        start("a").await;
        assert_eq!(has("a"), "version:4000\nfov:0.3\nresourcePacks:[\"x\"]\n");
        start("c").await;
        assert_eq!(has("c"), "version:4000\nfov:0.3\ngamma:0.4\n");

        // One that is apart neither gives nor takes, and takes them when it comes back.
        set_apart(&launcher, "c", true);
        put("c", "version:4000\nfov:0.7\n");
        launcher.share_from("c").await;
        start("c").await;
        start("a").await;
        assert!(has("c").contains("fov:0.7") && has("a").contains("fov:0.3"));
        set_apart(&launcher, "c", false);
        start("c").await;
        assert!(has("c").contains("fov:0.3"));
    }

    #[tokio::test]
    async fn instances_share_their_resource_packs() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        for name in ["a", "b"] {
            create(&launcher, name);
        }
        let pack = |id: &str, name: &str| launcher.folder(id).unwrap().join(PACKS).join(name);
        fs::create_dir_all(pack("a", "folder")).unwrap();
        for name in ["one.zip", "two.zip", "off.zip.disabled", "note.txt"] {
            fs::write(pack("a", name), name).unwrap();
        }
        turn_on(&launcher);
        let b = launcher.store.get("b").unwrap();
        launcher.share_into(&b).await;
        assert_eq!(
            packs(&launcher.folder("b").unwrap()),
            ["one.zip", "two.zip"]
        );
        // Removing one is only for this instance, and it does not come back.
        fs::remove_file(pack("b", "one.zip")).unwrap();
        launcher.share_into(&b).await;
        assert_eq!(packs(&launcher.folder("b").unwrap()), ["two.zip"]);
        assert!(pack("a", "one.zip").is_file());
        assert_eq!(launcher.content("b").await.unwrap().items.len(), 1);
    }
}
