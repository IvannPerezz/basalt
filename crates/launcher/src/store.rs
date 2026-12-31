//! Instances and settings on disk.

use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use basalt_core::error::AppError;
use basalt_loaders::Loader;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::{
    Crash,
    content::{Change, Entry, Game, PackState},
    instance::{Instance, LoaderVersionId},
    recent::Joined,
    settings::Settings,
};

/// Each entry upgrades the database by one version. Never change one that was released.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE instances (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        icon BLOB,
        category TEXT,
        game TEXT NOT NULL,
        loader TEXT,
        loader_version TEXT,
        options TEXT NOT NULL,
        installed INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        last_played INTEGER,
        played_seconds INTEGER NOT NULL DEFAULT 0,
        crash TEXT,
        pid INTEGER,
        pid_started INTEGER,
        CHECK ((loader IS NULL) = (loader_version IS NULL))
    ) STRICT;
    CREATE TABLE settings (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        value TEXT NOT NULL
    ) STRICT;
",
    "
    CREATE TABLE content (
        instance TEXT NOT NULL REFERENCES instances (id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        value TEXT NOT NULL,
        PRIMARY KEY (instance, path)
    ) STRICT;
    -- 'done' only when every file and row is in its place.
    CREATE TABLE changes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        instance TEXT NOT NULL REFERENCES instances (id) ON DELETE CASCADE,
        value TEXT NOT NULL,
        done INTEGER NOT NULL DEFAULT 0
    ) STRICT;
",
    "
    CREATE TABLE packs (
        instance TEXT PRIMARY KEY REFERENCES instances (id) ON DELETE CASCADE,
        link TEXT NOT NULL,
        files TEXT NOT NULL
    ) STRICT;
    -- Its files are still arriving. If something interrupts it, there is nothing to keep.
    ALTER TABLE instances ADD COLUMN unfinished INTEGER NOT NULL DEFAULT 0;
",
    "
    CREATE TABLE skins (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        slim INTEGER NOT NULL,
        texture BLOB NOT NULL
    ) STRICT;
",
    "
    -- Folders of servers, for their plugins. 'last' is the change that can be undone.
    CREATE TABLE plugin_servers (
        id TEXT PRIMARY KEY,
        value TEXT NOT NULL,
        last TEXT
    ) STRICT;
",
    "
    -- Names of the resource packs of other instances that it already received.
    ALTER TABLE instances ADD COLUMN given_packs TEXT NOT NULL DEFAULT '[]';
    -- The last servers that were joined.
    CREATE TABLE joined_servers (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        value TEXT NOT NULL
    ) STRICT;
",
    "
    -- An item is a project, so its new versions stay in the group, or the path of an unknown file.
    CREATE TABLE content_groups (
        instance TEXT NOT NULL REFERENCES instances (id) ON DELETE CASCADE,
        item TEXT NOT NULL,
        name TEXT NOT NULL,
        PRIMARY KEY (instance, item)
    ) STRICT;
",
    "
    ALTER TABLE skins ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE skins ADD COLUMN category TEXT;
    -- The cape that goes with it: empty for none, and NULL to leave the one that is worn.
    ALTER TABLE skins ADD COLUMN cape TEXT;
    -- Each skin once, with the last time that the account wore it.
    CREATE TABLE worn_skins (
        account TEXT NOT NULL,
        slim INTEGER NOT NULL,
        texture BLOB NOT NULL,
        worn_at INTEGER NOT NULL,
        PRIMARY KEY (account, slim, texture)
    ) STRICT;
",
];

const COLUMNS: &str = "id, name, icon, category, game, loader, loader_version, options, installed,
    created_at, last_played, played_seconds, crash,
    (SELECT link FROM packs WHERE instance = instances.id)";

/// A game that was running. The process id alone could belong to another program later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Process {
    pub pid: u32,
    /// Unix time in seconds, as the system reports it.
    pub started: u64,
}

pub(crate) struct SkinRow {
    pub id: u32,
    pub name: String,
    pub slim: bool,
    pub texture: Vec<u8>,
    pub favorite: bool,
    pub category: Option<String>,
    pub cape: Option<String>,
}

pub(crate) struct WornRow {
    pub slim: bool,
    pub texture: Vec<u8>,
    pub at: u64,
}

pub(crate) struct Store {
    db: Mutex<Connection>,
}

#[allow(clippy::needless_pass_by_value)] // For `map_err`.
fn database(error: rusqlite::Error) -> AppError {
    AppError::Internal(format!("database: {error}"))
}

fn json(value: &impl serde::Serialize) -> Result<String, AppError> {
    serde_json::to_string(value).map_err(|e| AppError::Internal(e.to_string()))
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let mut db = Connection::open(path).map_err(database)?;
        db.pragma_update(None, "journal_mode", "wal")
            .map_err(database)?;
        db.pragma_update(None, "foreign_keys", true)
            .map_err(database)?;
        let version: u32 = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(database)?;
        let version = version as usize;
        if version > MIGRATIONS.len() {
            return Err(AppError::InvalidData(
                "the data was saved by a newer version of the launcher".into(),
            ));
        }
        for (done, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            let step = db.transaction().map_err(database)?;
            step.execute_batch(migration).map_err(database)?;
            step.pragma_update(None, "user_version", (done + 1).cast_signed())
                .map_err(database)?;
            step.commit().map_err(database)?;
        }
        Ok(Self { db: Mutex::new(db) })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        // Every write is a statement or a transaction, so a panic leaves nothing half done.
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn list(&self) -> Result<Vec<Instance>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare(&format!("SELECT {COLUMNS} FROM instances ORDER BY rowid"))
            .map_err(database)?;
        let rows = query.query_map([], instance).map_err(database)?;
        rows.collect::<Result<_, _>>().map_err(database)
    }

    pub fn get(&self, id: &str) -> Result<Instance, AppError> {
        self.db()
            .query_row(
                &format!("SELECT {COLUMNS} FROM instances WHERE id = ?1"),
                [id],
                instance,
            )
            .optional()
            .map_err(database)?
            .ok_or_else(|| AppError::NotFound(format!("instance {id}")))
    }

    pub fn add(&self, new: &Instance) -> Result<(), AppError> {
        self.db()
            .execute(
                "INSERT INTO instances (id, name, icon, category, game, loader, loader_version,
                 options, installed, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    new.id,
                    new.name,
                    new.icon,
                    new.group,
                    new.game,
                    new.loader.as_ref().map(|l| l.kind.id()),
                    new.loader.as_ref().map(|l| &l.version),
                    json(&new.options)?,
                    new.installed,
                    new.created_at.cast_signed(),
                ],
            )
            .map_err(database)?;
        Ok(())
    }

    pub fn set_unfinished(&self, id: &str, unfinished: bool) -> Result<(), AppError> {
        self.write(
            "UPDATE instances SET unfinished = ?2 WHERE id = ?1",
            params![id, unfinished],
        )
    }

    /// Instances that something interrupted while they were being created.
    pub fn never_finished(&self) -> Result<Vec<String>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare("SELECT id FROM instances WHERE unfinished = 1")
            .map_err(database)?;
        let rows = query.query_map([], |row| row.get(0)).map_err(database)?;
        rows.collect::<Result<_, _>>().map_err(database)
    }

    /// What the modpack of an instance put in it.
    pub fn pack(&self, id: &str) -> Result<Option<PackState>, AppError> {
        let found: Option<(String, String)> = self
            .db()
            .query_row(
                "SELECT link, files FROM packs WHERE instance = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(database)?;
        found
            .map(|(link, files)| {
                Ok(PackState {
                    link: serde_json::from_str(&link)?,
                    files: serde_json::from_str(&files)?,
                })
            })
            .transpose()
            .map_err(|e: serde_json::Error| AppError::InvalidData(format!("pack of {id}: {e}")))
    }

    pub fn set_pack(&self, id: &str, pack: Option<&PackState>) -> Result<(), AppError> {
        let mut db = self.db();
        let all = db.transaction().map_err(database)?;
        set_pack(&all, id, pack)?;
        all.commit().map_err(database)
    }

    /// Saves what the user can edit.
    pub fn edit(&self, changed: &Instance) -> Result<(), AppError> {
        self.write(
            "UPDATE instances SET name = ?2, icon = ?3, category = ?4, options = ?5 WHERE id = ?1",
            params![
                changed.id,
                changed.name,
                changed.icon,
                changed.group,
                json(&changed.options)?
            ],
        )
    }

    pub fn remove(&self, id: &str) -> Result<(), AppError> {
        self.write("DELETE FROM instances WHERE id = ?1", [id])
    }

    pub fn set_installed(&self, id: &str, installed: bool) -> Result<(), AppError> {
        self.write(
            "UPDATE instances SET installed = ?2 WHERE id = ?1",
            params![id, installed],
        )
    }

    pub fn started(&self, id: &str, now: u64, process: Option<Process>) -> Result<(), AppError> {
        self.write(
            "UPDATE instances SET last_played = ?2, crash = NULL, pid = ?3, pid_started = ?4
             WHERE id = ?1",
            params![
                id,
                now.cast_signed(),
                process.map(|p| p.pid),
                process.map(|p| p.started.cast_signed())
            ],
        )
    }

    pub fn ended(&self, id: &str, seconds: u64, crash: Option<&Crash>) -> Result<(), AppError> {
        self.write(
            "UPDATE instances SET played_seconds = played_seconds + ?2, crash = ?3, pid = NULL,
             pid_started = NULL WHERE id = ?1",
            params![id, seconds.cast_signed(), crash.map(json).transpose()?],
        )
    }

    /// Games that were running the last time.
    pub fn processes(&self) -> Result<Vec<(String, Process)>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare("SELECT id, pid, pid_started FROM instances WHERE pid IS NOT NULL")
            .map_err(database)?;
        let rows = query
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    Process {
                        pid: row.get(1)?,
                        started: row.get::<_, i64>(2)?.cast_unsigned(),
                    },
                ))
            })
            .map_err(database)?;
        rows.collect::<Result<_, _>>().map_err(database)
    }

    pub fn settings(&self) -> Result<Settings, AppError> {
        let stored: Option<String> = self
            .db()
            .query_row("SELECT value FROM settings", [], |row| row.get(0))
            .optional()
            .map_err(database)?;
        Ok(stored.map_or_else(Settings::default, |text| Settings::parse(&text)))
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), AppError> {
        self.write(
            "INSERT INTO settings (id, value) VALUES (0, ?1)
             ON CONFLICT (id) DO UPDATE SET value = ?1",
            [json(settings)?],
        )
    }

    pub fn joined(&self) -> Result<Vec<Joined>, AppError> {
        let stored: Option<String> = self
            .db()
            .query_row("SELECT value FROM joined_servers", [], |row| row.get(0))
            .optional()
            .map_err(database)?;
        // They are only a help: without them nothing is lost.
        Ok(stored
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    pub fn set_joined(&self, servers: &[Joined]) -> Result<(), AppError> {
        self.write(
            "INSERT INTO joined_servers (id, value) VALUES (0, ?1)
             ON CONFLICT (id) DO UPDATE SET value = ?1",
            [json(&servers)?],
        )
    }

    pub fn given_packs(&self, id: &str) -> Result<BTreeSet<String>, AppError> {
        let text: String = self
            .db()
            .query_row(
                "SELECT given_packs FROM instances WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .map_err(database)?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }

    pub fn set_given_packs(&self, id: &str, names: &BTreeSet<String>) -> Result<(), AppError> {
        self.write(
            "UPDATE instances SET given_packs = ?2 WHERE id = ?1",
            params![id, json(names)?],
        )
    }

    /// Content of an instance the last time it was read.
    pub fn content(&self, id: &str) -> Result<Vec<Entry>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare("SELECT value FROM content WHERE instance = ?1 ORDER BY path")
            .map_err(database)?;
        let rows = query
            .query_map([id], |row| row.get::<_, String>(0))
            .map_err(database)?;
        let rows: Vec<String> = rows.collect::<Result<_, _>>().map_err(database)?;
        // One that cannot be read is found again on the disk.
        Ok(rows
            .iter()
            .filter_map(|text| serde_json::from_str(text).ok())
            .collect())
    }

    pub fn content_groups(&self, id: &str) -> Result<HashMap<String, String>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare("SELECT item, name FROM content_groups WHERE instance = ?1")
            .map_err(database)?;
        let rows = query
            .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(database)?;
        rows.collect::<Result<_, _>>().map_err(database)
    }

    pub fn set_content_groups(
        &self,
        id: &str,
        items: &[String],
        name: Option<&str>,
    ) -> Result<(), AppError> {
        let mut db = self.db();
        let all = db.transaction().map_err(database)?;
        for item in items {
            match name {
                Some(name) => all.execute(
                    "INSERT OR REPLACE INTO content_groups (instance, item, name)
                     VALUES (?1, ?2, ?3)",
                    [id, item, name],
                ),
                None => all.execute(
                    "DELETE FROM content_groups WHERE instance = ?1 AND item = ?2",
                    [id, item],
                ),
            }
            .map_err(database)?;
        }
        all.commit().map_err(database)
    }

    pub fn copy_content_groups(&self, from: &str, to: &str) -> Result<(), AppError> {
        self.write(
            "INSERT INTO content_groups (instance, item, name)
             SELECT ?2, item, name FROM content_groups WHERE instance = ?1",
            [from, to],
        )
    }

    /// Files that no source knew are asked about again.
    pub fn forget_lookups(&self) -> Result<(), AppError> {
        self.write(
            "UPDATE content SET value = json_set(value, '$.looked_up', json('false'))
             WHERE json_extract(value, '$.link') IS NULL",
            [],
        )
    }

    /// Forgets some files of an instance and saves others.
    pub fn save_content(
        &self,
        id: &str,
        gone: &[String],
        entries: &[Entry],
    ) -> Result<(), AppError> {
        let mut db = self.db();
        let all = db.transaction().map_err(database)?;
        replace_content(&all, id, gone, entries)?;
        all.commit().map_err(database)
    }

    /// Servers and their last change, as they were saved.
    pub fn plugin_servers<S, L>(&self) -> Result<Vec<(S, Option<L>)>, AppError>
    where
        S: serde::de::DeserializeOwned,
        L: serde::de::DeserializeOwned,
    {
        let db = self.db();
        let mut query = db
            .prepare("SELECT value, last FROM plugin_servers")
            .map_err(database)?;
        let rows = query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        });
        let rows: Vec<_> = rows.and_then(Iterator::collect).map_err(database)?;
        rows.into_iter()
            .map(|(value, last)| {
                let server = serde_json::from_str(&value)
                    .map_err(|e| AppError::InvalidData(format!("saved server: {e}")))?;
                Ok((
                    server,
                    last.and_then(|text| serde_json::from_str(&text).ok()),
                ))
            })
            .collect()
    }

    pub fn save_plugin_server(
        &self,
        id: &str,
        value: &impl serde::Serialize,
    ) -> Result<(), AppError> {
        self.write(
            "INSERT INTO plugin_servers (id, value) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET value = excluded.value",
            params![id, json(value)?],
        )
    }

    pub fn set_plugin_change(
        &self,
        id: &str,
        last: Option<&impl serde::Serialize>,
    ) -> Result<(), AppError> {
        let last = last.map(json).transpose()?;
        self.write(
            "UPDATE plugin_servers SET last = ?2 WHERE id = ?1",
            params![id, last],
        )
    }

    pub fn remove_plugin_server(&self, id: &str) -> Result<(), AppError> {
        self.write("DELETE FROM plugin_servers WHERE id = ?1", [id])
    }

    /// The newest is first.
    pub fn skins(&self) -> Result<Vec<SkinRow>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare(
                "SELECT id, name, slim, texture, favorite, category, cape
                 FROM skins ORDER BY id DESC",
            )
            .map_err(database)?;
        let rows = query.query_map([], |row| {
            Ok(SkinRow {
                id: row.get(0)?,
                name: row.get(1)?,
                slim: row.get(2)?,
                texture: row.get(3)?,
                favorite: row.get(4)?,
                category: row.get(5)?,
                cape: row.get(6)?,
            })
        });
        rows.and_then(Iterator::collect).map_err(database)
    }

    /// The identifier of the row does not matter: it is a new one.
    pub fn add_skin(&self, skin: &SkinRow) -> Result<(), AppError> {
        self.write(
            "INSERT INTO skins (name, slim, texture, favorite, category, cape)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                skin.name,
                skin.slim,
                skin.texture,
                skin.favorite,
                skin.category,
                skin.cape
            ],
        )
    }

    /// Changes everything but its texture. Returns whether it was there.
    pub fn edit_skin(&self, skin: &SkinRow) -> Result<bool, AppError> {
        let changed = self.db().execute(
            "UPDATE skins SET name = ?2, slim = ?3, favorite = ?4, category = ?5, cape = ?6
             WHERE id = ?1",
            params![
                skin.id,
                skin.name,
                skin.slim,
                skin.favorite,
                skin.category,
                skin.cape
            ],
        );
        Ok(changed.map_err(database)? > 0)
    }

    /// The last one first.
    pub fn worn_skins(&self, account: &str) -> Result<Vec<WornRow>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare(
                "SELECT slim, texture, worn_at FROM worn_skins WHERE account = ?1
                 ORDER BY worn_at DESC, rowid DESC",
            )
            .map_err(database)?;
        let rows = query.query_map([account], |row| {
            Ok(WornRow {
                slim: row.get(0)?,
                texture: row.get(1)?,
                at: row.get::<_, i64>(2)?.cast_unsigned(),
            })
        });
        rows.and_then(Iterator::collect).map_err(database)
    }

    pub fn forget_worn_skins(&self, account: &str) -> Result<(), AppError> {
        self.write("DELETE FROM worn_skins WHERE account = ?1", [account])
    }

    pub fn wore_skin(&self, account: &str, skin: &WornRow) -> Result<(), AppError> {
        self.write(
            "INSERT INTO worn_skins (account, slim, texture, worn_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT DO UPDATE SET worn_at = excluded.worn_at",
            params![account, skin.slim, skin.texture, skin.at.cast_signed()],
        )
    }

    pub fn remove_skin(&self, id: u32) -> Result<(), AppError> {
        self.write("DELETE FROM skins WHERE id = ?1", [id])
    }

    pub fn begin_change(&self, id: &str, change: &Change) -> Result<i64, AppError> {
        let db = self.db();
        db.execute(
            "INSERT INTO changes (instance, value) VALUES (?1, ?2)",
            params![id, json(change)?],
        )
        .map_err(database)?;
        Ok(db.last_insert_rowid())
    }

    /// The files are in their place: saves what is there now.
    pub fn end_change(&self, id: &str, number: i64, change: &Change) -> Result<(), AppError> {
        let mut db = self.db();
        let all = db.transaction().map_err(database)?;
        replace_content(&all, id, &paths(&change.before), &change.after)?;
        if let Some((_, new)) = &change.games {
            set_game(&all, id, new)?;
        }
        if let Some((_, new)) = &change.packs {
            set_pack(&all, id, new.as_ref())?;
        }
        all.execute("UPDATE changes SET done = 1 WHERE id = ?1", [number])
            .map_err(database)?;
        all.commit().map_err(database)
    }

    /// From now on, and until [`Self::drop_change`], opening the launcher takes the change back.
    pub fn reopen_change(&self, number: i64) -> Result<(), AppError> {
        self.write("UPDATE changes SET done = 0 WHERE id = ?1", [number])
    }

    /// The files are as they were before the change.
    pub fn drop_change(&self, id: &str, number: i64, change: &Change) -> Result<(), AppError> {
        let mut db = self.db();
        let all = db.transaction().map_err(database)?;
        replace_content(&all, id, &paths(&change.after), &change.before)?;
        if let Some((old, _)) = &change.games {
            set_game(&all, id, old)?;
        }
        if let Some((old, _)) = &change.packs {
            set_pack(&all, id, old.as_ref())?;
        }
        all.execute("DELETE FROM changes WHERE id = ?1", [number])
            .map_err(database)?;
        all.commit().map_err(database)
    }

    /// Changes of an instance, newest first.
    pub fn changes(&self, id: &str) -> Result<Vec<(i64, Change)>, AppError> {
        self.read_changes("WHERE instance = ?1 AND done = 1 ORDER BY id DESC", &[id])
            .map(|all| all.into_iter().map(|(_, n, change)| (n, change)).collect())
    }

    /// Changes that something interrupted, with their instance.
    pub fn unfinished(&self) -> Result<Vec<(String, i64, Change)>, AppError> {
        self.read_changes("WHERE done = 0 ORDER BY id DESC", &[])
    }

    /// Whether a change that can be taken back keeps files there.
    pub fn uses_folder(&self, id: &str, folder: &str) -> Result<bool, AppError> {
        let all = self.read_changes("WHERE instance = ?1", &[id])?;
        Ok(all.iter().any(|(_, _, change)| change.folder == folder))
    }

    fn read_changes(
        &self,
        which: &str,
        values: &[&str],
    ) -> Result<Vec<(String, i64, Change)>, AppError> {
        let db = self.db();
        let mut query = db
            .prepare(&format!("SELECT instance, id, value FROM changes {which}"))
            .map_err(database)?;
        let rows = query
            .query_map(rusqlite::params_from_iter(values), |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?))
            })
            .map_err(database)?;
        rows.map(|row| {
            let (instance, number, text) = row.map_err(database)?;
            let change = serde_json::from_str(&text)
                .map_err(|e| AppError::InvalidData(format!("change {number}: {e}")))?;
            Ok((instance, number, change))
        })
        .collect()
    }

    /// Taking it back failed, and nothing moved.
    pub fn finish_again(&self, number: i64) -> Result<(), AppError> {
        self.write("UPDATE changes SET done = 1 WHERE id = ?1", [number])
    }

    /// Forgets a change that can no longer be undone.
    pub fn forget_change(&self, number: i64) -> Result<(), AppError> {
        self.write("DELETE FROM changes WHERE id = ?1", [number])
    }

    fn write(&self, statement: &str, values: impl rusqlite::Params) -> Result<(), AppError> {
        self.db().execute(statement, values).map_err(database)?;
        Ok(())
    }
}

fn paths(entries: &[Entry]) -> Vec<String> {
    entries.iter().map(|entry| entry.path.clone()).collect()
}

fn replace_content(
    db: &Transaction<'_>,
    id: &str,
    gone: &[String],
    entries: &[Entry],
) -> Result<(), AppError> {
    for path in gone {
        db.execute(
            "DELETE FROM content WHERE instance = ?1 AND path = ?2",
            [id, path],
        )
        .map_err(database)?;
    }
    for entry in entries {
        db.execute(
            "INSERT OR REPLACE INTO content (instance, path, value) VALUES (?1, ?2, ?3)",
            params![id, entry.path, json(entry)?],
        )
        .map_err(database)?;
    }
    Ok(())
}

fn set_pack(db: &Transaction<'_>, id: &str, pack: Option<&PackState>) -> Result<(), AppError> {
    let Some(pack) = pack else {
        db.execute("DELETE FROM packs WHERE instance = ?1", [id])
            .map_err(database)?;
        return Ok(());
    };
    db.execute(
        "INSERT OR REPLACE INTO packs (instance, link, files) VALUES (?1, ?2, ?3)",
        params![id, json(&pack.link)?, json(&pack.files)?],
    )
    .map_err(database)?;
    Ok(())
}

/// The files of the game must be downloaded for the new version.
fn set_game(db: &Transaction<'_>, id: &str, game: &Game) -> Result<(), AppError> {
    db.execute(
        "UPDATE instances SET game = ?2, loader = ?3, loader_version = ?4, installed = 0
         WHERE id = ?1",
        params![
            id,
            game.version,
            game.loader.as_ref().map(|l| l.kind.id()),
            game.loader.as_ref().map(|l| &l.version),
        ],
    )
    .map_err(database)?;
    Ok(())
}

fn instance(row: &Row<'_>) -> rusqlite::Result<Instance> {
    let loader: Option<String> = row.get(5)?;
    let version: Option<String> = row.get(6)?;
    let options: String = row.get(7)?;
    let crash: Option<String> = row.get(12)?;
    let pack: Option<String> = row.get(13)?;
    let time = |i| Ok::<_, rusqlite::Error>(row.get::<_, Option<i64>>(i)?.map(i64::cast_unsigned));
    Ok(Instance {
        id: row.get(0)?,
        name: row.get(1)?,
        icon: row.get(2)?,
        group: row.get(3)?,
        game: row.get(4)?,
        loader: match (loader, version) {
            (Some(kind), Some(version)) => Some(LoaderVersionId {
                kind: kind.parse::<Loader>().map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        5,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
                version,
            }),
            _ => None,
        },
        // Damaged options do not make the instance disappear.
        options: serde_json::from_str(&options).unwrap_or_default(),
        installed: row.get(8)?,
        created_at: time(9)?.unwrap_or_default(),
        last_played: time(10)?,
        played_seconds: time(11)?.unwrap_or_default(),
        crash: crash.and_then(|text| serde_json::from_str(&text).ok()),
        pack: pack.and_then(|text| serde_json::from_str(&text).ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use basalt_minecraft::crash::CrashCause;

    fn sample(id: &str) -> Instance {
        Instance {
            id: id.into(),
            name: "Bosque ñ".into(),
            icon: Some(vec![1, 2]),
            group: None,
            game: "26.4.1".into(),
            loader: Some(LoaderVersionId {
                kind: Loader::Fabric,
                version: "0.20.1".into(),
            }),
            options: crate::settings::GameOptions {
                memory_mb: Some(4096),
                ..Default::default()
            },
            installed: false,
            created_at: 5,
            last_played: None,
            played_seconds: 0,
            crash: None,
            pack: None,
        }
    }

    #[test]
    fn keeps_instances_after_closing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let mut instance = sample("a");
        let store = Store::open(&path).unwrap();
        store.add(&instance).unwrap();
        assert!(store.add(&instance).is_err());
        store.set_installed("a", true).unwrap();
        store
            .started(
                "a",
                100,
                Some(Process {
                    pid: 7,
                    started: 99,
                }),
            )
            .unwrap();
        assert_eq!(store.processes().unwrap().len(), 1);
        let crash = Crash {
            cause: CrashCause::OutOfMemory,
            report: None,
            code: Some(1),
        };
        store.ended("a", 60, Some(&crash)).unwrap();
        store.started("a", 200, None).unwrap();
        store.ended("a", 30, Some(&crash)).unwrap();
        instance.name = "Other".into();
        store.edit(&instance).unwrap();
        drop(store);

        let store = Store::open(&path).unwrap();
        assert!(store.processes().unwrap().is_empty());
        instance.installed = true;
        instance.last_played = Some(200);
        instance.played_seconds = 90;
        instance.crash = Some(crash);
        assert_eq!(store.get("a").unwrap(), instance);
        store.remove("a").unwrap();
        assert!(matches!(store.get("a"), Err(AppError::NotFound(_))));
    }

    #[test]
    fn keeps_settings_and_refuses_data_from_the_future() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let store = Store::open(&path).unwrap();
        assert_eq!(store.settings().unwrap(), Settings::default());
        let settings = Settings {
            concurrency: 3,
            ..Settings::default()
        };
        store.save_settings(&settings).unwrap();
        store.save_settings(&settings).unwrap();
        assert_eq!(store.settings().unwrap(), settings);
        store.db().pragma_update(None, "user_version", 99).unwrap();
        drop(store);
        assert!(matches!(Store::open(&path), Err(AppError::InvalidData(_))));
    }
}
