//! Accounts on disk. Tokens are encrypted with a key that lives in the credential store of the
//! system, whose entries are too small on Windows for the tokens themselves.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use basalt_core::{
    error::{AppError, AuthError},
    identity,
    secret::Secret,
};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{accounts::Account, random};

const NONCE: usize = 24;

/// Where the encryption key is kept.
pub trait KeyStore: Send + Sync {
    /// # Errors
    /// Fails if the store is unavailable or locked. A missing key is `None`, not an error.
    fn load(&self) -> Result<Option<[u8; 32]>, AppError>;
    /// # Errors
    /// Fails if the store is unavailable or locked.
    fn save(&self, key: &[u8; 32]) -> Result<(), AppError>;
}

/// Credential Manager on Windows, Keychain on macOS and Secret Service on Linux.
pub struct SystemKeyStore;

impl SystemKeyStore {
    fn entry() -> Result<keyring::v1::Entry, AppError> {
        keyring::v1::Entry::new(identity::IDENTIFIER, "accounts-key").map_err(|e| storage(&e))
    }
}

fn storage(error: &dyn std::fmt::Display) -> AppError {
    AuthError::SecretStorage(error.to_string()).into()
}

impl KeyStore for SystemKeyStore {
    fn load(&self) -> Result<Option<[u8; 32]>, AppError> {
        match Self::entry()?.get_secret() {
            Ok(key) => key
                .try_into()
                .map(Some)
                .map_err(|_| storage(&"the stored key has a wrong size")),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(error) => Err(storage(&error)),
        }
    }

    fn save(&self, key: &[u8; 32]) -> Result<(), AppError> {
        Self::entry()?.set_secret(key).map_err(|e| storage(&e))
    }
}

/// Tokens of one account.
#[derive(Debug, Clone)]
pub(crate) struct Tokens {
    pub microsoft_refresh: Secret,
    pub minecraft: Secret,
    /// Unix time in seconds.
    pub minecraft_expires: u64,
}

#[derive(Serialize, Deserialize)]
struct PlainTokens {
    microsoft_refresh: String,
    minecraft: String,
    minecraft_expires: u64,
}

pub(crate) struct Store {
    db: Mutex<Connection>,
    keys: Box<dyn KeyStore>,
    cipher: Mutex<Option<XChaCha20Poly1305>>,
}

fn database(error: rusqlite::Error) -> AppError {
    AppError::Internal(format!("accounts database: {error}"))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Every write is a single transaction, so a panic elsewhere leaves nothing half done.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Store {
    pub fn open(path: &Path, keys: Box<dyn KeyStore>) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let db = Connection::open(path).map_err(database)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS accounts (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                skin TEXT,
                verified_at INTEGER NOT NULL,
                tokens BLOB NOT NULL,
                active INTEGER NOT NULL DEFAULT 0
            ) STRICT;
            CREATE TABLE IF NOT EXISTS secrets (
                name TEXT PRIMARY KEY,
                value BLOB NOT NULL
            ) STRICT;
            CREATE UNIQUE INDEX IF NOT EXISTS one_active ON accounts (active) WHERE active = 1;",
        )
        .map_err(database)?;
        Ok(Self {
            db: Mutex::new(db),
            keys,
            cipher: Mutex::new(None),
        })
    }

    /// Copies the whole database, also while it is used. The tokens stay encrypted.
    pub fn copy_to(&self, target: &Path) -> Result<(), AppError> {
        let path = target
            .to_str()
            .ok_or_else(|| AppError::UnsafePath(target.display().to_string()))?;
        lock(&self.db)
            .execute("VACUUM INTO ?1", [path])
            .map_err(database)?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<Account>, AppError> {
        let db = lock(&self.db);
        let mut query = db
            .prepare("SELECT id, name, skin, verified_at, active FROM accounts ORDER BY rowid")
            .map_err(database)?;
        let rows = query.query_map([], account).map_err(database)?;
        rows.collect::<Result<_, _>>().map_err(database)
    }

    pub fn get(&self, id: Uuid) -> Result<Account, AppError> {
        lock(&self.db)
            .query_row(
                "SELECT id, name, skin, verified_at, active FROM accounts WHERE id = ?1",
                [id.to_string()],
                account,
            )
            .optional()
            .map_err(database)?
            .ok_or_else(unknown_account)
    }

    /// Adds the account, or replaces it if it signs in again, and makes it the active one.
    pub fn add(&self, account: &Account, tokens: &Tokens) -> Result<(), AppError> {
        let sealed = self.seal(account.id, tokens)?;
        let mut db = lock(&self.db);
        let transaction = db.transaction().map_err(database)?;
        transaction
            .execute("UPDATE accounts SET active = 0", [])
            .map_err(database)?;
        transaction
            .execute(
                "INSERT INTO accounts (id, name, skin, verified_at, tokens, active)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)
                 ON CONFLICT (id) DO UPDATE SET name = ?2, skin = ?3, verified_at = ?4,
                 tokens = ?5, active = 1",
                params![
                    account.id.to_string(),
                    account.name,
                    skin_json(account)?,
                    account.verified_at.cast_signed(),
                    sealed
                ],
            )
            .map_err(database)?;
        transaction.commit().map_err(database)
    }

    /// Updates an account that still exists. One removed in the meantime does not come back.
    pub fn update(&self, account: &Account) -> Result<(), AppError> {
        lock(&self.db)
            .execute(
                "UPDATE accounts SET name = ?2, skin = ?3, verified_at = ?4 WHERE id = ?1",
                params![
                    account.id.to_string(),
                    account.name,
                    skin_json(account)?,
                    account.verified_at.cast_signed()
                ],
            )
            .map_err(database)?;
        Ok(())
    }

    pub fn set_tokens(&self, id: Uuid, tokens: &Tokens) -> Result<(), AppError> {
        let sealed = self.seal(id, tokens)?;
        lock(&self.db)
            .execute(
                "UPDATE accounts SET tokens = ?2 WHERE id = ?1",
                params![id.to_string(), sealed],
            )
            .map_err(database)?;
        Ok(())
    }

    pub fn tokens(&self, id: Uuid) -> Result<Tokens, AppError> {
        let sealed: Vec<u8> = lock(&self.db)
            .query_row(
                "SELECT tokens FROM accounts WHERE id = ?1",
                [id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(database)?
            .ok_or_else(unknown_account)?;
        self.unseal(id, &sealed)
    }

    pub fn set_active(&self, id: Uuid) -> Result<(), AppError> {
        let mut db = lock(&self.db);
        let transaction = db.transaction().map_err(database)?;
        transaction
            .execute("UPDATE accounts SET active = 0", [])
            .map_err(database)?;
        let changed = transaction
            .execute(
                "UPDATE accounts SET active = 1 WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(database)?;
        if changed == 0 {
            return Err(unknown_account());
        }
        transaction.commit().map_err(database)
    }

    /// Deletes the account. If it was the active one, the oldest of the rest takes its place.
    pub fn remove(&self, id: Uuid) -> Result<(), AppError> {
        let mut db = lock(&self.db);
        let transaction = db.transaction().map_err(database)?;
        transaction
            .execute("DELETE FROM accounts WHERE id = ?1", [id.to_string()])
            .map_err(database)?;
        transaction
            .execute(
                "UPDATE accounts SET active = 1 WHERE rowid = (SELECT min(rowid) FROM accounts)
                 AND NOT EXISTS (SELECT 1 FROM accounts WHERE active = 1)",
                [],
            )
            .map_err(database)?;
        transaction.commit().map_err(database)
    }

    /// Saves a secret that does not belong to an account, or deletes it.
    pub fn set_secret(&self, name: &str, value: Option<&Secret>) -> Result<(), AppError> {
        let Some(value) = value else {
            let db = lock(&self.db);
            db.execute("DELETE FROM secrets WHERE name = ?1", [name])
                .map_err(database)?;
            return Ok(());
        };
        let sealed = self.encrypt(name.as_bytes(), value.expose().as_bytes())?;
        lock(&self.db)
            .execute(
                "INSERT INTO secrets (name, value) VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET value = ?2",
                params![name, sealed],
            )
            .map_err(database)?;
        Ok(())
    }

    /// One that can no longer be read is as good as missing.
    pub fn secret(&self, name: &str) -> Result<Option<Secret>, AppError> {
        let sealed: Option<Vec<u8>> = lock(&self.db)
            .query_row("SELECT value FROM secrets WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .optional()
            .map_err(database)?;
        let Some(sealed) = sealed else {
            return Ok(None);
        };
        let plain = self.decrypt(name.as_bytes(), &sealed)?;
        Ok(plain
            .and_then(|plain| String::from_utf8(plain).ok())
            .map(Secret::new))
    }

    fn cipher(&self) -> Result<XChaCha20Poly1305, AppError> {
        let mut cached = lock(&self.cipher);
        if let Some(cipher) = &*cached {
            return Ok(cipher.clone());
        }
        let key = if let Some(key) = self.keys.load()? {
            key
        } else {
            self.keys.save(&random()?)?;
            // Read it back: another process may have saved a different one at the same time.
            self.keys
                .load()?
                .ok_or_else(|| storage(&"the key was not saved"))?
        };
        Ok(cached.insert(XChaCha20Poly1305::new(&key.into())).clone())
    }

    fn seal(&self, id: Uuid, tokens: &Tokens) -> Result<Vec<u8>, AppError> {
        let plain = serde_json::to_vec(&PlainTokens {
            microsoft_refresh: tokens.microsoft_refresh.expose().into(),
            minecraft: tokens.minecraft.expose().into(),
            minecraft_expires: tokens.minecraft_expires,
        })
        .map_err(|e| AppError::Internal(e.to_string()))?;
        self.encrypt(id.as_bytes(), &plain)
    }

    /// `row` ties the value to its place, so it cannot be moved to another one.
    fn encrypt(&self, row: &[u8], plain: &[u8]) -> Result<Vec<u8>, AppError> {
        let nonce = random::<NONCE>()?;
        let payload = Payload {
            msg: plain,
            aad: row,
        };
        let sealed = self
            .cipher()?
            .encrypt(&XNonce::from(nonce), payload)
            .map_err(|_| AppError::Internal("cannot encrypt a secret".into()))?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    /// `None` if it was saved with another key or is damaged.
    fn decrypt(&self, row: &[u8], sealed: &[u8]) -> Result<Option<Vec<u8>>, AppError> {
        let cipher = self.cipher()?;
        Ok(sealed
            .split_first_chunk::<NONCE>()
            .and_then(|(nonce, msg)| {
                let payload = Payload { msg, aad: row };
                cipher.decrypt(&XNonce::from(*nonce), payload).ok()
            }))
    }

    /// Tokens that cannot be read (new key, damaged file) are as good as expired.
    fn unseal(&self, id: Uuid, sealed: &[u8]) -> Result<Tokens, AppError> {
        let plain = self
            .decrypt(id.as_bytes(), sealed)?
            .and_then(|plain| serde_json::from_slice::<PlainTokens>(&plain).ok())
            .ok_or(AuthError::Expired)?;
        Ok(Tokens {
            microsoft_refresh: Secret::new(plain.microsoft_refresh),
            minecraft: Secret::new(plain.minecraft),
            minecraft_expires: plain.minecraft_expires,
        })
    }
}

fn unknown_account() -> AppError {
    AppError::NotFound("account".into())
}

fn skin_json(account: &Account) -> Result<Option<String>, AppError> {
    account
        .skin
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| AppError::Internal(e.to_string()))
}

fn account(row: &Row) -> rusqlite::Result<Account> {
    let id: String = row.get(0)?;
    let skin: Option<String> = row.get(2)?;
    Ok(Account {
        id: Uuid::parse_str(&id).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?,
        name: row.get(1)?,
        skin: skin.and_then(|s| serde_json::from_str(&s).ok()),
        verified_at: row.get::<_, i64>(3)?.cast_unsigned(),
        active: row.get(4)?,
    })
}
