//! CurseForge. Its terms forbid storing what the API answers, so nothing of it goes to the disk.

mod transport;

use basalt_core::{error::AppError, secret::Secret};
use basalt_net::Client;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

pub use transport::{CurseForgeTransport, Direct};

/// Minecraft, among the games of the site.
const GAME: u32 = 432;
const NAME: &str = "CurseForge";

pub struct CurseForge<T = Direct> {
    transport: T,
}

/// Every answer of the API comes inside one of these.
#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
struct ApiGame {
    id: u32,
}

impl CurseForge {
    /// # Errors
    /// [`AppError::InvalidInput`] if the key has characters that no key has.
    pub fn new(net: &Client, key: &Secret) -> Result<Self, AppError> {
        Ok(Self::over(Direct::new(net, key)?))
    }

    /// The same API in another place, for tests.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn at(net: &Client, key: &Secret, api: &str) -> Result<Self, AppError> {
        Ok(Self::over(Direct::at(net, key, api)?))
    }
}

impl<T: CurseForgeTransport> CurseForge<T> {
    #[must_use]
    pub fn over(transport: T) -> Self {
        Self { transport }
    }

    async fn ask<D: DeserializeOwned>(
        &self,
        place: &str,
        values: &[(&str, String)],
        body: Option<&Value>,
        cancel: &CancellationToken,
    ) -> Result<D, AppError> {
        let reply = self.transport.send(place, values, body, cancel).await?;
        match reply.status {
            200 => serde_json::from_slice(&reply.body)
                .map_err(|e| AppError::InvalidData(format!("{NAME} {place}: {e}"))),
            401 | 403 => Err(AppError::KeyRefused(NAME.into())),
            404 => Err(AppError::NotFound(format!("{NAME} {place}"))),
            status => Err(AppError::Network {
                message: format!("{status} from {NAME} {place}"),
                retryable: false,
            }),
        }
    }

    /// Asks for something small, to know whether the key works.
    ///
    /// # Errors
    /// [`AppError::KeyRefused`] if it does not, network errors or cancellation.
    pub async fn check(&self, cancel: &CancellationToken) -> Result<(), AppError> {
        let found: Envelope<ApiGame> = self
            .ask(&format!("v1/games/{GAME}"), &[], None, cancel)
            .await?;
        if found.data.id == GAME {
            Ok(())
        } else {
            Err(AppError::InvalidData(format!("{NAME} has another game")))
        }
    }
}

#[cfg(test)]
mod tests {
    use basalt_net::NetConfig;
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, path},
    };

    use super::*;

    async fn check(key: &str) -> Result<(), AppError> {
        let server = MockServer::start().await;
        let game = json!({ "data": { "id": GAME, "name": "Minecraft" } });
        Mock::given(path("/v1/games/432"))
            .and(header("x-api-key", "good$2a"))
            .respond_with(ResponseTemplate::new(200).set_body_json(game))
            .mount(&server)
            .await;
        Mock::given(path("/v1/games/432"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let config = NetConfig {
            https_only: false,
            ..NetConfig::default()
        };
        let net = Client::new(config)?;
        CurseForge::at(&net, &Secret::new(key), &server.uri())?
            .check(&CancellationToken::new())
            .await
    }

    #[tokio::test]
    async fn knows_whether_a_key_works() {
        check("good$2a").await.unwrap();
        assert!(matches!(check("bad").await, Err(AppError::KeyRefused(_))));
        let broken = check("two\nlines").await.unwrap_err();
        assert!(matches!(broken, AppError::InvalidInput(_)));
        assert!(!broken.to_string().contains("lines"));
    }
}
