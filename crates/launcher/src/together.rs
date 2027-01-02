//! Lists of the game that instances share, if the user wants it: servers, commands and the hotbars
//! saved in creative mode. The settings of the game are in `sharing`.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use basalt_core::error::AppError;

use crate::{
    Launcher, blocking,
    instance::Instance,
    nbt::{self, Compound, Tag},
    sharing::{Share, data_version},
};

const SERVERS: &str = "servers.dat";
const COMMANDS: &str = "command_history.txt";
const HOTBARS: &str = "hotbar.nbt";
/// What an instance had before it took the ones of the others.
const OLD_HOTBARS: &str = "hotbar.old.nbt";
/// The game keeps the same number.
const MOST_COMMANDS: usize = 50;

/// Nothing if there is no file, or if it is a link of the user, which is left alone.
fn read(path: &Path) -> Result<Option<Vec<u8>>, AppError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(fs::read(path)?)),
        Ok(_) => Err(AppError::UnsafePath(path.display().to_string())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let folder = path
        .parent()
        .ok_or_else(|| AppError::UnsafePath(path.display().to_string()))?;
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// The commands of both, without repeating them. Those of `newer` go last, like in the game.
fn join_commands(older: &str, newer: &str) -> String {
    let mut all: Vec<&str> = Vec::new();
    for line in older.lines().chain(newer.lines()) {
        if line.trim().is_empty() {
            continue;
        }
        all.retain(|one| *one != line);
        all.push(line);
    }
    let from = all.len().saturating_sub(MOST_COMMANDS);
    all.iter()
        .skip(from)
        .map(|one| format!("{one}\n"))
        .collect()
}

/// The servers of a file, and everything else it has.
fn servers(bytes: Option<&[u8]>) -> Result<(Compound, Vec<Tag>), AppError> {
    let root = bytes.map(nbt::read).transpose()?.unwrap_or_default();
    let list = match root.get("servers") {
        Some(Tag::List(_, list)) => list.clone(),
        _ => Vec::new(),
    };
    Ok((root, list))
}

fn servers_file(mut root: Compound, list: Vec<Tag>) -> Result<Vec<u8>, AppError> {
    let kind = if list.is_empty() { 0 } else { 10 };
    root.set("servers", Tag::List(kind, list));
    nbt::write(&root)
}

/// The address, except for the last ones that the player wrote, which the game does not list.
fn address(tag: &Tag) -> Option<String> {
    match tag {
        Tag::Compound(one) if !one.flag("hidden") => Some(one.text("ip")?.to_lowercase()),
        _ => None,
    }
}

fn find<'a>(list: &'a [Tag], which: &str) -> Option<&'a Tag> {
    list.iter()
        .find(|one| address(one).as_deref() == Some(which))
}

/// Adds to the shared servers what changed in an instance between `before` and `now`. Without a
/// `before` it never shared them, and it only adds its own.
fn learn_servers(shared: &mut Vec<Tag>, before: Option<&[Tag]>, now: &[Tag]) {
    for one in now {
        let Some(which) = address(one) else { continue };
        let old = before.and_then(|before| find(before, &which));
        let place = shared
            .iter()
            .position(|s| address(s).as_ref() == Some(&which));
        match place {
            Some(place) if old.is_some_and(|old| old != one) => shared[place] = one.clone(),
            // If it was there before, another instance removed it.
            None if old.is_none() => shared.push(one.clone()),
            _ => {}
        }
    }
    let gone: Vec<_> = before
        .into_iter()
        .flatten()
        .filter_map(address)
        .filter(|which| find(now, which).is_none())
        .collect();
    shared.retain(|one| address(one).is_none_or(|which| !gone.contains(&which)));
}

/// Leaves in an instance the shared servers, in the order that it had.
fn take_servers(own: &mut Vec<Tag>, shared: &[Tag]) {
    own.retain_mut(|one| {
        let Some(which) = address(one) else {
            return true;
        };
        let new = find(shared, &which);
        if let Some(new) = new {
            *one = new.clone();
        }
        new.is_some()
    });
    let end = own
        .iter()
        .rposition(|one| address(one).is_some())
        .map_or(0, |last| last + 1);
    let missing: Vec<_> = shared
        .iter()
        .filter(|one| address(one).is_some_and(|which| find(own, &which).is_none()))
        .cloned()
        .collect();
    own.splice(end..end, missing);
}

fn hotbars_version(bytes: &[u8]) -> Result<i64, AppError> {
    Ok(nbt::read(bytes)?.number("DataVersion").unwrap_or(0))
}

/// Where the lists of an instance are.
struct Lists {
    shared: PathBuf,
    game: PathBuf,
    /// Copy of the last ones that were compared with the shared ones.
    seen: PathBuf,
}

impl Lists {
    /// After playing, its commands are the last ones.
    fn learn_commands(&self) -> Result<(), AppError> {
        self.add_commands(true)
    }

    /// Before playing, nobody knows when they were written, so the shared ones are newer.
    fn keep_commands(&self) -> Result<(), AppError> {
        self.add_commands(false)
    }

    fn add_commands(&self, newer: bool) -> Result<(), AppError> {
        let Some(own) = read(&self.game.join(COMMANDS))? else {
            return Ok(());
        };
        let file = self.shared.join(COMMANDS);
        let shared = read(&file)?.unwrap_or_default();
        let (old, own) = (
            String::from_utf8_lossy(&shared),
            String::from_utf8_lossy(&own),
        );
        let all = if newer {
            join_commands(&old, &own)
        } else {
            join_commands(&own, &old)
        };
        if all.as_bytes() == shared {
            return Ok(());
        }
        write(&file, all.as_bytes())
    }

    fn apply_commands(&self) -> Result<(), AppError> {
        let Some(shared) = read(&self.shared.join(COMMANDS))? else {
            return Ok(());
        };
        let file = self.game.join(COMMANDS);
        if read(&file)?.as_ref() == Some(&shared) {
            return Ok(());
        }
        write(&file, &shared)
    }

    fn learn_servers(&self) -> Result<(), AppError> {
        // Without its file nothing was removed: the game has not written it yet.
        let Some(own) = read(&self.game.join(SERVERS))? else {
            return Ok(());
        };
        let (_, now) = servers(Some(&own))?;
        let before = read(&self.seen.join(SERVERS))?;
        let before = before.map(|b| servers(Some(&b))).transpose()?;
        let file = self.shared.join(SERVERS);
        let old = read(&file)?;
        let (root, mut list) = servers(old.as_deref())?;
        learn_servers(&mut list, before.as_ref().map(|(_, b)| b.as_slice()), &now);
        let new = servers_file(root, list)?;
        if old.as_ref() != Some(&new) {
            write(&file, &new)?;
        }
        write(&self.seen.join(SERVERS), &own)
    }

    fn apply_servers(&self) -> Result<(), AppError> {
        let Some(shared) = read(&self.shared.join(SERVERS))? else {
            return Ok(());
        };
        let (_, shared) = servers(Some(&shared))?;
        let file = self.game.join(SERVERS);
        let old = read(&file)?;
        let (root, before) = servers(old.as_deref())?;
        let mut list = before.clone();
        take_servers(&mut list, &shared);
        if list == before {
            return Ok(());
        }
        let new = servers_file(root, list)?;
        write(&file, &new)?;
        write(&self.seen.join(SERVERS), &new)
    }

    fn learn_hotbars(&self) -> Result<(), AppError> {
        let Some(own) = read(&self.game.join(HOTBARS))? else {
            return Ok(());
        };
        let version = hotbars_version(&own)?;
        let file = self.shared.join(HOTBARS);
        let seen = self.seen.join(HOTBARS);
        let learnt = match (read(&file)?, read(&seen)?) {
            (None, _) => true,
            // An older game does not know the items of a newer one.
            (Some(shared), Some(before)) => before != own && version >= hotbars_version(&shared)?,
            // It never shared them, so they are not changes.
            (Some(_), None) => return Ok(()),
        };
        if learnt {
            write(&file, &own)?;
        }
        write(&seen, &own)
    }

    fn apply_hotbars(&self) -> Result<(), AppError> {
        let Some(shared) = read(&self.shared.join(HOTBARS))? else {
            return Ok(());
        };
        // Until it is played once, nobody knows which items it has.
        let Some(version) = data_version(&self.game)? else {
            return Ok(());
        };
        if hotbars_version(&shared)? > i64::from(version) {
            return Ok(());
        }
        let file = self.game.join(HOTBARS);
        let seen = self.seen.join(HOTBARS);
        match read(&file)? {
            Some(own) if own == shared => {}
            Some(own) => {
                if read(&seen)?.is_none() {
                    write(&self.game.join(OLD_HOTBARS), &own)?;
                }
                write(&file, &shared)?;
            }
            None => write(&file, &shared)?,
        }
        write(&seen, &shared)
    }
}

type Step = fn(&Lists) -> Result<(), AppError>;

/// Does it with each list that is shared. A problem with one does not stop the others.
fn each(share: Share, lists: &Lists, steps: [Step; 3]) {
    let wanted = [share.servers, share.commands, share.hotbars];
    for (step, _) in steps.iter().zip(wanted).filter(|(_, wanted)| *wanted) {
        if let Err(error) = step(lists) {
            tracing::warn!(folder = %lists.game.display(), %error, "a list was not shared");
        }
    }
}
const LEARN: [Step; 3] = [
    Lists::learn_servers,
    Lists::learn_commands,
    Lists::learn_hotbars,
];
/// Before playing.
const CATCH_UP: [Step; 3] = [
    Lists::learn_servers,
    Lists::keep_commands,
    Lists::learn_hotbars,
];
const APPLY: [Step; 3] = [
    Lists::apply_servers,
    Lists::apply_commands,
    Lists::apply_hotbars,
];

impl Launcher {
    fn lists_of(&self, id: &str) -> Result<Lists, AppError> {
        Ok(Lists {
            shared: self.dirs.root().join("shared"),
            game: self.dirs.instance(id)?,
            seen: self.dirs.run(id)?,
        })
    }

    /// What has to be done so an instance has what the others share.
    fn lists_work(
        &self,
        instance: &Instance,
        share: Share,
    ) -> Result<impl FnOnce() + Send + 'static, AppError> {
        let own = self.lists_of(&instance.id)?;
        let mut all = self.store.list()?;
        all.retain(|one| !one.options.is_apart());
        // The newest one decides the order, and its hotbars are the first ones.
        all.sort_by_key(|one| std::cmp::Reverse(one.last_played));
        let all: Vec<_> = all
            .iter()
            .map(|one| self.lists_of(&one.id))
            .collect::<Result<_, _>>()?;
        Ok(move || {
            let only = |servers, commands, hotbars| Share {
                servers,
                commands,
                hotbars,
                ..Share::default()
            };
            let missing = |name: &str| !own.shared.join(name).exists();
            // The first time everyone gives its own.
            let first = only(
                share.servers && missing(SERVERS),
                false,
                share.hotbars && missing(HOTBARS),
            );
            for one in &all {
                each(first, one, LEARN);
            }
            if share.commands && missing(COMMANDS) {
                for one in all.iter().rev() {
                    each(only(false, true, false), one, LEARN);
                }
            }
            each(share, &own, CATCH_UP);
            each(share, &own, APPLY);
        })
    }

    /// Brings to an instance the lists that the others share. A problem here never stops the game.
    pub(crate) async fn share_lists_into(&self, instance: &Instance) {
        let result = async {
            let share = self.store.settings()?.share;
            if !share.any_list() || instance.options.is_apart() {
                return Ok(());
            }
            let _moving = self.moving.lock().await;
            let work = self.lists_work(instance, share)?;
            blocking(move || {
                work();
                Ok(())
            })
            .await
        };
        if let Err(error) = result.await {
            tracing::warn!(id = instance.id, %error, "the shared lists were not applied");
        }
    }

    /// Learns what changed in the lists while playing.
    pub(crate) async fn share_lists_from(&self, id: &str) {
        let result = async {
            // The user may have changed it while playing.
            let share = self.store.settings()?.share;
            if !share.any_list() || self.store.get(id)?.options.is_apart() {
                return Ok(());
            }
            let _moving = self.moving.lock().await;
            let lists = self.lists_of(id)?;
            blocking(move || {
                each(share, &lists, LEARN);
                Ok(())
            })
            .await
        };
        if let Err(error) = result.await {
            tracing::warn!(id, %error, "the lists of the game were not shared");
        }
    }

    /// Leaves in an instance the shared servers, also after changing its own. Not while playing.
    pub(crate) async fn share_servers(&self, id: &str) -> Result<(), AppError> {
        let instance = self.store.get(id)?;
        if !self.store.settings()?.share.servers || instance.options.is_apart() {
            return Ok(());
        }
        let share = Share {
            servers: true,
            ..Share::default()
        };
        let work = self.lists_work(&instance, share)?;
        match self
            .on_files(id, move |_| {
                work();
                Ok(())
            })
            .await
        {
            Err(AppError::Busy(_)) => Ok(()),
            result => result,
        }
    }

    /// Starts again with the lists that were not shared until now.
    pub(crate) fn forget_shared_lists(&self, before: Share, now: Share) -> Result<(), AppError> {
        let new = [
            (SERVERS, now.servers && !before.servers),
            (COMMANDS, now.commands && !before.commands),
            (HOTBARS, now.hotbars && !before.hotbars),
        ];
        let instances = self.store.list()?;
        for (name, _) in new.iter().filter(|(_, new)| *new) {
            remove(&self.dirs.root().join("shared").join(name))?;
            for instance in &instances {
                remove(&self.lists_of(&instance.id)?.seen.join(name))?;
            }
        }
        Ok(())
    }

    /// The instance was apart: it adds its servers and takes the hotbars of the others.
    pub(crate) fn join_shared_lists(&self, id: &str) -> Result<(), AppError> {
        let seen = self.lists_of(id)?.seen;
        remove(&seen.join(SERVERS))?;
        remove(&seen.join(HOTBARS))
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
        ServerPlace,
        tests::{create, open},
    };

    fn server(name: &str, ip: &str) -> Tag {
        let mut one = Compound::default();
        one.set("name", nbt::text(name));
        one.set("ip", nbt::text(ip));
        Tag::Compound(one)
    }
    fn hidden(ip: &str) -> Tag {
        let Tag::Compound(mut one) = server("", ip) else {
            unreachable!()
        };
        one.set("hidden", Tag::Byte(1));
        Tag::Compound(one)
    }
    fn hotbars(version: i32, item: &str) -> Vec<u8> {
        let mut root = Compound::default();
        root.set("DataVersion", Tag::Int(version));
        root.set("0", Tag::List(8, vec![nbt::text(item)]));
        nbt::write(&root).unwrap()
    }

    #[test]
    fn commands_are_joined_without_repeating_them() {
        assert_eq!(join_commands("/a\n/b\n\n", "/c\n/a\n"), "/b\n/c\n/a\n");
        let many: String = (0..60).map(|n| format!("/{n}\n")).collect();
        let joined = join_commands(&many, "/last");
        assert_eq!(joined.lines().count(), MOST_COMMANDS);
        assert!(joined.starts_with("/11\n") && joined.ends_with("/59\n/last\n"));
    }

    #[test]
    fn servers_are_joined_by_their_address() {
        let (a, b, c) = (
            server("A", "a.net"),
            server("B", "b.net"),
            server("C", "c.net"),
        );
        let mut shared = vec![a.clone(), b.clone()];
        // The first time it only adds.
        learn_servers(
            &mut shared,
            None,
            &[server("Other", "A.net"), c.clone(), hidden("x")],
        );
        assert_eq!(shared, [a.clone(), b.clone(), c.clone()]);
        // Then it renames, removes and adds.
        let now = [server("New", "a.net"), server("D", "d.net")];
        learn_servers(&mut shared, Some(&[a.clone(), c.clone()]), &now);
        assert_eq!(shared, [now[0].clone(), b.clone(), now[1].clone()]);
        // One that others removed does not come back.
        learn_servers(
            &mut shared,
            Some(std::slice::from_ref(&c)),
            std::slice::from_ref(&c),
        );
        assert_eq!(shared.len(), 3);

        let mut own = vec![c, server("Mine", "b.net"), hidden("x")];
        take_servers(&mut own, &shared);
        assert_eq!(own, [b, now[0].clone(), now[1].clone(), hidden("x")]);
    }

    #[tokio::test]
    async fn instances_share_their_lists() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        for name in ["a", "b", "new"] {
            create(&launcher, name);
        }
        let file = |id: &str, name: &str| launcher.folder(id).unwrap().join(name);
        let put = |id: &str, name: &str, bytes: &[u8]| fs::write(file(id, name), bytes).unwrap();
        let start = async |id: &str| {
            let instance = launcher.store.get(id).unwrap();
            launcher.share_lists_into(&instance).await;
        };
        let names = async |id: &str| -> Vec<String> {
            let list = launcher.servers(id).await.unwrap();
            list.into_iter().map(|one| one.name).collect()
        };
        for (id, version) in [("a", 4000), ("b", 3000)] {
            put(id, "options.txt", format!("version:{version}\n").as_bytes());
            put(id, HOTBARS, &hotbars(version, id));
            put(id, COMMANDS, format!("/{id}\n").as_bytes());
            let list = vec![server(id, &format!("{id}.net"))];
            put(
                id,
                SERVERS,
                &servers_file(Compound::default(), list).unwrap(),
            );
        }
        launcher.store.started("a", 5, None).unwrap();

        // Nothing happens until the user wants it.
        start("b").await;
        assert_eq!(names("b").await, ["b"]);

        let mut settings = launcher.settings().unwrap();
        settings.share = Share {
            servers: true,
            commands: true,
            hotbars: true,
            ..Share::default()
        };
        launcher.save_settings(&settings).unwrap();
        assert_eq!(names("new").await, ["a", "b"]);
        start("b").await;
        assert_eq!(names("b").await, ["b", "a"]);
        assert_eq!(fs::read(file("b", COMMANDS)).unwrap(), b"/b\n/a\n");
        // The items of a newer game do not go to an older one, nor to one that was never played.
        assert_eq!(fs::read(file("b", HOTBARS)).unwrap(), hotbars(3000, "b"));
        start("new").await;
        assert!(!file("new", HOTBARS).exists());

        // Removing one here removes it everywhere.
        let which = ServerPlace {
            index: 0,
            address: "b.net".into(),
        };
        launcher.remove_server("b", which).await.unwrap();
        assert_eq!(names("a").await, ["a"]);
        launcher
            .save_server("new", None, "c", "c.net")
            .await
            .unwrap();
        assert_eq!(names("b").await, ["a", "c"]);

        // What changes while playing arrives at the others.
        put("b", "options.txt", b"version:4000\n");
        start("b").await;
        assert_eq!(fs::read(file("b", HOTBARS)).unwrap(), hotbars(4000, "a"));
        assert_eq!(
            fs::read(file("b", OLD_HOTBARS)).unwrap(),
            hotbars(3000, "b")
        );
        put("b", HOTBARS, &hotbars(4000, "changed"));
        put("b", COMMANDS, b"/a\n/b\n/new\n");
        launcher.share_lists_from("b").await;
        start("a").await;
        assert_eq!(
            fs::read(file("a", HOTBARS)).unwrap(),
            hotbars(4000, "changed")
        );
        assert_eq!(fs::read(file("a", COMMANDS)).unwrap(), b"/a\n/b\n/new\n");

        // A list that cannot be read is left as it is.
        put("a", SERVERS, b"damaged");
        start("a").await;
        assert_eq!(fs::read(file("a", SERVERS)).unwrap(), b"damaged");
        assert_eq!(names("b").await, ["a", "c"]);
    }
}
