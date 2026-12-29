//! How the requests reach CurseForge. Another one could use a server of ours, without a key here.

use std::{future::Future, sync::Arc};

use basalt_core::{error::AppError, secret::Secret};
use basalt_net::{Client, Reply, Url};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

const API: &str = "https://api.curseforge.com";
/// The only servers that receive the key. Downloads need it too.
const HOSTS: &[&str] = &["api.curseforge.com", "edge.forgecdn.net"];

pub trait CurseForgeTransport: Send + Sync {
    /// Sends a request to a place of the API, such as `v1/mods/search`. With a body it is a `POST`.
    fn send(
        &self,
        place: &str,
        values: &[(&str, String)],
        body: Option<&Value>,
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<Reply, AppError>> + Send;

    /// The client that can download the files.
    fn downloads(&self) -> &Client;
}

/// Straight to CurseForge, with the key of the user.
pub struct Direct {
    net: Client,
    api: String,
}

impl Direct {
    /// # Errors
    /// [`AppError::InvalidInput`] if the key has characters that no key has.
    pub fn new(net: &Client, key: &Secret) -> Result<Self, AppError> {
        Self::with(net, key, API, |url| {
            url.scheme() == "https" && url.host_str().is_some_and(|host| HOSTS.contains(&host))
        })
    }

    /// The same API in another place, for tests.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn at(net: &Client, key: &Secret, api: &str) -> Result<Self, AppError> {
        let own = Url::parse(api).map_err(|e| AppError::InvalidInput(e.to_string()))?;
        Self::with(net, key, api, move |url| url.origin() == own.origin())
    }

    fn with(
        net: &Client,
        key: &Secret,
        api: &str,
        allowed: impl Fn(&Url) -> bool + Send + Sync + 'static,
    ) -> Result<Self, AppError> {
        Ok(Self {
            net: net.with_key("x-api-key", key, Arc::new(allowed))?,
            api: api.into(),
        })
    }
}

impl CurseForgeTransport for Direct {
    async fn send(
        &self,
        place: &str,
        values: &[(&str, String)],
        body: Option<&Value>,
        cancel: &CancellationToken,
    ) -> Result<Reply, AppError> {
        let url = format!("{}/{place}", self.api);
        self.net
            .call(cancel, |http| match body {
                Some(body) => http.post(&url).json(body),
                None => http.get(&url).query(values),
            })
            .await
    }

    fn downloads(&self) -> &Client {
        &self.net
    }
}
