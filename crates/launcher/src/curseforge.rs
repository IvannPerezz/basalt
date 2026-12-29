//! The key of CurseForge. Without one, nothing of that site is used.

use std::sync::Arc;

use basalt_auth::AccountManager;
use basalt_content::CurseForge;
use basalt_core::{error::AppError, secret::Secret};
use basalt_net::Client;
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::{Launcher, lock};

const NAME: &str = "curseforge-key";
/// Only for development, so a released app never takes a key from outside its settings.
const VARIABLE: &str = "CURSEFORGE_API_KEY";

/// Which key is used. The key itself never leaves the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum CurseForgeKey {
    Missing,
    Saved,
    /// From the environment of whoever develops the app.
    Environment,
}

pub(crate) struct Access {
    pub from: CurseForgeKey,
    pub site: Option<Arc<CurseForge>>,
}

impl Access {
    fn missing() -> Self {
        Self {
            from: CurseForgeKey::Missing,
            site: None,
        }
    }

    fn with(net: &Client, key: &Secret, from: CurseForgeKey) -> Result<Self, AppError> {
        Ok(Self {
            from,
            site: Some(Arc::new(CurseForge::new(net, key)?)),
        })
    }

    fn from_environment(net: &Client) -> Self {
        let key = std::env::var(VARIABLE)
            .ok()
            .filter(|key| cfg!(debug_assertions) && !key.trim().is_empty());
        key.and_then(|key| {
            let key = Secret::new(key.trim());
            Self::with(net, &key, CurseForgeKey::Environment).ok()
        })
        .unwrap_or_else(Self::missing)
    }

    /// The app opens even if the key cannot be read: only that site is left out.
    pub fn open(net: &Client, accounts: &AccountManager) -> Self {
        let saved = accounts.secret(NAME).and_then(|key| {
            key.map(|key| Self::with(net, &key, CurseForgeKey::Saved))
                .transpose()
        });
        match saved {
            Ok(Some(access)) => access,
            Ok(None) => Self::from_environment(net),
            Err(error) => {
                tracing::warn!(%error, "the key of CurseForge cannot be read");
                Self::missing()
            }
        }
    }
}

impl Launcher {
    #[must_use]
    pub fn curseforge_key(&self) -> CurseForgeKey {
        lock(&self.curseforge).from
    }

    /// Checks a key with CurseForge and saves it, encrypted like the sessions. Without one, forgets
    /// the one that was saved.
    ///
    /// # Errors
    /// [`AppError::KeyRefused`] if it does not work, network, database or credential store errors.
    /// Then the previous key stays.
    pub async fn set_curseforge_key(&self, key: Option<Secret>) -> Result<CurseForgeKey, AppError> {
        let access = match &key {
            Some(key) => {
                let access = Access::with(&self.net, key, CurseForgeKey::Saved)?;
                if let Some(site) = &access.site {
                    site.check(&CancellationToken::new()).await?;
                }
                access
            }
            None => Access::from_environment(&self.net),
        };
        self.accounts.set_secret(NAME, key.as_ref())?;
        let from = access.from;
        *lock(&self.curseforge) = access;
        lock(&self.details).clear();
        if from != CurseForgeKey::Missing {
            // It may know the files that nobody recognized.
            self.store.forget_lookups()?;
        }
        Ok(from)
    }
}
