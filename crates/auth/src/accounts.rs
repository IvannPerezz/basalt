//! The accounts of this computer.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use basalt_core::{error::AppError, paths::DataDirs, secret::Secret};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    AuthClient, KeyStore, LookChange, MicrosoftTokens, Skin, SkinVariant, Texture,
    chain::Profile,
    skin,
    store::{Store, Tokens},
};

/// A Minecraft token lasts a day. It is renewed when less than this remains, in seconds.
const RENEW_BEFORE: u64 = 60 * 60;

/// What the UI may know about an account. Tokens are never part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub skin: Option<Skin>,
    /// Last time the services confirmed the account, as Unix time in seconds.
    pub verified_at: u64,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Cape {
    pub id: Uuid,
    pub name: String,
    pub active: bool,
    /// `data:` address of its texture.
    pub texture: Option<String>,
}

/// How a player looks, and what it could wear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Look {
    /// `data:` address of the skin, always 64×64.
    pub skin: Option<String>,
    pub variant: SkinVariant,
    pub capes: Vec<Cape>,
}

/// Identity to start the game with.
#[derive(Debug, Clone)]
pub struct PlaySession {
    pub id: Uuid,
    pub name: String,
    pub access_token: Secret,
    /// The services could not be reached: only single player and offline servers will work.
    pub offline: bool,
}

pub struct AccountManager {
    auth: AuthClient,
    dirs: DataDirs,
    store: Store,
    renewals: Mutex<HashMap<Uuid, Arc<tokio::sync::Mutex<()>>>>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl AccountManager {
    /// # Errors
    /// Fails if the accounts database cannot be opened.
    pub fn open(
        auth: AuthClient,
        dirs: DataDirs,
        keys: Box<dyn KeyStore>,
    ) -> Result<Self, AppError> {
        let store = Store::open(&dirs.root().join("accounts.db"), keys)?;
        Ok(Self {
            auth,
            dirs,
            store,
            renewals: Mutex::default(),
        })
    }

    /// Copies the accounts to another file. The key of their tokens stays in the system.
    ///
    /// # Errors
    /// Database errors.
    pub fn copy_to(&self, target: &std::path::Path) -> Result<(), AppError> {
        self.store.copy_to(target)
    }

    #[must_use]
    pub fn auth(&self) -> &AuthClient {
        &self.auth
    }

    /// # Errors
    /// Database errors.
    pub fn list(&self) -> Result<Vec<Account>, AppError> {
        self.store.list()
    }

    /// # Errors
    /// Database errors.
    pub fn active(&self) -> Result<Option<Account>, AppError> {
        Ok(self.store.list()?.into_iter().find(|a| a.active))
    }

    /// # Errors
    /// Unknown account or database errors.
    pub fn set_active(&self, id: Uuid) -> Result<(), AppError> {
        self.store.set_active(id)
    }

    /// Saves a secret of the user next to the tokens, encrypted like them, or deletes it.
    ///
    /// # Errors
    /// Database errors, or if the credential store of the system is not available.
    pub fn set_secret(&self, name: &str, value: Option<&Secret>) -> Result<(), AppError> {
        self.store.set_secret(name, value)
    }

    /// # Errors
    /// As [`Self::set_secret`].
    pub fn secret(&self, name: &str) -> Result<Option<Secret>, AppError> {
        self.store.secret(name)
    }

    /// Completes a sign-in, stores the account and makes it the active one.
    ///
    /// # Errors
    /// Any reason why the account cannot play, or storage errors.
    pub async fn add(
        &self,
        microsoft: MicrosoftTokens,
        cancel: &CancellationToken,
    ) -> Result<Account, AppError> {
        let minecraft = self.auth.minecraft_token(&microsoft.access, cancel).await?;
        let profile = self.auth.profile(&minecraft.token, cancel).await?;
        let tokens = Tokens {
            microsoft_refresh: microsoft.refresh,
            minecraft: minecraft.token,
            minecraft_expires: now() + minecraft.expires_in,
        };
        let account = verified(&profile, true);
        let _guard = self.lock(account.id).await;
        self.store.add(&account, &tokens)?;
        Ok(account)
    }

    /// Forgets an account and its tokens.
    ///
    /// # Errors
    /// Database errors.
    pub async fn remove(&self, id: Uuid) -> Result<(), AppError> {
        let _guard = self.lock(id).await;
        self.store.remove(id)
    }

    /// Returns what the game needs, renewing the session only if it is about to expire.
    ///
    /// Without connection, an account that was verified on this computer can still play.
    ///
    /// # Errors
    /// Any reason why the account can no longer play. The usual one is an expired session.
    pub async fn session(
        &self,
        id: Uuid,
        cancel: &CancellationToken,
    ) -> Result<PlaySession, AppError> {
        // Two renewals at once would invalidate each other. The second one finds it done.
        let _guard = self.lock(id).await;
        let account = self.store.get(id)?;
        let tokens = self.store.tokens(id)?;
        let session = |account: Account, token, offline| PlaySession {
            id: account.id,
            name: account.name,
            access_token: token,
            offline,
        };
        if tokens.minecraft_expires > now() + RENEW_BEFORE {
            return Ok(session(account, tokens.minecraft, false));
        }
        match self.renew(&account, &tokens, cancel).await {
            Ok((account, token)) => Ok(session(account, token, false)),
            Err(error @ (AppError::Network { .. } | AppError::RateLimited(_))) => {
                tracing::warn!(%error, "playing offline");
                Ok(session(account, tokens.minecraft, true))
            }
            Err(error) => Err(error),
        }
    }

    async fn renew(
        &self,
        account: &Account,
        old: &Tokens,
        cancel: &CancellationToken,
    ) -> Result<(Account, Secret), AppError> {
        let microsoft = self.auth.refresh(&old.microsoft_refresh, cancel).await?;
        // Saved at once: if a later step fails, the old refresh token may no longer work.
        let mut tokens = Tokens {
            microsoft_refresh: microsoft.refresh,
            ..old.clone()
        };
        self.store.set_tokens(account.id, &tokens)?;
        let minecraft = self.auth.minecraft_token(&microsoft.access, cancel).await?;
        let profile = self.auth.profile(&minecraft.token, cancel).await?;
        if profile.id != account.id {
            return Err(AppError::InvalidData(
                "the services returned another player".into(),
            ));
        }
        tokens.minecraft = minecraft.token.clone();
        tokens.minecraft_expires = now() + minecraft.expires_in;
        self.store.set_tokens(account.id, &tokens)?;
        let account = verified(&profile, account.active);
        self.store.update(&account)?;
        Ok((account, minecraft.token))
    }

    /// Reads the name and skin again. Call it at startup and after changing the skin.
    ///
    /// # Errors
    /// Network errors, or any reason why the account can no longer play.
    pub async fn refresh_profile(
        &self,
        id: Uuid,
        cancel: &CancellationToken,
    ) -> Result<Account, AppError> {
        let session = self.session(id, cancel).await?;
        if !session.offline {
            let profile = self.auth.profile(&session.access_token, cancel).await?;
            self.save_profile(id, &profile)?;
        }
        self.store.get(id)
    }

    /// The skin of the last time the profile was read. Its file stays in the cache.
    ///
    /// # Errors
    /// Network errors if the file is not here, or a file that is not a skin.
    pub async fn skin(
        &self,
        account: &Account,
        cancel: &CancellationToken,
    ) -> Result<Option<Texture>, AppError> {
        let Some(skin) = &account.skin else {
            return Ok(None);
        };
        let file = self
            .auth
            .skin_texture(&skin.url, &self.dirs, cancel)
            .await?;
        Ok(Some(Texture {
            png: skin::read_skin(&file)?.png,
            variant: skin.variant,
        }))
    }

    fn save_profile(&self, id: Uuid, profile: &Profile) -> Result<(), AppError> {
        let account = self.store.get(id)?;
        self.store.update(&verified(profile, account.active))
    }

    /// Reads how an account looks now, or changes it first.
    ///
    /// # Errors
    /// Network errors, a skin or cape that the services refuse, or any reason why the account can no
    /// longer play.
    pub async fn look(
        &self,
        id: Uuid,
        change: Option<LookChange>,
        cancel: &CancellationToken,
    ) -> Result<Look, AppError> {
        let session = self.session(id, cancel).await?;
        if session.offline {
            return Err(AppError::Network {
                message: "the services could not be reached".into(),
                retryable: true,
            });
        }
        let token = &session.access_token;
        let profile = match change {
            Some(change) => self.auth.change_look(token, &change, cancel).await?,
            None => self.auth.profile(token, cancel).await?,
        };
        if profile.id != id {
            return Err(AppError::InvalidData(
                "the services returned another player".into(),
            ));
        }
        self.save_profile(id, &profile)?;
        let mut look = Look {
            skin: None,
            variant: SkinVariant::Classic,
            capes: Vec::new(),
        };
        // All at once: nobody waits for the sum of them.
        let capes = profile
            .capes
            .iter()
            .map(|cape| self.auth.cape_texture(&cape.url, &self.dirs, cancel));
        let skin = async {
            match &profile.skin {
                Some(skin) => self
                    .auth
                    .skin_texture(&skin.url, &self.dirs, cancel)
                    .await
                    .map(|file| Some((skin.variant, file))),
                None => Ok(None),
            }
        };
        let (skin, capes) = futures::join!(skin, futures::future::join_all(capes));
        if let Some((variant, file)) = skin? {
            look.variant = variant;
            look.skin = Some(data_url(&skin::read_skin(&file)?.png));
        }
        for (cape, file) in profile.capes.iter().zip(capes) {
            // One that cannot be drawn can still be chosen by its name.
            look.capes.push(Cape {
                id: cape.id,
                name: cape.alias.clone(),
                active: cape.active(),
                texture: file.ok().map(|png| data_url(&png)),
            });
        }
        Ok(look)
    }

    /// Face of an account as an 8×8 PNG, or a neutral one if its skin cannot be read.
    pub async fn face(&self, account: &Account, cancel: &CancellationToken) -> Vec<u8> {
        let Some(skin) = &account.skin else {
            return skin::default_face();
        };
        let file = self.auth.skin_texture(&skin.url, &self.dirs, cancel).await;
        match file.and_then(|file| skin::face_from_skin(&file)) {
            Ok(face) => face,
            Err(error) => {
                tracing::warn!(%error, "using the neutral face");
                skin::default_face()
            }
        }
    }

    async fn lock(&self, id: Uuid) -> tokio::sync::OwnedMutexGuard<()> {
        let mutex = Arc::clone(
            self.renewals
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(id)
                .or_default(),
        );
        mutex.lock_owned().await
    }
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

fn verified(profile: &Profile, active: bool) -> Account {
    Account {
        id: profile.id,
        name: profile.name.clone(),
        skin: profile.skin.clone(),
        verified_at: now(),
        active,
    }
}
